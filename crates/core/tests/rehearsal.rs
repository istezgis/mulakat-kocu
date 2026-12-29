//! Mülakat provası: adımlar, süre, kayıt ve quizden ayrılık.

use coach_core::Coach;
use coach_core::model::{Job, Lang};
use coach_core::rehearsal::{Format, Kind, Planned, Rehearsal, Report, Review, Setup, Step};
use coach_core::schedule::DAY;
use coach_core::session::{Reason, Scope};
use coach_core::store::Store;
use rand::SeedableRng;
use rand::rngs::StdRng;

fn setup(job: Option<i64>) -> Setup {
    Setup { job, lang: Lang::En, format: Format::Written, kind: Kind::Mixed, minutes: 10 }
}

fn plan(count: usize) -> Vec<Planned> {
    (1..=count)
        .map(|number| Planned {
            question: format!("Soru {number}"),
            topic: (number != 2).then(|| "sql".to_string()),
            concept: Some(format!("prova-{number}")),
            looks_for: vec!["bir".into(), "iki".into()],
        })
        .collect()
}

fn rehearsal(count: usize) -> Rehearsal {
    Rehearsal::new(setup(None), "Örnek".into(), "Dev".into(), "Claude".into(), plan(count), 5).unwrap()
}

fn asked(rehearsal: &Rehearsal) -> (String, bool) {
    match rehearsal.step() {
        Step::Ask { asked, follow_up, .. } => (asked, follow_up),
        other => panic!("soru beklenirken {other:?}"),
    }
}

fn review(question: usize, points: u8) -> Review {
    Review {
        question,
        points,
        good: "g".into(),
        missing: "eksik".into(),
        strong: "güçlü".into(),
        fixes: vec![],
    }
}

#[test]
fn each_question_gets_at_most_one_follow_up() {
    let mut run = rehearsal(2);
    run.answer(" ilk ", 30, None).unwrap();
    assert_eq!(run.step(), Step::Deciding);
    run.follow_up(Some(" Peki ya sonra? ".into())).unwrap();
    assert_eq!(asked(&run), ("Peki ya sonra?".into(), true));
    run.answer("takip", 20, None).unwrap();
    assert_eq!(asked(&run), ("Soru 2".into(), false), "ikinci takip sorusu yok");
    run.answer("ikinci", 10, None).unwrap();
    run.follow_up(None).unwrap();
    assert_eq!(run.step(), Step::Done);
    assert_eq!((run.spent(), run.answered()), (60, vec![0, 1]));
    assert_eq!(run.replies[0].text, "ilk");
}

#[test]
fn a_step_out_of_turn_is_refused_and_changes_nothing() {
    let mut run = rehearsal(1);
    assert!(run.follow_up(None).is_err());
    run.answer("a", 1, None).unwrap();
    let before = run.clone();
    assert!(run.answer("iki kez basıldı", 1, None).is_err());
    assert_eq!(run, before);
    run.end();
    assert!(run.answer("bitti", 1, None).is_err() && run.follow_up(None).is_err());
}

#[test]
fn a_skipped_question_moves_on_and_is_not_reviewed() {
    let mut run = rehearsal(2);
    run.answer("  ", 5, None).unwrap();
    assert_eq!(asked(&run).0, "Soru 2");
    assert!(run.answered().is_empty());
}

#[test]
fn time_up_ends_after_the_current_answer() {
    let mut run = rehearsal(3);
    run.answer("uzun", 600, None).unwrap();
    assert_eq!(run.step(), Step::Done, "süre dolunca takip sorusu da gelmez");
    assert_eq!(run.answered(), [0]);
}

#[test]
fn the_plan_fits_the_time() {
    let count = |kind, minutes| Setup { kind, minutes, ..setup(None) }.questions();
    assert_eq!([10, 20, 30].map(|minutes| count(Kind::Technical, minutes)), [3, 6, 10]);
    assert_eq!([10, 20, 30].map(|minutes| count(Kind::Case, minutes)), [1, 3, 5]);
    assert_eq!(count(Kind::Intro, 0), 3, "sınır dışı süre provayı boş bırakmaz");
}

#[test]
fn an_empty_plan_is_refused() {
    assert!(Rehearsal::new(setup(None), "".into(), "".into(), "".into(), vec![], 0).is_err());
}

fn coach() -> (Coach, i64) {
    let mut coach = Coach::new(Store::in_memory().unwrap()).unwrap();
    let job = Job {
        company: "Örnek".into(),
        role: "Dev".into(),
        from_posting: true,
        topics: vec!["sql".into()],
        status: None,
    };
    let id = coach.add_job(&job).unwrap();
    (coach, id)
}

