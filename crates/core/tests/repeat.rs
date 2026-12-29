//! Tekrar kuralları ve 30 günlük kullanım denemesi.

use std::collections::{HashMap, HashSet};

use coach_core::Coach;
use coach_core::content::Bank;
use coach_core::model::{Answer, Body, Job, Lang, Origin, Question};
use coach_core::schedule::DAY;
use coach_core::session::{MAX_REPEATS, Reason, SESSION_SIZE, Scope};
use coach_core::store::Store;
use coach_core::view::{QuestionView, Settings};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

const NOW: i64 = 1_800_000_000;
const MINUTE: i64 = 60;

fn coach() -> Coach {
    Coach::new(Store::in_memory().unwrap()).unwrap()
}

fn rng() -> StdRng {
    StdRng::seed_from_u64(7)
}

fn only(topic: &str) -> Scope {
    Scope::Topics { ids: vec![topic.into()] }
}

fn start(coach: &mut Coach, scope: &Scope, now: i64) -> Vec<QuestionView> {
    coach.start(scope, now, &mut rng()).unwrap()
}

fn give(coach: &mut Coach, id: &str, correct: bool, sure: bool, now: i64) -> f64 {
    let answer = match coach.bank().question(id).unwrap().body.clone() {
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
    coach.answer(id, &answer, sure, None, now).unwrap().next_in_days
}

/// Mentorun yazmış olabileceği bir soru.
fn written(id: &str, topic: &str, concept: &str) -> Question {
    let questions = Bank::embedded(Lang::Tr).unwrap().questions;
    let model = questions.into_iter().find(|q| matches!(q.body, Body::Choice { .. })).unwrap();
    Question {
        id: id.into(),
        topic: topic.into(),
        q: format!("{id} sorusu"),
        concept: Some(concept.into()),
        origin: Some(Origin { author: "Claude".into(), lang: Lang::Tr, source: None, video: None }),
        ..model
    }
}

fn ids(round: &[QuestionView]) -> HashSet<String> {
    round.iter().map(|question| question.id.clone()).collect()
}

#[test]
fn every_built_in_question_has_one_concept() {
    let raw: HashMap<String, Vec<String>> =
        serde_json::from_str(include_str!("../content/concepts.json")).unwrap();
    for lang in [Lang::Tr, Lang::En] {
        let questions = Bank::embedded(lang).unwrap().questions;
        assert!(questions.iter().all(|question| question.concept.is_some()));
        assert_eq!(raw.values().map(Vec::len).sum::<usize>(), questions.len());
    }
}

#[test]
fn a_question_answered_today_does_not_return_in_any_round() {
    let mut coach = coach();
    let mut seen = HashSet::new();
    // Karışık tur, tek konu, seviye değişimi: hepsi aynı akşam.
    for (turn, scope) in [Scope::Daily, only("rust"), only("rust"), Scope::Daily].iter().enumerate() {
        let level = ["easy", "hard", "medium", "auto"][turn];
        let level = coach_core::level::LevelChoice::parse(level).unwrap();
        let settings = Settings { level, ..coach.settings().unwrap() };
        coach.save_settings(&settings).unwrap();
        for question in start(&mut coach, scope, NOW + turn as i64 * 10 * MINUTE) {
            assert!(seen.insert(question.id.clone()), "{} aynı gün yeniden geldi", question.id);
            give(&mut coach, &question.id, false, true, NOW + turn as i64 * 10 * MINUTE);
        }
    }
    // Rust'ın altı sorusu bitti: tur eski sorularla doldurulmaz, boş kalır.
    assert!(start(&mut coach, &only("rust"), NOW + 60 * MINUTE).is_empty());
    let (picked, _) =
        coach.pick_ready(&["rust".into()], 5, Default::default(), NOW + 60 * MINUTE, &mut rng()).unwrap();
    assert!(picked.is_empty());
}

#[test]
fn an_exercise_opened_again_brings_only_what_is_left() {
    let mut coach = coach();
    let all = ["sql-window".to_string(), "sql-deadlock".to_string()];
    let id = coach.add_exercise("SQL", &all, NOW).unwrap();
    give(&mut coach, "sql-window", true, true, NOW);
    let left = start(&mut coach, &Scope::Exercise { id }, NOW + MINUTE);
    assert_eq!(ids(&left), HashSet::from(["sql-deadlock".to_string()]));
    assert_eq!(start(&mut coach, &Scope::Exercise { id }, NOW + 2 * DAY).len(), 2);
}

#[test]
fn midnight_does_not_bring_back_a_question_solved_minutes_ago() {
    let mut coach = coach();
    for minute in (0..24 * 60).step_by(30) {
        let now = NOW + minute * MINUTE;
        let round = start(&mut coach, &only("sql"), now);
        assert!(round.iter().all(|q| q.last.as_ref().is_none_or(|last| now - last.at >= 8 * 3600)));
        for question in round {
            give(&mut coach, &question.id, false, true, now);
        }
    }
}

#[test]
fn late_reviews_wait_in_line_and_none_is_lost() {
    let mut coach = coach();
    let all: Vec<String> = coach.bank().askable().map(|q| q.id.clone()).take(40).collect();
    for id in &all {
        give(&mut coach, id, false, false, NOW);
    }
    let later = NOW + 2 * DAY;
    let waiting = coach.overview(later).unwrap().due;
    assert_eq!(waiting, 39, "iki soru aynı kavramı ölçer");
    let round = start(&mut coach, &Scope::Daily, later);
    assert_eq!(round.iter().filter(|q| q.last.is_some()).count(), MAX_REPEATS);
    assert_eq!(round.len(), SESSION_SIZE);
    for question in round.iter().filter(|q| q.last.is_some()) {
        give(&mut coach, &question.id, true, true, later);
    }
    assert_eq!(coach.overview(later).unwrap().due, waiting - MAX_REPEATS);
    // Kullanıcı isterse bekleyenleri art arda çözer.
    let more = start(&mut coach, &Scope::Due, later);
    assert!(more.len() == SESSION_SIZE && more.iter().all(|q| q.reason == Reason::Due));
}

#[test]
fn a_due_concept_comes_with_another_question_and_a_right_answer_settles_it() {
    let mut coach = coach();
    give(&mut coach, "no-stampede", true, true, NOW);
    coach.add_question(written("gen-1", "nosql", "cache-stampede")).unwrap();
    let due = NOW + 3 * DAY + 1;
    let round = start(&mut coach, &Scope::Daily, due);
    let back = round.iter().find(|q| q.reason == Reason::Due).unwrap();
    assert_eq!((back.id.as_str(), back.last.clone()), ("gen-1", None));
    assert_eq!(back.related.as_ref().unwrap().at, NOW);

    // Kavram kaldığı yerden sürer: 3 gün × 2,3. Eski soru da beklemeye geçer.
    assert!((give(&mut coach, "gen-1", true, true, due) - 6.9).abs() < 0.01);
    assert_eq!(coach.overview(due + 2 * DAY).unwrap().due, 0);
    // Elde yenisi kalmayınca en uzun süredir görülmeyen soru gelir.
    let round = start(&mut coach, &Scope::Due, due + 7 * DAY);
    assert_eq!(ids(&round), HashSet::from(["no-stampede".to_string()]));
}

#[test]
fn a_wrong_answer_to_the_other_question_brings_the_concept_back_the_next_day() {
    let mut coach = coach();
    give(&mut coach, "no-stampede", true, true, NOW);
    coach.add_question(written("gen-1", "nosql", "cache-stampede")).unwrap();
    give(&mut coach, "gen-1", false, false, NOW + 3 * DAY);
    assert_eq!(coach.overview(NOW + 3 * DAY + MINUTE).unwrap().due, 0);
    assert_eq!(coach.overview(NOW + 4 * DAY + MINUTE).unwrap().due, 1);
}

#[test]
fn mistakes_can_be_solved_again_the_same_day_without_moving_the_review() {
    let mut coach = coach();
    give(&mut coach, "sql-window", false, true, NOW);
    give(&mut coach, "sql-deadlock", true, true, NOW);
    let again = start(&mut coach, &Scope::Mistakes, NOW + MINUTE);
    assert_eq!(ids(&again), HashSet::from(["sql-window".to_string()]));
    assert_eq!(coach.overview(NOW + MINUTE).unwrap().mistakes, 1);

    assert!(give(&mut coach, "sql-window", true, true, NOW + MINUTE) < 0.5);
    assert!(start(&mut coach, &Scope::Mistakes, NOW + 2 * MINUTE).is_empty());
    assert_eq!(coach.overview(NOW + DAY).unwrap().due, 1, "yarınki tekrar yerinde durur");
}

#[test]
fn a_question_left_unanswered_goes_behind_the_others() {
    let mut coach = coach();
    let first = start(&mut coach, &Scope::Daily, NOW).remove(0).id;
    coach.mark_shown(&first);
    assert!((0..20).all(|seed| {
        let round = coach.start(&Scope::Daily, NOW, &mut StdRng::seed_from_u64(seed)).unwrap();
        !ids(&round).contains(&first)
    }));
}

#[test]
fn new_questions_are_written_when_few_are_left_and_never_more_than_twice_a_day() {
    let mut coach = coach();
    assert!(!coach.refill_is_due(NOW).unwrap(), "hiç yanıt yokken zayıf konu bilinmez");
    let job = |topics: &[&str]| Job {
        company: "A".into(),
        role: "Dev".into(),
        from_posting: true,
        topics: topics.iter().map(|topic| topic.to_string()).collect(),
        status: None,
    };
    coach.add_job(&job(&["payments", "sql"])).unwrap();
    coach.add_job(&Job { role: "Lead".into(), ..job(&["payments"]) }).unwrap();
    for id in ["rs-ownership", "rs-result", "rs-match", "rs-borrow-retain"] {
        give(&mut coach, id, false, true, NOW);
    }
    // Rust hem zayıf hem en çok çalışılan; ödemeler en çok istenen. Kimsenin istemediği konu yok.
    assert_eq!(coach.running_low(9, NOW).unwrap(), ["rust", "payments", "sql"]);
    // Yeni soru gelince konu listeden çıkar.
    for number in 0..5 {
        let new = Question {
            level: Some(coach_core::level::Level::Medium),
            ..written(&format!("gen-{number}"), "payments", &format!("idea-{number}"))
        };
        coach.add_question(new).unwrap();
    }
    assert_eq!(coach.running_low(9, NOW).unwrap(), ["rust", "sql"]);

    // Günün başından başla ki saat dilimi ne olursa olsun hepsi aynı güne düşsün.
    let midnight = Store::in_memory().unwrap().day_start(NOW + DAY).unwrap();
    assert!(coach.refill_is_due(midnight).unwrap());
    // Mentora hiç ulaşılamadıysa hak yanmaz, ama bir saat beklenir.
    let id = coach.start_writing(true, midnight).unwrap();
    coach.finish_writing(id, 0, Some("offline")).unwrap();
    assert!(!coach.refill_is_due(midnight + 30 * MINUTE).unwrap());
    for hour in [2, 7] {
        assert!(coach.refill_is_due(midnight + hour * 3600).unwrap());
        let id = coach.start_writing(true, midnight + hour * 3600).unwrap();
        coach.finish_writing(id, 7, None).unwrap();
        // İki parti aynı beş saatlik hakka düşmez.
        assert!(!coach.refill_is_due(midnight + (hour + 4) * 3600).unwrap());
    }
    assert!(!coach.refill_is_due(midnight + 13 * 3600).unwrap());
    let id = coach.start_writing(false, midnight + 14 * 3600).unwrap();
    coach.finish_writing(id, 3, None).unwrap();
    let today = coach.refill(midnight + 15 * 3600).unwrap();
    assert_eq!((today.added, today.batches, today.max), (17, 2, 2));
    assert!(coach.refill_is_due(midnight + 27 * 3600).unwrap());

    coach.save_settings(&Settings { refill: false, ..coach.settings().unwrap() }).unwrap();
    assert!(!coach.refill_is_due(midnight + 27 * 3600).unwrap());
}

#[test]
fn after_a_usage_limit_nothing_is_written_until_the_next_day() {
    let mut coach = coach();
    give(&mut coach, "rs-ownership", false, true, NOW);
    let midnight = Store::in_memory().unwrap().day_start(NOW + DAY).unwrap();
    let hits_the_limit = |coach: &Coach, at: i64| {
        let id = coach.start_writing(true, at).unwrap();
        coach.finish_writing(id, 0, Some("limit")).unwrap();
    };
    hits_the_limit(&coach, midnight + 8 * 3600);
    assert!(!coach.refill_is_due(midnight + 20 * 3600).unwrap());
    assert!(coach.refill_is_due(midnight + 25 * 3600).unwrap());
    // Gece yarısına bir saat kala dolduysa yeni gün başlar başlamaz denenmez.
    hits_the_limit(&coach, midnight + 47 * 3600);
    assert!(!coach.refill_is_due(midnight + 49 * 3600).unwrap());
    assert!(coach.refill_is_due(midnight + 53 * 3600).unwrap());
}

#[test]
fn the_mentor_is_told_which_concepts_need_another_question() {
    let mut coach = coach();
    give(&mut coach, "sql-window", true, true, NOW);
    give(&mut coach, "sql-deadlock", false, true, NOW);
    let brief = coach.topic_brief(&["sql".into()], NOW).unwrap();
    assert_eq!(brief.topics.len(), 1);
    assert_eq!(brief.topics[0].vary, ["lock-ordering", "window-functions"]);
    let known = brief.topics[0].existing.iter().find(|known| known.q.contains("deadlock")).unwrap();
    assert_eq!(known.concept.as_deref(), Some("lock-ordering"));
    // Kardeş soru yazılınca istek kalkar.
    coach.add_question(written("gen-1", "sql", "lock-ordering")).unwrap();
    assert_eq!(coach.topic_brief(&["sql".into()], NOW).unwrap().topics[0].vary, ["window-functions"]);
}

#[test]
fn a_near_copy_is_recognised_only_inside_its_topic() {
    let coach = coach();
    let known = coach.bank().question("ms-order").unwrap();
    let copy = Question { id: "x".into(), q: format!("{} Kısaca anlat.", known.q), ..known.clone() };
    assert!(coach.has_copy_of(&copy));
    assert!(!coach.has_copy_of(&Question { topic: "sql".into(), ..copy }));
}

// ---- 30 günlük deneme ----

/// Bir kullanıcının alışkanlığı.
struct Habit {
    name: &'static str,
    rounds: usize,
    /// Doğru bilme olasılığı ve emin olma olasılığı.
    right: f64,
    sure: f64,
    /// Her ikinci turu bu konuda açar.
    topic: Option<&'static str>,
    /// Mentorun günde eklediği soru.
    written: usize,
    /// Günün sonunda "Zamanı gelen tekrarları çöz" ile kaç tur açar?
    reviews: usize,
}

#[derive(Default)]
struct Outcome {
    asked: usize,
    repeats: usize,
    same_day: usize,
    most_in_a_round: usize,
    shortest_gap: Option<i64>,
    early: usize,
    late: Vec<i64>,
    empty: usize,
    left: usize,
}

fn thirty_days(habit: &Habit) -> Outcome {
    let mut coach = coach();
    let mut rng = StdRng::seed_from_u64(42);
    let mut result = Outcome::default();
    let mut answered: HashMap<String, i64> = HashMap::new();
    // Kavram → kullanıcıya söylenen tekrar zamanı.
    let mut promised: HashMap<String, i64> = HashMap::new();
    let topics: Vec<String> = coach.bank().topics.iter().map(|topic| topic.id.clone()).collect();
    for day in 0..30 {
        for number in 0..habit.written {
            let id = format!("gen-{day}-{number}");
            let topic = &topics[(day as usize * habit.written + number) % topics.len()];
            // Dörtte biri bilinen bir kavramı yeniden sorar.
            let old =
                coach.bank().questions.iter().find(|q| q.topic == *topic).unwrap().concept().to_string();
            let concept = if number % 4 == 0 { old } else { format!("idea-{id}") };
            coach.add_question(written(&id, topic, &concept)).unwrap();
        }
        for turn in 0..habit.rounds + habit.reviews {
            // Akşam çalışması: turlar 15 dakika arayla.
            let now = NOW + day * DAY + turn as i64 * 15 * MINUTE;
            let asked_for = turn >= habit.rounds;
            let scope = match habit.topic {
                _ if asked_for => Scope::Due,
                Some(topic) if turn % 2 == 1 => only(topic),
                _ => Scope::Daily,
            };
            let round = coach.start(&scope, now, &mut rng).unwrap();
            result.empty += usize::from(round.is_empty() && !asked_for);
            let mut repeats = 0;
            for question in round {
                let concept = coach.bank().question(&question.id).unwrap().concept().to_string();
                result.asked += 1;
                if let Some(before) = answered.insert(question.id.clone(), now) {
                    repeats += 1;
                    let gap = now - before;
                    result.same_day += usize::from(gap < DAY / 2);
                    result.shortest_gap = Some(result.shortest_gap.map_or(gap, |known| known.min(gap)));
                }
                if question.reason == Reason::Due {
                    let wait = now - promised[&concept];
                    result.early += usize::from(wait < 0);
                    result.late.push(wait / DAY);
                }
                let (correct, sure) = (rng.random_bool(habit.right), rng.random_bool(habit.sure));
                let days = give(&mut coach, &question.id, correct, sure, now);
                promised.insert(concept, now + (days * DAY as f64) as i64 - 1);
            }
            result.repeats += repeats;
            // İstenen tekrar turu sınırın dışındadır.
            if !asked_for {
                result.most_in_a_round = result.most_in_a_round.max(repeats);
            }
        }
    }
    result.left = coach.overview(NOW + 30 * DAY).unwrap().due;
    result.late.sort_unstable();
    result
}

#[test]
fn thirty_days_of_practice_without_same_day_repeats() {
    let steady = Habit {
        name: "günde 2 tur, iyi",
        rounds: 2,
        right: 0.8,
        sure: 0.8,
        topic: None,
        written: 0,
        reviews: 0,
    };
    let weak = Habit { right: 0.45, sure: 0.6, ..steady };
    let heavy = Habit { rounds: 8, right: 0.6, sure: 0.7, topic: Some("rust"), ..steady };
    let habits = [
        Habit { name: "günde 2 tur, zorlanan", ..weak },
        Habit { name: "günde 8 tur, tek konu ağırlıklı", ..heavy },
        Habit { name: "günde 2 tur, mentor yazıyor", written: 14, ..weak },
        Habit { name: "günde 8 tur, mentor yazıyor", written: 14, ..heavy },
        Habit { name: "günde 2 tur ve 1 tekrar turu, iyi", reviews: 1, ..steady },
        Habit {
            name: "günde 2 tur ve 2 tekrar turu, zorlanan, mentor yazıyor",
            written: 14,
            reviews: 2,
            ..weak
        },
        steady,
    ];
    for habit in &habits {
        let result = thirty_days(habit);
        let middle = result.late.get(result.late.len() / 2);
        println!(
            "{}: {} soru, {} birebir tekrar (%{:.0}), aynı gün {}, turda en çok {}, en kısa ara {:.1} saat, \
             tekrar gecikmesi ortanca {:?} gün, en çok {:?}, boş tur {}, sonda bekleyen {}",
            habit.name,
            result.asked,
            result.repeats,
            100.0 * result.repeats as f64 / result.asked as f64,
            result.same_day,
            result.most_in_a_round,
            result.shortest_gap.unwrap_or(0) as f64 / 3600.0,
            middle,
            result.late.last(),
            result.empty,
            result.left,
        );
        assert_eq!((result.same_day, result.early), (0, 0), "{}", habit.name);
        assert!(result.most_in_a_round <= MAX_REPEATS, "{}", habit.name);
        assert!(result.shortest_gap.is_none_or(|gap| gap >= 8 * 3600), "{}", habit.name);
    }
}
