//! İşlere hazırlık kuralları. Beklenen sayılar elle hesaplanmıştır.

use coach_core::mastery::State;
use coach_core::model::{CaseResult, Job, Mark, Need, Outcome, Requirement};
use coach_core::readiness::{Gap, JobReadiness, of_jobs};
use coach_core::store::{Attempt, SavedJob};

use Need::{Must, Nice};
use Outcome::{Lucky, Solid, Wrong};

fn job(id: i64, topics: &[&str], requirements: Vec<Requirement>) -> (SavedJob, Vec<Requirement>) {
    let topics = topics.iter().map(|topic| topic.to_string()).collect();
    let job = Job {
        company: format!("Şirket {id}"),
        role: "Geliştirici".into(),
        from_posting: true,
        topics,
        status: None,
    };
    (SavedJob { id, job }, requirements)
}

fn wants(text: &str, need: Need, topic: Option<&str>) -> Requirement {
    Requirement {
        id: 0,
        text: text.into(),
        need,
        years: None,
        quote: text.into(),
        topic: topic.map(String::from),
        met: None,
    }
}

/// Yanıtlar en yeniden en eskiye yazılır.
fn quiz(topic: &str, outcomes: &[Outcome]) -> Vec<Attempt> {
    let attempt = |outcome: &Outcome| Attempt {
        question_id: "q".into(),
        topic: topic.into(),
        outcome: *outcome,
        at: 0,
    };
    outcomes.iter().map(attempt).collect()
}

fn case(marks: &[(Option<&str>, u8)]) -> CaseResult {
    let mark = |(topic, points): &(Option<&str>, u8)| Mark {
        name: "Ölçüt".into(),
        topic: topic.map(String::from),
        points: *points,
        quote: String::new(),
        missing: String::new(),
    };
    CaseResult {
        case: "c".into(),
        title: "Vaka".into(),
        job: None,
        at: 0,
        graded_by: None,
        marks: marks.iter().map(mark).collect(),
    }
}

fn run(
    jobs: &[(SavedJob, Vec<Requirement>)],
    attempts: &[Attempt],
    cases: &[CaseResult],
) -> Vec<JobReadiness> {
    of_jobs(jobs, attempts, cases, &|id| format!("Ad: {id}"))
}

/// Tek konulu tek işin satır skoru.
fn row_score(attempts: &[Attempt], cases: &[CaseResult]) -> Option<f64> {
    run(&[job(1, &["sql"], vec![])], attempts, cases)[0].rows[0].score
}

