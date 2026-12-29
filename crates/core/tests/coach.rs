//! Çekirdeğin dışarıdan görünen davranışları.
//!
//! `tests/` klasöründeki dosyalar ayrı bir proje gibi derlenir ve yalnızca `pub` olanı görür;
//! yani uygulamanın kullandığı kapının aynısından girerler (.NET'teki ayrı xUnit projesi).

use std::collections::{HashMap, HashSet};

use coach_core::Coach;
use coach_core::content::Bank;
use coach_core::grading::grade;
use coach_core::mastery;
use coach_core::model::{Answer, Body, Job, Lang, Origin, Outcome, Question};
use coach_core::schedule::{self, DAY};
use coach_core::session::{self, Reason, SESSION_SIZE, Scope};
use coach_core::store::Store;
use coach_core::view::LastAnswer;
use rand::SeedableRng;
use rand::rngs::StdRng;

const NOW: i64 = 1_800_000_000;

/// Sabit tohum: "rastgele" testler her çalıştırmada aynı sonucu verir.
fn rng() -> StdRng {
    StdRng::seed_from_u64(7)
}

fn coach() -> Coach {
    Coach::new(Store::in_memory().unwrap()).unwrap()
}

/// Sorunun doğru ya da bilerek yanlış yanıtı.
fn reply(question: &Question, correct: bool) -> Answer {
    match &question.body {
        Body::Choice { answer, wrong } => {
            Answer::Choice { text: if correct { answer.clone() } else { wrong[0].t.clone() } }
        }
        Body::Order { steps } => {
            let mut steps = steps.clone();
            if !correct {
                steps.reverse();
            }
            Answer::Order { steps }
        }
        Body::Recall { points } => Answer::Recall { covered: if correct { points.len() } else { 0 } },
    }
}

fn give(coach: &mut Coach, id: &str, correct: bool, confident: bool, now: i64) -> Outcome {
    let question = coach.bank().question(id).unwrap().clone();
    coach.answer(id, &reply(&question, correct), confident, None, now).unwrap().outcome
}

fn ids_of(coach: &Coach, topic: &str) -> Vec<String> {
    coach.bank().askable().filter(|q| q.topic == topic).map(|q| q.id.clone()).collect()
}

fn mentor_question(id: &str, lang: Lang) -> Question {
    let mut question = Bank::embedded(lang)
        .unwrap()
        .questions
        .into_iter()
        .find(|q| matches!(q.body, Body::Choice { .. }))
        .unwrap();
    question.id = id.into();
    question.origin = Some(Origin { author: "Claude".into(), lang, source: None, video: None });
    question
}

#[test]
fn both_languages_have_the_same_questions() {
    let shape = |lang| -> HashMap<String, (String, &'static str)> {
        Bank::embedded(lang)
            .unwrap()
            .questions
            .into_iter()
            .map(|q| {
                let kind = match q.body {
                    Body::Choice { .. } => "choice",
                    Body::Order { .. } => "order",
                    Body::Recall { .. } => "recall",
                };
                (q.id, (q.topic, kind))
            })
            .collect()
    };
    let tr = shape(Lang::Tr);
    assert_eq!(tr.len(), 127, "108 sorulan, 19 emekli");
    assert_eq!(tr, shape(Lang::En));
}

#[test]
fn every_embedded_question_accepts_its_own_answer() {
    for question in Bank::embedded(Lang::Tr).unwrap().questions {
        assert_eq!(
            grade(&question, &reply(&question, true), true).unwrap(),
            Outcome::Solid,
            "{}",
            question.id
        );
        assert!(!grade(&question, &reply(&question, false), true).unwrap().is_correct(), "{}", question.id);
    }
}

#[test]
fn confidence_changes_the_outcome() {
    let question = mentor_question("x", Lang::Tr);
    let outcome = |correct, sure| grade(&question, &reply(&question, correct), sure).unwrap();
    assert_eq!(outcome(true, false), Outcome::Lucky);
    assert_eq!(outcome(false, false), Outcome::Wrong);
    assert_eq!(outcome(false, true), Outcome::Overconfident);
}

#[test]
fn answer_of_the_wrong_kind_is_rejected() {
    let question = mentor_question("x", Lang::Tr);
    assert!(grade(&question, &Answer::Recall { covered: 1 }, true).is_err());
}

