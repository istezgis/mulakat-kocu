//! Eğitimler: içeriğin bütünlüğü, ders ilerlemesi, hatırlama sorusu ve sınav.

use std::collections::HashSet;

use coach_core::Coach;
use coach_core::career::{ALL, CareerView, NeedKind, Share};
use coach_core::courses::{AskView, ExamView, ModuleView, PASS, catalog};
use coach_core::mastery::State;
use coach_core::schedule::DAY;
use coach_core::store::Store;
use rand::SeedableRng;
use rand::rngs::StdRng;

const NOW: i64 = 1_800_000_000;

fn coach() -> Coach {
    Coach::new(Store::in_memory().unwrap()).unwrap()
}

fn rng() -> StdRng {
    StdRng::seed_from_u64(7)
}

fn module(coach: &Coach, id: &str) -> ModuleView {
    coach.courses().unwrap().into_iter().flat_map(|path| path.modules).find(|module| module.id == id).unwrap()
}

/// Sınavın bütün yanıtları; ilk `wrong` tanesi bilerek yanlış.
fn answers(exam: &[AskView], wrong: usize) -> Vec<(String, String)> {
    exam.iter()
        .enumerate()
        .map(|(place, ask)| {
            let right = catalog().unwrap().grade(&ask.id, &ask.options[0]).unwrap().answer;
            let picked = if place < wrong {
                ask.options.iter().find(|o| **o != right).unwrap().clone()
            } else {
                right
            };
            (ask.id.clone(), picked)
        })
        .collect()
}

#[test]
fn four_paths_load_and_every_exam_can_be_opened() {
    let coach = coach();
    let paths = coach.courses().unwrap();
    let names: Vec<_> = paths.iter().map(|path| path.id.as_str()).collect();
    assert_eq!(names, ["ai-engineer", "ds-ml", "fde", "ai-arch"]);

    let exams: HashSet<String> = paths
        .iter()
        .flat_map(|path| path.modules.iter().map(|m| &m.exam).chain([&path.exam]))
        .map(|e| e.id.clone())
        .collect();
    for id in &exams {
        let questions = coach.course_exam(id, &mut rng()).unwrap();
        assert!(questions.len() >= 5, "{id}");
    }
    for lesson in paths.iter().flat_map(|path| &path.modules).flat_map(|module| &module.lessons) {
        let view = coach.lesson(&lesson.id, NOW, &mut rng()).unwrap();
        assert!(view.slides.len() >= 2, "{}", lesson.id);
    }
}

/// Doğru şık hep en uzunu ya da en kısası olursa soru okunmadan bilinir.
#[test]
fn option_length_does_not_give_the_answer_away() {
    let coach = coach();
    let paths = coach.courses().unwrap();
    let exams: HashSet<String> = paths
        .iter()
        .flat_map(|path| path.modules.iter().map(|m| &m.exam).chain([&path.exam]))
        .map(|e| e.id.clone())
        .collect();
    let (mut total, mut longest, mut shortest) = (0, 0, 0);
    for ask in exams.iter().flat_map(|id| coach.course_exam(id, &mut rng()).unwrap()) {
        let right = catalog().unwrap().grade(&ask.id, &ask.options[0]).unwrap().answer.chars().count();
        let others = || ask.options.iter().map(|o| o.chars().count()).filter(|length| *length != right);
        total += 1;
        longest += usize::from(others().all(|length| length < right));
        shortest += usize::from(others().all(|length| length > right));
    }
    assert!(
        longest * 100 < total * 35 && shortest * 100 < total * 35,
        "{longest} en uzun, {shortest} en kısa / {total}"
    );
}

#[test]
fn a_finished_lesson_moves_the_module_and_is_shared_between_paths() {
    let coach = coach();
    assert_eq!(module(&coach, "rag").state, State::Unmeasured);
    coach.finish_lesson("rag-pipeline", NOW).unwrap();

    let same: Vec<_> = coach
        .courses()
        .unwrap()
        .into_iter()
        .flat_map(|path| path.modules)
        .filter(|module| module.id == "rag")
        .collect();
    assert!(same.len() > 1);
    for module in same {
        assert_eq!(module.state, State::Growing);
        assert!(module.lessons[0].done && !module.lessons[1].done);
    }
    assert!(coach.finish_lesson("olmayan", NOW).is_err());
}

#[test]
fn recall_brings_back_an_old_question_mistakes_first_and_never_the_same_day() {
    let coach = coach();
    let view = |now| coach.lesson("rag-pipeline", now, &mut rng()).unwrap();
    assert!(view(NOW).recall.is_none());

    for (id, correct) in [("check:se-embed", true), ("check:se-hybrid", false)] {
        let ask = coach.lesson(id.trim_start_matches("check:"), NOW, &mut rng()).unwrap().check;
        let right = catalog().unwrap().grade(id, &ask.options[0]).unwrap().answer;
        let picked = ask.options.iter().find(|option| (**option == right) == correct).unwrap();
        assert_eq!(coach.answer_course(id, picked, NOW).unwrap().correct, correct);
    }
    assert!(view(NOW + 60).recall.is_none());
    assert_eq!(view(NOW + 2 * DAY).recall.unwrap().id, "check:se-hybrid");
}

