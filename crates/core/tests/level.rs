//! Seviye: etiketler, seçim sırası, soru kalmayınca ne olduğu ve tekrarların dokunulmazlığı.

use std::collections::{HashMap, HashSet};

use coach_core::Coach;
use coach_core::content::Bank;
use coach_core::level::{self, Level, LevelChoice};
use coach_core::mastery::State;
use coach_core::model::{Answer, Body, Lang, Question};
use coach_core::schedule::DAY;
use coach_core::session::{Reason, Scope};
use coach_core::store::Store;
use coach_core::view::{QuestionView, Settings};
use rand::SeedableRng;
use rand::rngs::StdRng;

const NOW: i64 = 1_800_000_000;

fn coach(level: LevelChoice) -> Coach {
    let mut coach = Coach::new(Store::in_memory().unwrap()).unwrap();
    choose(&mut coach, level);
    coach
}

fn choose(coach: &mut Coach, level: LevelChoice) {
    let settings = Settings { level, ..coach.settings().unwrap() };
    coach.save_settings(&settings).unwrap();
}

fn round(coach: &mut Coach, scope: &Scope, now: i64) -> Vec<QuestionView> {
    coach.start(scope, now, &mut StdRng::seed_from_u64(7)).unwrap()
}

fn only(topic: &str) -> Scope {
    Scope::Topics { ids: vec![topic.into()] }
}

fn answer(coach: &mut Coach, id: &str, correct: bool, now: i64) {
    let question = coach.bank().question(id).unwrap().clone();
    let answer = match question.body {
        Body::Choice { answer, wrong } => {
            Answer::Choice { text: if correct { answer } else { wrong[0].t.clone() } }
        }
        Body::Order { mut steps } => {
            if !correct {
                steps.reverse();
            }
            Answer::Order { steps }
        }
        Body::Recall { points } => Answer::Recall { covered: if correct { points.len() } else { 0 } },
    };
    coach.answer(id, &answer, true, None, now).unwrap();
}

#[test]
fn every_built_in_question_has_one_level_and_both_languages_agree() {
    let labels = level::built_in().unwrap();
    let questions = Bank::embedded(Lang::Tr).unwrap().questions;
    let ids: HashSet<&str> = questions.iter().map(|question| question.id.as_str()).collect();
    assert_eq!(labels.keys().map(String::as_str).collect::<HashSet<_>>(), ids);
    // Aynı kimlik iki gruba yazılırsa toplam artar.
    let raw: HashMap<Level, Vec<String>> =
        serde_json::from_str(include_str!("../content/levels.json")).unwrap();
    assert_eq!(raw.values().map(Vec::len).sum::<usize>(), questions.len());

    let of = |questions: Vec<Question>| -> HashMap<String, Option<Level>> {
        questions.into_iter().map(|question| (question.id, question.level)).collect()
    };
    assert_eq!(of(questions), of(Bank::embedded(Lang::En).unwrap().questions));
}

#[test]
fn automatic_follows_the_state_of_the_topic() {
    let level = |state| LevelChoice::Auto.resolve(state);
    assert_eq!(level(State::Weak), Level::Easy);
    assert_eq!(level(State::Growing), Level::Medium);
    assert_eq!(level(State::Unmeasured), Level::Medium);
    assert_eq!(level(State::Ready), Level::Hard);
    assert_eq!(LevelChoice::Easy.resolve(State::Ready), Level::Easy);
}

#[test]
fn a_chosen_level_fills_the_round_and_is_remembered() {
    for (choice, level) in [(LevelChoice::Easy, Level::Easy), (LevelChoice::Hard, Level::Hard)] {
        let mut coach = coach(choice);
        assert_eq!(coach.settings().unwrap().level, choice);
        let round = round(&mut coach, &Scope::Daily, NOW);
        assert!(round.iter().all(|question| question.level == Some(level) && question.wanted.is_none()));
        assert_eq!(round.iter().map(|question| &question.topic).collect::<HashSet<_>>().len(), round.len());
    }
}

#[test]
fn when_a_level_runs_out_the_nearest_comes_and_says_so() {
    // Python'da zor hazır soru yok; en yakını orta, sonra kolay.
    let round = round(&mut coach(LevelChoice::Hard), &only("python"), NOW);
    assert_eq!(round.len(), 6);
    assert!(round.iter().all(|question| question.wanted == Some(Level::Hard)));

    let mut coach = coach(LevelChoice::Easy);
    let round = self::round(&mut coach, &only("python"), NOW);
    let (same, other): (Vec<_>, Vec<_>) = round.iter().partition(|q| q.level == Some(Level::Easy));
    assert!(same.len() == 3 && same.iter().all(|question| question.wanted.is_none()));
    assert!(other.iter().all(|question| question.wanted == Some(Level::Easy)));
}