#[test]
fn intervals_grow_when_known_and_reset_when_not() {
    let first = schedule::next(None, None, Outcome::Solid, NOW);
    assert_eq!((first.interval, first.due), (3.0, NOW + 3 * DAY));
    let second = schedule::next(Some(first), Some(NOW), Outcome::Solid, first.due);
    assert!((second.interval - 6.9).abs() < 1e-9);
    let forgotten = schedule::next(Some(second), Some(first.due), Outcome::Overconfident, second.due);
    assert_eq!(forgotten.due, second.due + DAY / 2);
    assert!(forgotten.ease < second.ease);

    let (mut card, mut last) = (first, NOW);
    for _ in 0..50 {
        let due = card.due;
        card = schedule::next(Some(card), Some(last), Outcome::Solid, due);
        last = due;
    }
    assert_eq!(card.interval, 120.0);
}

/// Erken doğru yanıt aralığı tam uzatmaz; açıklamayı yeni okuyanın doğrusu hiç uzatmaz.
#[test]
fn an_early_right_answer_counts_only_for_the_time_that_passed() {
    let card = schedule::Card { interval: 10.0, ease: 2.0, due: NOW + 10 * DAY, streak: 2 };
    let half = schedule::next(Some(card), Some(NOW), Outcome::Solid, NOW + 5 * DAY);
    assert_eq!(half.interval, 15.0);

    let missed = schedule::next(None, None, Outcome::Overconfident, NOW);
    assert_eq!(schedule::next(Some(missed), Some(NOW), Outcome::Solid, NOW + 600), missed);
    // Yanlışsa bekleme süresine bakılmaz.
    assert_eq!(schedule::next(Some(card), Some(NOW), Outcome::Wrong, NOW + 600).interval, 1.0);
}

#[test]
fn mastery_needs_evidence_and_favours_recent_answers() {
    use Outcome::{Solid, Wrong};
    assert_eq!(mastery::score(&[Solid; 3]), None);
    let improving = mastery::score(&[Solid, Solid, Wrong, Wrong]).unwrap();
    let declining = mastery::score(&[Wrong, Wrong, Solid, Solid]).unwrap();
    assert!(improving > declining);
}

#[test]
fn first_session_is_full_varied_and_unique() {
    let round = coach().start(&Scope::Daily, NOW, &mut rng()).unwrap();
    let ids: HashSet<_> = round.iter().map(|q| &q.id).collect();
    let topics: HashSet<_> = round.iter().map(|q| &q.topic).collect();
    assert_eq!((round.len(), ids.len(), topics.len()), (SESSION_SIZE, SESSION_SIZE, SESSION_SIZE));
    assert!(round.iter().all(|q| q.reason == Reason::New));
}

#[test]
fn due_questions_return_but_do_not_fill_the_session() {
    let mut coach = coach();
    for topic in ["csharp", "sql"] {
        for id in ids_of(&coach, topic) {
            give(&mut coach, &id, true, true, NOW);
        }
    }
    let later = coach.start(&Scope::Daily, NOW + 4 * DAY, &mut rng()).unwrap();
    assert_eq!(later.iter().filter(|q| q.last.is_some()).count(), session::MAX_REPEATS);
    assert_eq!(later.len(), SESSION_SIZE);
    // Henüz vakti gelmediyse eski soru araya girmez.
    let soon = coach.start(&Scope::Daily, NOW + DAY, &mut rng()).unwrap();
    assert!(soon.iter().all(|q| q.last.is_none()));
}

#[test]
fn weak_topic_is_found_prioritised_and_listed_first() {
    let mut coach = coach();
    for id in ids_of(&coach, "kubernetes") {
        give(&mut coach, &id, false, true, NOW);
    }
    let overview = coach.overview(NOW).unwrap();
    assert_eq!(overview.topics[0].id, "kubernetes");
    // Açık uçlu soruda "eminim" denmez; o yüzden tuzak listesine girmez.
    let recalls = coach.bank().askable().filter(|q| q.topic == "kubernetes");
    let recalls = recalls.filter(|q| matches!(q.body, Body::Recall { .. })).count();
    assert_eq!(overview.traps.len(), overview.topics[0].seen - recalls);

    // Altısı da bugün çözüldü; zamanları yarın gelir.
    assert!(coach.start(&Scope::Weak, NOW, &mut rng()).unwrap().is_empty());
    let round = coach.start(&Scope::Weak, NOW + 2 * DAY, &mut rng()).unwrap();
    assert!(!round.is_empty() && round.iter().all(|q| ids_of(&coach, "kubernetes").contains(&q.id)));
}

