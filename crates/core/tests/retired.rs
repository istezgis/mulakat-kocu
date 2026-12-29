//! Emekliye ayrılan hazır sorular: bir daha sorulmaz, geçmişi ve tekrarı bozmaz.

use std::collections::{HashMap, HashSet};

use coach_core::Coach;
use coach_core::content::Bank;
use coach_core::level::LevelChoice;
use coach_core::model::{Answer, Body, Lang, Question};
use coach_core::schedule::DAY;
use coach_core::session::{Reason, Scope};
use coach_core::store::Store;
use coach_core::view::QuestionView;
use rand::SeedableRng;
use rand::rngs::StdRng;

const NOW: i64 = 1_800_000_000;
const OLD: &str = "rs-borrow";
const NEXT: &str = "rs-borrow-retain";

fn coach() -> Coach {
    Coach::new(Store::in_memory().unwrap()).unwrap()
}

fn start(coach: &mut Coach, scope: &Scope, now: i64, seed: u64) -> Vec<QuestionView> {
    coach.start(scope, now, &mut StdRng::seed_from_u64(seed)).unwrap()
}

fn give(coach: &mut Coach, id: &str, correct: bool, exercise: Option<i64>, now: i64) -> f64 {
    let Body::Choice { answer, wrong } = coach.bank().question(id).unwrap().body.clone() else {
        panic!("çoktan seçmeli bekleniyordu")
    };
    let text = if correct { answer } else { wrong[0].t.clone() };
    coach.answer(id, &Answer::Choice { text }, true, exercise, now).unwrap().next_in_days
}

fn retired(bank: &Bank) -> Vec<&Question> {
    bank.questions.iter().filter(|question| question.successor.is_some()).collect()
}

#[test]
fn every_retired_question_has_a_live_successor_of_the_same_kind_and_concept() {
    let raw: HashMap<String, String> = serde_json::from_str(include_str!("../content/retired.json")).unwrap();
    for lang in [Lang::Tr, Lang::En] {
        let bank = Bank::embedded(lang).unwrap();
        // Listedeki yazım hatası sessizce geçmesin.
        assert_eq!(retired(&bank).len(), raw.len());
        for old in retired(&bank) {
            let next = bank.current(&old.id).unwrap();
            assert!(next.successor.is_none(), "{}", old.id);
            assert_eq!((next.concept(), &next.topic), (old.concept(), &old.topic));
        }
        assert_eq!(bank.askable().count(), 108);
    }
}

#[test]
fn retired_questions_never_come_in_a_round_or_an_exercise() {
    let mut coach = coach();
    let old: HashSet<String> = retired(coach.bank()).iter().map(|question| question.id.clone()).collect();
    let topics: Vec<String> = coach.bank().topics.iter().map(|topic| topic.id.clone()).collect();
    for seed in 0..30 {
        let round = start(&mut coach, &Scope::Daily, NOW, seed);
        assert!(round.iter().all(|question| !old.contains(&question.id)));
    }
    let (picked, _) =
        coach.pick_ready(&topics, 200, LevelChoice::Auto, NOW, &mut StdRng::seed_from_u64(1)).unwrap();
    assert_eq!(picked.len(), 108);
    assert!(picked.iter().all(|id| !old.contains(id)));
}

#[test]
fn the_review_goes_on_with_the_successor_where_the_old_one_stopped() {
    let mut coach = coach();
    give(&mut coach, OLD, true, None, NOW);
    assert_eq!(coach.overview(NOW).unwrap().due, 0);
    let due = NOW + 3 * DAY + 1;
    assert_eq!(coach.overview(due).unwrap().due, 1);
    let round = start(&mut coach, &Scope::Due, due, 1);
    assert_eq!((round[0].id.as_str(), round[0].related.as_ref().unwrap().at), (NEXT, NOW));
    // 3 gün × 2,3: aralık sıfırlanmaz.
    assert!((give(&mut coach, NEXT, true, None, due) - 6.9).abs() < 0.01);
    assert_eq!(coach.overview(due).unwrap().answered, 2, "eski yanıt sayımda durur");
}

#[test]
fn an_old_mistake_opens_the_successor_and_closes_with_it() {
    let mut coach = coach();
    give(&mut coach, OLD, false, None, NOW);
    let overview = coach.overview(NOW).unwrap();
    assert_eq!((overview.mistakes, overview.traps.len()), (1, 1));
    let round = start(&mut coach, &Scope::Mistakes, NOW + 60, 1);
    assert_eq!((round[0].id.as_str(), round[0].reason), (NEXT, Reason::Past));
    assert!(round[0].last.is_none() && round[0].related.is_some());
    give(&mut coach, NEXT, true, None, NOW + 60);
    let overview = coach.overview(NOW + 60).unwrap();
    assert_eq!((overview.mistakes, overview.traps.len()), (0, 0));
}

#[test]
fn a_saved_exercise_continues_with_the_successor_and_keeps_its_count() {
    let mut coach = coach();
    let id = coach.add_exercise("Rust", &[OLD.into(), "rs-result".into()], NOW).unwrap();
    give(&mut coach, OLD, false, Some(id), NOW);
    let later = NOW + 2 * DAY;
    let round = start(&mut coach, &Scope::Exercise { id }, later, 1);
    assert_eq!(round.iter().map(|q| q.id.as_str()).collect::<Vec<_>>(), [NEXT, "rs-result"]);
    give(&mut coach, NEXT, true, Some(id), later);
    give(&mut coach, "rs-result", true, Some(id), later);
    let past = coach.score_board(later).unwrap().exercises.remove(0);
    assert_eq!((past.total, past.answered, past.correct), (2, 2, 2));
}