#[test]
fn due_questions_come_back_whatever_the_level_is() {
    let mut coach = coach(LevelChoice::Hard);
    answer(&mut coach, "py-count-lines", false, NOW);
    let later = NOW + 5 * DAY;
    let round = round(&mut coach, &Scope::Daily, later);
    let back = round.iter().find(|question| question.id == "py-count-lines").unwrap();
    assert_eq!((back.reason, back.level, back.wanted), (Reason::Due, Some(Level::Easy), None));
}

#[test]
fn automatic_gets_easier_when_a_topic_is_weak() {
    let mut coach = coach(LevelChoice::Auto);
    for id in ["sql-sargable", "sql-composite", "sql-window", "sql-deadlock"] {
        answer(&mut coach, id, false, NOW);
    }
    let overview = coach.overview(NOW).unwrap();
    let sql = overview.topics.iter().find(|topic| topic.id == "sql").unwrap();
    assert_eq!((sql.state, sql.level, sql.own_level), (State::Weak, Level::Easy, None));
    let round = round(&mut coach, &Scope::Weak, NOW);
    let easy = round.iter().find(|question| question.id == "sql-exec-order").unwrap();
    assert_eq!((easy.reason, easy.wanted), (Reason::Weak, None));
}

#[test]
fn a_topic_can_have_its_own_level() {
    let mut coach = coach(LevelChoice::Hard);
    coach.set_topic_level("sql", Some(LevelChoice::Easy)).unwrap();
    assert!(coach.set_topic_level("cobol", Some(LevelChoice::Easy)).is_err());

    let level = |coach: &mut Coach, id: &str| {
        let topic = coach.overview(NOW).unwrap().topics.into_iter().find(|topic| topic.id == id).unwrap();
        (topic.level, topic.own_level)
    };
    assert_eq!(level(&mut coach, "sql"), (Level::Easy, Some(LevelChoice::Easy)));
    assert_eq!(level(&mut coach, "csharp"), (Level::Hard, None));
    let board = coach.score_board(NOW).unwrap();
    assert_eq!(board.topics.iter().find(|row| row.id == "sql").unwrap().level, Level::Easy);
    // Mentora da aynı seviye söylenir.
    let brief = coach.brief(18, NOW).unwrap();
    assert_eq!(brief.topics.iter().find(|topic| topic.id == "sql").unwrap().level, Level::Easy);

    coach.set_topic_level("sql", None).unwrap();
    assert_eq!(level(&mut coach, "sql"), (Level::Hard, None));
}

#[test]
fn deleting_a_topic_forgets_its_level() {
    let mut coach = coach(LevelChoice::Auto);
    let topic = coach.draft_topic("Kargo");
    coach.add_topic(&topic).unwrap();
    coach.set_topic_level(&topic.id, Some(LevelChoice::Hard)).unwrap();
    coach.remove_topic(&topic.id).unwrap();
    coach.add_topic(&topic).unwrap();
    let again = coach.overview(NOW).unwrap().topics.into_iter().find(|one| one.id == topic.id).unwrap();
    assert_eq!(again.own_level, None);
}

#[test]
fn a_question_without_a_level_is_kept_and_comes_last() {
    let mut coach = coach(LevelChoice::Medium);
    let old = Question {
        id: "gen-1".into(),
        level: None,
        concept: None,
        ..coach.bank().question("sql-window").unwrap().clone()
    };
    assert!(!serde_json::to_string(&old).unwrap().contains("level"), "eski kayıtla aynı biçim");
    coach.add_question(old).unwrap();
    let round = round(&mut coach, &only("sql"), NOW);
    let old = round.iter().find(|question| question.id == "gen-1").unwrap();
    assert_eq!((old.level, old.wanted), (None, Some(Level::Medium)));
}

#[test]
fn an_exercise_from_ready_questions_counts_the_other_levels() {
    let mut coach = coach(LevelChoice::Easy);
    let mut pick =
        |level| coach.pick_ready(&["python".into()], 5, level, NOW, &mut StdRng::seed_from_u64(1)).unwrap();
    // İstekteki seçim genel seçimin önündedir. Python: 3 kolay, 3 orta, zor yok.
    assert_eq!(pick(LevelChoice::Medium).1, 2);
    assert_eq!(pick(LevelChoice::Hard).1, 5);
}

/// "Mentora yazdır" düğmesi konunun adını istek olarak yazar; ad tanınmazsa aynı adla ikinci konu açılırdı.
#[test]
fn the_name_of_every_topic_is_recognised_as_that_topic() {
    for lang in [Lang::Tr, Lang::En] {
        let mut coach = coach(LevelChoice::Auto);
        let settings = Settings { lang, ..coach.settings().unwrap() };
        coach.save_settings(&settings).unwrap();
        for topic in &coach.bank().topics {
            assert!(coach.topics_in(&topic.name).contains(&topic.id), "{}", topic.name);
        }
    }
}