/// "Bu soru geri geldi, çünkü üç gün önce emin olup yanılmıştın" cümlesinin kaynağı.
#[test]
fn a_repeated_question_carries_its_last_answer() {
    let mut coach = coach();
    let id = ids_of(&coach, "sql").remove(0);
    give(&mut coach, &id, true, true, NOW - 4 * DAY);
    give(&mut coach, &id, false, true, NOW - 3 * DAY);
    let round = coach.start(&Scope::Daily, NOW, &mut rng()).unwrap();
    let again = round.iter().find(|question| question.id == id).unwrap();
    assert_eq!(again.last, Some(LastAnswer { at: NOW - 3 * DAY, outcome: Outcome::Overconfident }));
    // Hiç yanıtlanmamış soruda uydurma bir neden olmaz.
    assert!(round.iter().filter(|question| question.id != id).all(|question| question.last.is_none()));
}

#[test]
fn a_corrected_trap_leaves_the_list() {
    let mut coach = coach();
    let id = ids_of(&coach, "sql").remove(0);
    give(&mut coach, &id, false, true, NOW);
    assert_eq!(coach.overview(NOW).unwrap().traps.len(), 1);
    give(&mut coach, &id, true, true, NOW + DAY);
    assert!(coach.overview(NOW + DAY).unwrap().traps.is_empty());
}

#[test]
fn topics_wanted_by_jobs_come_first() {
    let bank = Bank::embedded(Lang::Tr).unwrap();
    let (cards, mastery) = (HashMap::new(), HashMap::new());
    let demand = HashMap::from([("rust".to_string(), 9)]);
    let input = session::Input {
        questions: &bank.questions,
        cards: &cards,
        last: &HashMap::new(),
        shown: &HashSet::new(),
        mastery: &mastery,
        demand: &demand,
        levels: &HashMap::new(),
        now: NOW,
        today: NOW,
    };
    let planned = session::plan(&input, &Scope::Daily, &mut rng());
    assert!(planned.iter().any(|item| bank.question(&item.question_id).unwrap().topic == "rust"));
}

