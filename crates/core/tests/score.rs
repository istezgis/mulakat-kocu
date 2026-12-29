//! Skor tablosu: gerçek [`Coach`] ile yanıt verilir, tablo dışarıdan okunur.
//! Beklenen sayılar elle hesaplanmıştır.

use coach_core::Coach;
use coach_core::model::{Answer, Body, Job, Lang, Need, Origin, Question, Requirement, Topic};
use coach_core::schedule::DAY;
use coach_core::score::{PastExercise, ScoreRow};
use coach_core::session::Scope;
use coach_core::store::Store;
use rand::SeedableRng;
use rand::rngs::StdRng;

const NOW: i64 = 1_800_000_000;

fn coach() -> Coach {
    Coach::new(Store::in_memory().unwrap()).unwrap()
}

/// Konunun ilk şıklı sorusu. Açık uçlu soruda "eminim" sorulmadığı için testte şıklı olan kullanılır.
fn choice(coach: &Coach, topic: &str) -> Question {
    let is_choice = |q: &&Question| q.topic == topic && matches!(q.body, Body::Choice { .. });
    coach.bank().questions.iter().find(is_choice).unwrap().clone()
}

fn give(coach: &mut Coach, id: &str, correct: bool, sure: bool, exercise: Option<i64>, now: i64) {
    let Body::Choice { answer, wrong } = coach.bank().question(id).unwrap().body.clone() else {
        panic!("{id} şıklı soru değil");
    };
    let text = if correct { answer } else { wrong[0].t.clone() };
    coach.answer(id, &Answer::Choice { text }, sure, exercise, now).unwrap();
}

/// Aynı soruya art arda `times` yanıt.
fn repeat(coach: &mut Coach, id: &str, times: usize, correct: bool, now: i64) {
    for _ in 0..times {
        give(coach, id, correct, correct, None, now);
    }
}

fn row(coach: &mut Coach, topic: &str, now: i64) -> ScoreRow {
    coach.score_board(now).unwrap().topics.into_iter().find(|row| row.id == topic).unwrap()
}

fn exercise(coach: &mut Coach) -> PastExercise {
    coach.score_board(NOW).unwrap().exercises.remove(0)
}

/// Kullanıcının açtığı konu ve mentorun o konuya yazdığı sorular.
fn own_topic(coach: &mut Coach, ids: &[&str]) -> Topic {
    let topic = coach.draft_topic("Kafka Akışları");
    coach.add_topic(&topic).unwrap();
    for id in ids {
        let origin = Origin { author: "Claude".into(), lang: Lang::Tr, source: None, video: None };
        let question = Question {
            id: id.to_string(),
            topic: topic.id.clone(),
            origin: Some(origin),
            ..choice(coach, "sql")
        };
        coach.add_question(question).unwrap();
    }
    topic
}