#[track_caller]
fn close(actual: Option<f64>, expected: f64) {
    let actual = actual.expect("skor ölçülmüş olmalı");
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

#[test]
fn without_requirements_rows_come_from_the_topics() {
    let result = run(&[job(7, &["sql", "rust"], vec![])], &[], &[]).remove(0);
    assert_eq!((result.job, result.company.as_str(), result.role.as_str()), (7, "Şirket 7", "Geliştirici"));
    let rows: Vec<_> = result
        .rows
        .iter()
        .map(|r| (r.requirement.is_none(), r.topic.as_str(), r.text.as_str(), r.need))
        .collect();
    assert_eq!(rows, [(true, "sql", "Ad: sql", Must), (true, "rust", "Ad: rust", Must)]);
    assert!(result.others.is_empty());
}

#[test]
fn requirements_replace_topics_and_unmeasurable_ones_stay_out_of_the_score() {
    let sql = wants("SQL Server", Nice, Some("sql"));
    let english = wants("İyi İngilizce", Must, None);
    let result =
        run(&[job(1, &["rust"], vec![english.clone(), sql.clone()])], &quiz("sql", &[Solid; 4]), &[])
            .remove(0);
    assert_eq!(result.rows.len(), 1);
    let row = &result.rows[0];
    assert_eq!((row.requirement.as_ref(), row.text.as_str(), row.need), (Some(&sql), "SQL Server", Nice));
    assert_eq!(result.others, [english]);
    // Karşılanmamış İngilizce şartı ne skoru düşürür ne de ölçülmemiş payı artırır.
    close(result.score, 1.0);
    assert_eq!(result.unmeasured, 0.0);
}

#[test]
fn only_unmeasurable_requirements_mean_no_score() {
    let result = run(&[job(1, &["sql"], vec![wants("Lisans", Must, None)])], &quiz("sql", &[Solid; 4]), &[]);
    assert!(result[0].rows.is_empty());
    assert_eq!((result[0].score, result[0].unmeasured, &result[0].gap), (None, 1.0, &None));
}

#[test]
fn job_without_any_row_has_no_score() {
    let result = run(&[job(1, &[], vec![])], &[], &[]);
    assert_eq!((result[0].score, result[0].unmeasured, &result[0].gap), (None, 1.0, &None));
}

#[test]
fn quiz_alone_is_the_mastery_score() {
    assert_eq!(row_score(&quiz("sql", &[Solid; 3]), &[]), None);
    // Ağırlıklar 1 + 0,85 + 0,7225 + 0,614125 = 3,186625; yalnızca en yeni yanıt doğru.
    close(row_score(&quiz("sql", &[Solid, Wrong, Wrong, Wrong]), &[]), 1.0 / 3.186_625);
}

#[test]
fn case_alone_needs_two_marks() {
    assert_eq!(row_score(&[], &[case(&[(Some("sql"), 4)])]), None);
    // (3/4 + 2/4) / 2 = 0,625. Başka konunun ve konusuz ölçütün etkisi yoktur.
    let marks = [(Some("sql"), 3), (Some("sql"), 2), (Some("rust"), 0), (None, 0)];
    close(row_score(&[], &[case(&marks)]), 0.625);
    // Ölçütler ayrı vakalardan da gelebilir.
    close(row_score(&[], &[case(&marks[..1]), case(&marks[1..2])]), 0.625);
}

#[test]
fn quiz_and_case_are_mixed_seventy_to_thirty() {
    // 0,7 × 0,5 + 0,3 × 1 = 0,65. Quiz ölçüldüyse tek ölçüt de katkı verir.
    close(row_score(&quiz("sql", &[Lucky; 4]), &[case(&[(Some("sql"), 4)])]), 0.65);
    // Üç yanıt quiz ölçümü sayılmaz: yalnızca vaka kalır, 0,7 ile çarpılmaz.
    close(row_score(&quiz("sql", &[Solid; 3]), &[case(&[(Some("sql"), 2), (Some("sql"), 2)])]), 0.5);
}

#[test]
fn row_reports_its_evidence_even_when_it_is_not_enough() {
    let result =
        run(&[job(1, &["sql"], vec![])], &quiz("sql", &[Solid; 3]), &[case(&[(Some("sql"), 4)])]).remove(0);
    let row = &result.rows[0];
    assert_eq!((row.answered, row.case_marks, row.state), (3, 1, State::Unmeasured));
}

#[test]
fn state_follows_the_shared_limits() {
    let state = |points: &[u8]| {
        let marks: Vec<_> = points.iter().map(|points| (Some("sql"), *points)).collect();
        run(&[job(1, &["sql"], vec![])], &[], &[case(&marks)])[0].rows[0].state
    };
    assert_eq!(state(&[]), State::Unmeasured);
    // 7/16 = %44; 8/16 = %50; 11/16 = %69; 14/20 = %70.
    assert_eq!(state(&[2, 2, 2, 1]), State::Weak);
    assert_eq!(state(&[2, 2, 2, 2]), State::Growing);
    assert_eq!(state(&[3, 3, 3, 2]), State::Growing);
    assert_eq!(state(&[3, 3, 3, 3, 2]), State::Ready);
}

#[test]
fn job_score_weighs_must_three_times_and_skips_the_unmeasured() {
    let requirements = vec![
        wants("SQL", Must, Some("sql")),
        wants("Rust", Nice, Some("rust")),
        wants("Kubernetes", Must, Some("kubernetes")),
        wants("Python", Nice, Some("python")),
    ];
    let attempts = [quiz("sql", &[Lucky; 4]), quiz("rust", &[Solid; 4])].concat();
    let result = run(&[job(1, &[], requirements)], &attempts, &[]).remove(0);
    // Ölçülen: (3 × 0,5 + 1 × 1) / 4 = 0,625. Ölçülmeyen: (3 + 1) / 8 = 0,5.
    close(result.score, 0.625);
    close(Some(result.unmeasured), 0.5);
}

#[test]
fn a_topic_counts_once_with_its_highest_weight() {
    let requirements = vec![
        wants("SQL bilgisi", Nice, Some("sql")),
        wants("SQL Server", Must, Some("sql")),
        wants("Sorgu iyileştirme", Must, Some("sql")),
        wants("Rust", Must, Some("rust")),
        wants("Python", Must, Some("python")),
    ];
    let attempts = [quiz("sql", &[Wrong; 4]), quiz("rust", &[Solid; 4])].concat();
    let result = run(&[job(1, &[], requirements)], &attempts, &[]).remove(0);
    // Satırların hepsi görünür ve aynı skoru taşır.
    assert_eq!(result.rows.iter().filter(|row| row.score == Some(0.0)).count(), 3);
    // (3 × 0 + 3 × 1) / 6 = 0,5. Her satır sayılsaydı 3 / 10 = 0,3 çıkardı.
    close(result.score, 0.5);
    // Python: 3 / 9.
    close(Some(result.unmeasured), 1.0 / 3.0);
}

#[test]
fn gap_is_the_weakest_must_then_the_weakest_nice() {
    let requirements = |rust| {
        vec![
            wants("Kubernetes", Must, Some("kubernetes")),
            wants("Python", Nice, Some("python")),
            wants("SQL", Must, Some("sql")),
            wants("Rust", Must, Some(rust)),
        ]
    };
    let attempts = [
        quiz("python", &[Wrong; 4]),
        quiz("sql", &[Lucky; 4]),
        quiz("rust", &[Solid, Wrong, Wrong, Wrong]),
        quiz("agents", &[Solid; 4]),
    ]
    .concat();
    let gap = |requirements, attempts: &[Attempt]| {
        run(&[job(1, &[], requirements)], attempts, &[]).remove(0).gap.unwrap().topic
    };
    // Python 0 ile daha düşük ama tercih; zorunluların en zayıfı Rust (0,31), SQL 0,5.
    assert_eq!(gap(requirements("rust"), &attempts), "rust");
    assert_eq!(gap(requirements("agents"), &attempts), "sql");
    // Zayıf zorunlu kalmayınca zayıf tercih, ölçülmemiş zorunludan (Kubernetes) önce gelir.
    let attempts =
        [quiz("python", &[Wrong; 4]), quiz("sql", &[Solid; 4]), quiz("agents", &[Solid; 4])].concat();
    assert_eq!(gap(requirements("agents"), &attempts), "python");
}

#[test]
fn gap_falls_back_to_an_unmeasured_must_and_disappears_when_ready() {
    let requirements = vec![
        wants("Python", Nice, Some("python")),
        wants("SQL", Must, Some("sql")),
        wants("Rust dili", Must, Some("rust")),
    ];
    let jobs = [job(1, &[], requirements)];
    let gap = |attempts: &[Attempt]| run(&jobs, attempts, &[]).remove(0).gap;
    assert_eq!(
        gap(&quiz("sql", &[Solid; 4])),
        Some(Gap { text: "Rust dili".into(), topic: "rust".into(), jobs: 1 })
    );
    // Ölçülmemiş tercih açık sayılmaz.
    assert_eq!(gap(&[quiz("sql", &[Solid; 4]), quiz("rust", &[Solid; 4])].concat()), None);
}

#[test]
fn gap_counts_each_job_that_wants_the_topic_once() {
    let twice = vec![wants("SQL", Must, Some("sql")), wants("T-SQL", Nice, Some("sql"))];
    let jobs = [
        job(1, &[], twice),
        job(2, &["sql"], vec![]),
        // Konu listesinde SQL var ama okunan şartlarda yok: bu iş SQL istemiyor.
        job(3, &["sql"], vec![wants("Rust", Must, Some("rust"))]),
    ];
    let result = run(&jobs, &quiz("sql", &[Wrong; 4]), &[]);
    let gap = Some(Gap { text: "SQL".into(), topic: "sql".into(), jobs: 2 });
    assert_eq!(result[0].gap, gap);
    assert_eq!(result[1].gap.as_ref().unwrap().jobs, 2);
}

/// Alan adları `src/api.ts` içindeki `JobReadiness` ve `RequirementRow` ile aynı olmalı.
#[test]
fn json_has_the_shape_the_interface_expects() {
    let result = run(&[job(1, &["sql"], vec![])], &quiz("sql", &[Wrong; 4]), &[]);
    let expected = serde_json::json!([{
        "job": 1, "company": "Şirket 1", "role": "Geliştirici", "score": 0.0, "state": "weak",
        "unmeasured": 0.0,
        "rows": [{
            "requirement": null, "topic": "sql", "text": "Ad: sql", "need": "must",
            "score": 0.0, "answered": 4, "case_marks": 0, "state": "weak"
        }],
        "rehearsal": null, "others": [],
        "gap": { "text": "Ad: sql", "topic": "sql", "jobs": 1 }
    }]);
    assert_eq!(serde_json::to_value(result).unwrap(), expected);
}