#[test]
fn jobs_are_imported_all_or_nothing() {
    let mut coach = coach();
    let good = r#"[{"company":"A","role":"Dev","from_posting":true,"topics":["csharp","sql"]}]"#;
    for job in coach.parse_jobs(good).unwrap() {
        coach.add_job(&job).unwrap();
    }
    assert!(coach.parse_jobs(r#"[{"company":"B","role":"Dev","topics":["cobol"]}]"#).is_err());
    let jobs = coach.overview(NOW).unwrap().jobs;
    assert_eq!((jobs.len(), jobs[0].job.company.as_str()), (1, "A"));

    let job = Job {
        company: "C".into(),
        role: "Lead".into(),
        from_posting: false,
        topics: vec!["agents".into()],
        status: None,
    };
    coach.add_job(&job).unwrap();
    assert_eq!(coach.overview(NOW).unwrap().jobs.len(), 2);

    let first = coach.overview(NOW).unwrap().jobs[0].id;
    coach.remove_job(first).unwrap();
    let left = coach.overview(NOW).unwrap().jobs;
    assert_eq!((left.len(), left[0].job.company.as_str()), (1, "C"));
}

#[test]
fn brief_never_contains_company_names() {
    let mut coach = coach();
    let jobs = coach.parse_jobs(r#"[{"company":"Gizli Şirket","role":"Dev","topics":["sql"]}]"#).unwrap();
    coach.add_job(&jobs[0]).unwrap();
    let brief = coach.brief(3, NOW).unwrap();
    assert_eq!((brief.topics.len(), brief.roles.as_slice()), (3, ["Dev".to_string()].as_slice()));
    assert!(!serde_json::to_string(&brief).unwrap().contains("Gizli Şirket"));
}

#[test]
fn mentor_questions_follow_the_language_and_can_be_removed() {
    let mut coach = coach();
    coach.add_question(mentor_question("gen-1", Lang::Tr)).unwrap();
    assert!(coach.add_question(mentor_question("gen-1", Lang::Tr)).is_err(), "aynı kimlik iki kez eklenemez");
    give(&mut coach, "gen-1", false, false, NOW);

    let mut settings = coach.settings().unwrap();
    settings.lang = Lang::En;
    coach.save_settings(&settings).unwrap();
    assert!(coach.bank().question("gen-1").is_none());
    settings.lang = Lang::Tr;
    coach.save_settings(&settings).unwrap();
    assert!(coach.bank().question("gen-1").is_some());

    assert!(coach.remove_question("gen-1").unwrap());
    assert!(coach.bank().question("gen-1").is_none());
    assert_eq!(coach.overview(NOW).unwrap().answered, 0);
    let embedded = ids_of(&coach, "sql").remove(0);
    assert!(!coach.remove_question(&embedded).unwrap(), "gömülü soru silinemez");
}

#[test]
fn everything_survives_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("coach.db");
    let mut coach = Coach::open(&path).unwrap();
    let id = ids_of(&coach, "rust").remove(0);
    give(&mut coach, &id, true, true, NOW);
    let mut settings = coach.settings().unwrap();
    settings.lang = Lang::En;
    settings.theme = "dark".into();
    coach.save_settings(&settings).unwrap();
    drop(coach);

    let mut reopened = Coach::open(&path).unwrap();
    assert_eq!(reopened.settings().unwrap(), settings);
    let overview = reopened.overview(NOW).unwrap();
    assert_eq!(overview.answered, 1);
}

#[test]
fn system_language_is_used_only_until_the_user_chooses() {
    let mut coach = coach();
    coach.use_system_lang(Lang::En).unwrap();
    assert_eq!(coach.settings().unwrap().lang, Lang::En);
    coach.use_system_lang(Lang::Tr).unwrap();
    assert_eq!(coach.settings().unwrap().lang, Lang::En);
}

#[test]
fn requirements_and_case_results_reach_the_readiness_of_the_job() {
    use coach_core::model::{Need, Requirement};
    let mut coach = coach();
    let jobs = coach.parse_jobs(r#"[{"company":"A","role":"Dev","topics":["csharp"]}]"#).unwrap();
    let job = coach.add_job(&jobs[0]).unwrap();
    let requirement = |text: &str, topic: Option<&str>| Requirement {
        id: 0,
        text: text.into(),
        need: Need::Must,
        years: None,
        quote: text.into(),
        topic: topic.map(String::from),
        met: None,
    };
    coach
        .save_requirements(
            job,
            &[requirement("Ödeme sistemleri", Some("payments")), requirement("İngilizce", None)],
        )
        .unwrap();
    assert_eq!(coach.overview(NOW).unwrap().jobs[0].job.topics, ["csharp", "payments"]);

    let case = coach.case("case-double-charge", Some(job)).unwrap();
    let result = coach_core::cases::self_graded(&case, Some(job), &vec![4; case.rubric.len()], NOW).unwrap();
    coach.add_case_result(&result).unwrap();
    let ready = coach.readiness().unwrap();
    assert_eq!((ready[0].rows.len(), ready[0].others.len()), (1, 1));
    assert_eq!(ready[0].rows[0].answered, 0);

    // Şart bilinmeyen bir konuya bağlanamaz.
    let mut saved = ready[0].others[0].clone();
    saved.topic = Some("cobol".into());
    assert!(coach.update_requirement(&saved).is_err());
    saved.topic = None;
    saved.met = Some(true);
    coach.update_requirement(&saved).unwrap();
    assert_eq!(coach.readiness().unwrap()[0].others[0].met, Some(true));

    // İş silinince vaka sonucu kalır ama hiçbir işe ait görünmez.
    coach.remove_job(job).unwrap();
    assert_eq!(coach.case_results().unwrap()[0].job, None);
    assert!(coach.readiness().unwrap().is_empty());
}

#[test]
fn an_edit_keeps_the_application_status_and_a_newer_one_replaces_it() {
    let mut coach = coach();
    let job = |status: Option<&str>| Job {
        company: "Örnek".into(),
        role: "Dev".into(),
        from_posting: true,
        topics: vec![],
        status: status.map(String::from),
    };
    let id = coach.add_job(&job(Some("Test bekleniyor"))).unwrap();
    // Düzenleme formu durumu bilmez; boş gelen, kayıtlıyı silmemeli.
    coach.update_job(id, &Job { role: "Lead".into(), ..job(None) }).unwrap();
    let status = |coach: &mut Coach| coach.overview(NOW).unwrap().jobs[0].job.status.clone();
    assert_eq!(status(&mut coach).as_deref(), Some("Test bekleniyor"));
    assert_eq!(coach.add_job(&Job { role: "Lead".into(), ..job(Some("Görüşme")) }).unwrap(), id);
    assert_eq!(status(&mut coach).as_deref(), Some("Görüşme"));
}