#[track_caller]
fn close(actual: Option<f64>, expected: f64) {
    let actual = actual.expect("ölçülmüş olmalı");
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

#[test]
fn nothing_is_claimed_before_the_first_answer() {
    let mut coach = coach();
    let board = coach.score_board(NOW).unwrap();
    assert_eq!((board.answered, board.accuracy, board.overconfident), (0, None, 0));
    assert_eq!(board.topics.len(), coach.bank().topics.len());
    assert!(board.exercises.is_empty());
    let empty = |row: &ScoreRow| {
        row.score.is_none() && row.accuracy.is_none() && row.last.is_none() && row.change.is_none()
    };
    assert!(board.topics.iter().all(|row| empty(row) && row.answered == 0 && row.questions == 0));
}

#[test]
fn a_topic_is_measured_from_the_fourth_answer() {
    let mut coach = coach();
    let id = choice(&coach, "sql").id;
    repeat(&mut coach, &id, 3, true, NOW);
    let sql = row(&mut coach, "sql", NOW);
    // Puan için erken, ama doğruluk sayılan bir gerçektir ve gösterilir.
    assert_eq!((sql.score, sql.accuracy, sql.answered, sql.questions), (None, Some(1.0), 3, 1));
    repeat(&mut coach, &id, 1, true, NOW);
    close(row(&mut coach, "sql", NOW).score, 1.0);
    assert_eq!(row(&mut coach, "rust", NOW).score, None);
}

#[test]
fn accuracy_overconfidence_and_last_study_are_counted_per_topic() {
    let mut coach = coach();
    let (sql, rust) = (choice(&coach, "sql").id, choice(&coach, "rust").id);
    give(&mut coach, &sql, true, true, None, NOW - 2 * DAY);
    give(&mut coach, &sql, true, false, None, NOW - 2 * DAY);
    give(&mut coach, &sql, false, true, None, NOW - DAY);
    give(&mut coach, &sql, false, false, None, NOW - DAY);
    give(&mut coach, &rust, true, true, None, NOW);

    let row_sql = row(&mut coach, "sql", NOW);
    // Tahminle bulunan doğru da doğrudur: 2 / 4.
    assert_eq!((row_sql.accuracy, row_sql.overconfident, row_sql.last), (Some(0.5), 1, Some(NOW - DAY)));
    // Yeniden eskiye: 0, -0,25, 0,5, 1. (-0,2125 + 0,36125 + 0,614125) / 3,186625
    close(row_sql.score, 0.762_875 / 3.186_625);

    let board = coach.score_board(NOW).unwrap();
    assert_eq!((board.answered, board.accuracy, board.overconfident), (5, Some(0.6), 1));
}

#[test]
fn change_compares_with_thirty_days_ago() {
    let mut coach = coach();
    let id = choice(&coach, "sql").id;
    // Tam 30 gün önceki yanıt "o gün ölçülmüştü" sayılır.
    repeat(&mut coach, &id, 4, false, NOW - 30 * DAY);
    close(row(&mut coach, "sql", NOW).change, 0.0);
    repeat(&mut coach, &id, 4, true, NOW);
    // Eski puan 0. Yeni puan: ilk dört ağırlık / sekiz ağırlık = 1 / (1 + 0,85^4) = 0,657027.
    close(row(&mut coach, "sql", NOW).change, 0.657_027);
}

#[test]
fn change_is_unknown_when_the_past_was_not_measured() {
    let mut coach = coach();
    let id = choice(&coach, "sql").id;
    repeat(&mut coach, &id, 3, false, NOW - 40 * DAY);
    repeat(&mut coach, &id, 4, true, NOW - 29 * DAY);
    let sql = row(&mut coach, "sql", NOW);
    assert!(sql.score.is_some());
    assert_eq!(sql.change, None);
}

#[test]
fn exercise_keeps_its_latest_result() {
    let mut coach = coach();
    let ids: Vec<String> = ["sql", "rust", "csharp"].map(|topic| choice(&coach, topic).id).into();
    let first = coach.add_exercise("İlk", &ids, NOW - DAY).unwrap();
    let id = coach.add_exercise("Karışık", &ids, NOW).unwrap();
    give(&mut coach, &ids[0], true, true, Some(id), NOW);
    give(&mut coach, &ids[1], false, true, Some(id), NOW);
    // Egzersiz dışındaki yanıt sonuca karışmaz.
    give(&mut coach, &ids[2], true, true, None, NOW);

    let expected = |answered, correct| PastExercise {
        id,
        title: "Karışık".into(),
        at: NOW,
        total: 3,
        answered,
        correct,
    };
    let past = coach.score_board(NOW).unwrap().exercises;
    assert_eq!(past[0], expected(2, 1), "en yeni önce");
    assert_eq!((past[1].id, past[1].answered), (first, 0));

    // İkinci çözüşte sonuçlar değişir, sayı ikiye katlanmaz. Yanıt geçmişi ise hepsini tutar.
    give(&mut coach, &ids[0], false, false, Some(id), NOW + 60);
    give(&mut coach, &ids[1], true, true, Some(id), NOW + 60);
    give(&mut coach, &ids[2], true, true, Some(id), NOW + 60);
    assert_eq!(exercise(&mut coach), expected(3, 2));
    assert_eq!(coach.score_board(NOW).unwrap().answered, 6);
}

#[test]
fn removed_question_leaves_the_exercise_and_the_score() {
    let mut coach = coach();
    let topic = own_topic(&mut coach, &["gen-1", "gen-2"]);
    let id = coach.add_exercise("Kafka", &["gen-1".into(), "gen-2".into()], NOW).unwrap();
    give(&mut coach, "gen-1", true, true, Some(id), NOW);
    give(&mut coach, "gen-2", true, true, Some(id), NOW);

    assert!(coach.remove_question("gen-1").unwrap());
    // `total` egzersizin oluşturulduğu günkü soru sayısıdır; değişmez.
    let past = exercise(&mut coach);
    assert_eq!((past.total, past.answered, past.correct), (2, 1, 1));
    assert_eq!(row(&mut coach, &topic.id, NOW).answered, 1);
    let round = coach.start(&Scope::Exercise { id }, NOW + 2 * DAY, &mut StdRng::seed_from_u64(7)).unwrap();
    assert_eq!(round.iter().map(|q| q.id.as_str()).collect::<Vec<_>>(), ["gen-2"]);
}

#[test]
fn own_topic_is_scored_and_disappears_when_removed() {
    let mut coach = coach();
    let topic = own_topic(&mut coach, &["gen-1"]);
    let job = Job {
        company: "A".into(),
        role: "Dev".into(),
        from_posting: true,
        topics: vec!["sql".into(), topic.id.clone()],
        status: None,
    };
    coach.add_job(&job).unwrap();
    let sql = choice(&coach, "sql").id;
    give(&mut coach, &sql, true, true, None, NOW);
    repeat(&mut coach, "gen-1", 4, false, NOW);

    let own = row(&mut coach, &topic.id, NOW);
    assert_eq!((own.name.as_str(), own.score, own.answered), ("Kafka Akışları", Some(0.0), 4));

    assert!(coach.remove_topic(&topic.id).unwrap());
    let board = coach.score_board(NOW).unwrap();
    assert!(board.topics.iter().all(|row| row.id != topic.id));
    // Yalnızca SQL yanıtı kaldı.
    assert_eq!((board.answered, board.accuracy), (1, Some(1.0)));
    assert!(coach.bank().question("gen-1").is_none());
    let overview = coach.overview(NOW).unwrap();
    assert_eq!(overview.jobs[0].job.topics, ["sql"]);
    assert!(!coach.remove_topic("sql").unwrap(), "hazır konu silinemez");

    // Aynı adla yeniden açılan konu eski yanıtları geri getirmez.
    own_topic(&mut coach, &["gen-1"]);
    assert_eq!(row(&mut coach, &topic.id, NOW).answered, 0);
}

#[test]
fn removed_topic_leaves_the_exercise() {
    let mut coach = coach();
    let topic = own_topic(&mut coach, &["gen-1"]);
    let sql = choice(&coach, "sql").id;
    let id = coach.add_exercise("Karışık", &["gen-1".into(), sql.clone()], NOW).unwrap();
    give(&mut coach, "gen-1", true, true, Some(id), NOW);
    give(&mut coach, &sql, true, true, Some(id), NOW);
    coach.remove_topic(&topic.id).unwrap();
    // Tek tek soru silmekle aynı sonuç.
    let past = exercise(&mut coach);
    assert_eq!((past.total, past.answered, past.correct), (2, 1, 1));
}

#[test]
fn removed_topic_leaves_the_requirements() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("coach.db");
    let mut coach = Coach::open(&path).unwrap();
    let topic = own_topic(&mut coach, &["gen-1"]);
    let job =
        Job { company: "A".into(), role: "Dev".into(), from_posting: true, topics: vec![], status: None };
    let id = coach.add_job(&job).unwrap();
    let requirement = Requirement {
        id: 0,
        text: "Kafka deneyimi".into(),
        need: Need::Must,
        years: None,
        quote: "Kafka deneyimi".into(),
        topic: Some(topic.id.clone()),
        met: None,
    };
    coach.save_requirements(id, &[requirement]).unwrap();
    coach.remove_topic(&topic.id).unwrap();
    // Şart ilanda duruyor; konusu kalmadığı için kullanıcının kendisinin işaretlediği şartlara geçer.
    let left = Store::open(&path).unwrap().requirements(id).unwrap();
    assert_eq!((left.len(), left[0].text.as_str(), &left[0].topic), (1, "Kafka deneyimi", &None));
}