#[test]
fn a_rehearsal_survives_a_restart_and_the_removal_of_its_job() {
    let (mut coach, job) = coach();
    let mut run = coach.start_rehearsal(setup(Some(job)), "Claude", plan(2), 9).unwrap();
    run.answer("cevap", 40, None).unwrap();
    coach.save_rehearsal(&run).unwrap();
    assert_eq!(coach.rehearsal(run.id).unwrap(), run, "yarım kalan prova aynı adımdan sürer");

    coach.remove_job(job).unwrap();
    let kept = coach.rehearsal(run.id).unwrap();
    assert_eq!((kept.setup.job, kept.company.as_str()), (None, "Örnek"));
    coach.remove_rehearsal(run.id).unwrap();
    assert!(coach.rehearsals().unwrap().is_empty());
}

#[test]
fn the_score_stands_beside_the_quiz_score_not_in_it() {
    let (mut coach, job) = coach();
    let mut run = coach.start_rehearsal(setup(Some(job)), "Claude", plan(2), 9).unwrap();
    assert_eq!(coach.readiness().unwrap()[0].rehearsal, None);
    let reviews = vec![review(0, 4), review(1, 1)];
    run.report = Some(Report { author: "Claude".into(), at: 10, summary: "s".into(), reviews });
    coach.save_rehearsal(&run).unwrap();

    let row = coach.readiness().unwrap().remove(0);
    let last = row.rehearsal.unwrap();
    assert_eq!((last.at, last.score, last.count), (9, 0.625, 1));
    assert_eq!(row.score, None, "quiz yanıtı yokken prova skor üretmez");
    assert_eq!(coach.overview(9).unwrap().answered, 0);
}

#[test]
fn a_hard_question_comes_back_tomorrow_without_counting_as_an_answer() {
    let (mut coach, job) = coach();
    let mut run = coach.start_rehearsal(setup(Some(job)), "Claude", plan(2), 0).unwrap();
    assert!(coach.repeat_later(run.id, 0, 0).is_err(), "değerlendirilmeden eklenmez");
    let reviews = vec![review(0, 1), review(1, 1)];
    run.report = Some(Report { author: "Claude".into(), at: 0, summary: "s".into(), reviews });
    coach.save_rehearsal(&run).unwrap();

    assert_eq!(coach.repeat_later(run.id, 0, 0).unwrap().repeated, [0]);
    assert_eq!(coach.repeat_later(run.id, 0, 0).unwrap().repeated, [0], "ikinci basış bir şey eklemez");
    assert!(coach.repeat_later(run.id, 1, 0).is_err(), "konusu olmayan soru eklenmez");

    let mut rng = StdRng::seed_from_u64(1);
    assert!(coach.start(&Scope::Due, 60, &mut rng).unwrap().is_empty());
    let due = coach.start(&Scope::Due, DAY + 60, &mut rng).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!((due[0].q.as_str(), due[0].reason), ("Soru 1", Reason::Due));
    assert!(due[0].last.is_none() && due[0].related.is_none());
    assert_eq!(coach.overview(DAY + 60).unwrap().answered, 0);
}

#[test]
fn the_brief_uses_only_this_job_and_what_was_asked_before() {
    let (mut coach, job) = coach();
    let other = Job {
        company: "Öteki".into(),
        role: "Başka".into(),
        from_posting: true,
        topics: vec!["sql".into()],
        status: None,
    };
    let other = coach.add_job(&other).unwrap();
    coach.attach(job, "a.txt", "Bu işin ilanı SQL ister ve ekip çalışmasına önem verir.".as_bytes()).unwrap();
    coach.attach(other, "b.txt", "Öteki ilan SQL ister ve uzaktan çalışmaya izin verir.".as_bytes()).unwrap();
    coach.start_rehearsal(setup(Some(job)), "Claude", plan(2), 0).unwrap();

    let brief = coach.rehearsal_brief(setup(Some(job)), 1).unwrap();
    assert_eq!(brief.case.brief.lang, Lang::En, "provanın dili arayüzden bağımsız");
    assert_eq!(brief.case.brief.documents.len(), 1);
    assert!(brief.case.brief.documents[0].text.contains("Bu işin ilanı"));
    assert_eq!(brief.asked_before, ["Soru 1", "Soru 2"]);
    assert!(coach.rehearsal_brief(setup(None), 1).is_err());
}