#[test]
fn the_exam_needs_eighty_percent_and_a_pass_is_kept() {
    let mut coach = coach();
    let state = |coach: &Coach| -> (State, ExamView) {
        let module = module(coach, "rag");
        (module.state, module.exam)
    };
    let exam = coach.course_exam("exam:rag", &mut rng()).unwrap();
    assert_eq!(PASS, 80);

    let result = coach.grade_course_exam("exam:rag", &answers(&exam, 2), NOW).unwrap();
    assert!(!result.passed && result.correct == 3);
    assert!(result.items.iter().filter(|item| !item.correct).all(|item| item.why.is_some()));
    assert_eq!(state(&coach).0, State::Weak);

    assert!(coach.grade_course_exam("exam:rag", &answers(&exam, 1), NOW).unwrap().passed);
    coach.grade_course_exam("exam:rag", &answers(&exam, 5), NOW + DAY).unwrap();
    let (now, view) = state(&coach);
    assert!(view.passed);
    assert_eq!((now, view.last.unwrap().correct), (State::Ready, 0));
}

#[test]
fn an_incomplete_or_repeated_answer_sheet_is_refused() {
    let mut coach = coach();
    let exam = coach.course_exam("final:fde", &mut rng()).unwrap();
    let mut sheet = answers(&exam, 0);
    let last = sheet.pop().unwrap();
    assert!(coach.grade_course_exam("final:fde", &sheet, NOW).is_err());
    sheet.push(sheet[0].clone());
    assert!(coach.grade_course_exam("final:fde", &sheet, NOW).is_err());
    *sheet.last_mut().unwrap() = last;
    assert!(coach.grade_course_exam("final:fde", &sheet, NOW).unwrap().passed);
}

#[test]
fn a_lab_can_be_marked_and_unmarked() {
    let coach = coach();
    coach.mark_lab("rag", true, NOW).unwrap();
    assert!(module(&coach, "rag").lab_done);
    coach.mark_lab("rag", false, NOW).unwrap();
    assert!(!module(&coach, "rag").lab_done);
}

#[test]
fn an_unfinished_lesson_or_exam_keeps_its_place_until_it_ends() {
    let mut coach = coach();
    coach.save_course_place("lesson:rag-pipeline", r#"{"slide":1}"#).unwrap();
    coach.save_course_place("exam:rag", "{}").unwrap();
    assert!(coach.save_course_place("lesson:olmayan", "{}").is_err());
    assert_eq!(coach.course_place("lesson:rag-pipeline").unwrap().unwrap(), r#"{"slide":1}"#);
    let rag = module(&coach, "rag");
    assert!(rag.lessons[0].started && !rag.lessons[1].started && rag.exam.started);

    coach.finish_lesson("rag-pipeline", NOW).unwrap();
    let exam = coach.course_exam("exam:rag", &mut rng()).unwrap();
    coach.grade_course_exam("exam:rag", &answers(&exam, 0), NOW).unwrap();
    let rag = module(&coach, "rag");
    assert!(!rag.lessons[0].started && !rag.exam.started);
}

fn certificate<'a>(view: &'a CareerView, id: &str) -> &'a coach_core::career::Certificate {
    view.certificates.iter().find(|one| one.id == id).unwrap()
}

#[test]
fn a_certificate_needs_every_module_exam_the_final_and_the_project() {
    let mut coach = coach();
    let path = coach.courses().unwrap().into_iter().find(|path| path.id == "ai-arch").unwrap();
    let exams: Vec<_> =
        path.modules.iter().map(|m| &m.exam).chain([&path.exam]).map(|e| e.id.clone()).collect();
    for (place, id) in exams.iter().enumerate() {
        assert_eq!(certificate(&coach.career().unwrap(), "ai-arch").earned, None, "{id}");
        let all = answers(&coach.course_exam(id, &mut rng()).unwrap(), 0);
        coach.grade_course_exam(id, &all, NOW + place as i64).unwrap();
    }
    let view = coach.career().unwrap();
    let waiting: Vec<_> = certificate(&view, "ai-arch").needs.iter().filter(|need| !need.done).collect();
    assert!(
        matches!(waiting[..], [need] if need.kind == NeedKind::Project && need.id == "platform-tasarimi")
    );

    coach.mark_project("platform-tasarimi", true, NOW + DAY).unwrap();
    let view = coach.career().unwrap();
    assert_eq!(certificate(&view, "ai-arch").earned, Some(NOW + DAY));
    // Dördü birden istenen sertifika tek eğitimle alınmaz.
    assert_eq!(certificate(&view, ALL).earned, None);
    assert_eq!(certificate(&view, ALL).needs.iter().filter(|need| need.done).count(), 1);

    coach.mark_project("platform-tasarimi", false, NOW + DAY).unwrap();
    assert_eq!(certificate(&coach.career().unwrap(), "ai-arch").earned, None);
    assert!(coach.mark_project("olmayan", true, NOW).is_err());
}

/// Haritada hiçbir meslek boş kalmaz, hiçbir iş sahipsiz değildir.
#[test]
fn the_role_map_gives_every_role_work_to_lead() {
    let view = coach().career().unwrap();
    for (place, role) in view.career.roles.iter().enumerate() {
        let leads = view
            .career
            .phases
            .iter()
            .flat_map(|phase| &phase.work)
            .filter(|w| w.parts[place] == Share::Leads);
        assert!(leads.count() >= 4, "{}", role.path);
    }
}
