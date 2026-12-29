//! Eski sürümün veritabanı yeni sürümle açılınca hiçbir kayıt kaybolmamalı.
//!
//! EF Core'daki migration dosyalarının işini burada `CREATE TABLE IF NOT EXISTS` görür. Bu test,
//! eski tabloları elle kurar ki şemadaki bir değişiklik kullanıcının geçmişini sessizce bozmasın.

use std::path::Path;

use coach_core::Coach;
use coach_core::model::{Answer, Body, CaseResult, Job, Lang, Mark, Need, Origin, Question, Requirement};
use coach_core::readiness::{self, JobReadiness};
use coach_core::schedule::DAY;
use coach_core::session::Scope;
use coach_core::store::Store;
use coach_core::usage::{MentorRequest, Tokens};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rusqlite::Connection;
use rusqlite::types::Value;

const NOW: i64 = 1_800_000_000;
const OLD_TABLES: [&str; 5] = ["attempts", "cards", "custom_questions", "jobs", "settings"];

/// Belge, konu, egzersiz, şart ve vaka tabloları eklenmeden önceki şema, birebir. Değiştirme:
/// kullanıcıların diskindeki dosya budur.
const OLD_SCHEMA: &str = "
    CREATE TABLE attempts (
        id          INTEGER PRIMARY KEY,
        question_id TEXT    NOT NULL,
        topic       TEXT    NOT NULL,
        outcome     TEXT    NOT NULL,
        at          INTEGER NOT NULL
    );
    CREATE INDEX ix_attempts_at ON attempts (at);
    CREATE TABLE cards (
        question_id TEXT PRIMARY KEY,
        interval    REAL    NOT NULL,
        ease        REAL    NOT NULL,
        due         INTEGER NOT NULL,
        streak      INTEGER NOT NULL
    );
    CREATE TABLE custom_questions (
        id   TEXT PRIMARY KEY,
        json TEXT NOT NULL
    );
    CREATE TABLE jobs (
        position INTEGER PRIMARY KEY,
        json     TEXT NOT NULL
    );
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );";

/// Eski sürümün yazdığı biçimde satırlar. İş numaraları bilerek ardışık değil.
fn create_old(path: &Path) {
    let db = Connection::open(path).unwrap();
    db.pragma_update(None, "journal_mode", "WAL").unwrap();
    db.execute_batch(OLD_SCHEMA).unwrap();
    let day = |days: i64| NOW - days * DAY;
    db.execute_batch(&format!(
        r#"
        INSERT INTO attempts (question_id, topic, outcome, at) VALUES
            ('old-1', 'sql', 'overconfident', {}), ('old-1', 'sql', 'wrong', {}),
            ('old-1', 'sql', 'lucky', {}), ('old-1', 'sql', 'solid', {});
        INSERT INTO cards VALUES ('old-1', 3.0, 2.5, {}, 1);
        INSERT INTO custom_questions VALUES ('old-1', '{{"id":"old-1","topic":"sql","q":"Eski soru?",
            "kind":"choice","answer":"Evet","wrong":[{{"t":"Hayır","why":"Yanlış"}}],
            "explain":"Neden","mentor":"Not","origin":{{"author":"Claude","lang":"tr"}}}}');
        INSERT INTO jobs VALUES
            (2, '{{"company":"Eski A","role":"Backend","from_posting":true,"topics":["sql","csharp"]}}'),
            (5, '{{"company":"Eski B","role":"Lead","topics":["leadership"]}}');
        INSERT INTO settings VALUES ('lang', 'tr'), ('theme', 'dark'), ('mentor', 'claude'),
            ('profile', '.NET geliştiricisi'), ('last_batch', '{}');
        "#,
        day(4),
        day(3),
        day(2),
        day(1),
        day(-2),
        day(1),
    ))
    .unwrap();
}

/// Eski tabloların bütün satırları, olduğu gibi.
fn dump(path: &Path) -> Vec<Vec<Value>> {
    let db = Connection::open(path).unwrap();
    let mut all = Vec::new();
    for table in OLD_TABLES {
        let mut statement = db.prepare(&format!("SELECT * FROM {table} ORDER BY 1")).unwrap();
        let columns = statement.column_count();
        let rows = statement.query_map([], |row| (0..columns).map(|i| row.get(i)).collect()).unwrap();
        all.extend(rows.map(Result::unwrap));
    }
    all
}

/// Eski kayıtların uygulamadan göründüğü hâli.
fn check_old_data(coach: &mut Coach) {
    let settings = coach.settings().unwrap();
    assert_eq!((settings.lang, settings.theme.as_str()), (Lang::Tr, "dark"));
    assert_eq!((settings.mentor.as_str(), settings.profile.as_str()), ("claude", ".NET geliştiricisi"));
    assert_eq!(coach.bank().question("old-1").unwrap().q, "Eski soru?");

    let jobs = coach.overview(NOW).unwrap().jobs;
    let jobs: Vec<_> =
        jobs.iter().map(|job| (job.id, job.job.company.as_str(), job.job.from_posting)).collect();
    assert_eq!(jobs, [(2, "Eski A", true), (5, "Eski B", false)]);
}

fn readiness_of(path: &Path) -> Vec<JobReadiness> {
    let store = Store::open(path).unwrap();
    let with_requirements = |job: coach_core::store::SavedJob| {
        let requirements = store.requirements(job.id).unwrap();
        (job, requirements)
    };
    let jobs: Vec<_> = store.jobs().unwrap().into_iter().map(with_requirements).collect();
    readiness::of_jobs(&jobs, &store.attempts().unwrap(), &store.case_results().unwrap(), &str::to_string)
}

#[test]
fn old_records_survive_the_upgrade_untouched() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("coach.db");
    create_old(&path);
    let before = dump(&path);
    assert_eq!(before.len(), 4 + 1 + 1 + 2 + 5);

    // İki açılış: ilki eksik tabloları ekler, ikincisi hepsini hazır bulur.
    for _ in 0..2 {
        let mut coach = Coach::open(&path).unwrap();
        check_old_data(&mut coach);
        let overview = coach.overview(NOW).unwrap();
        assert_eq!((overview.answered, overview.due), (4, 0));
        assert_eq!(coach.overview(NOW + 2 * DAY).unwrap().due, 1, "tekrar tarihi korunmuş olmalı");
        // Eskiden okunmayan yanıt zamanı artık skor tablosunda kullanılıyor.
        let board = coach.score_board(NOW).unwrap();
        let sql = board.topics.iter().find(|row| row.id == "sql").unwrap();
        assert_eq!((sql.answered, sql.accuracy, sql.last), (4, Some(0.5), Some(NOW - DAY)));
        assert!(board.exercises.is_empty());
        // Şart çıkarılmamış eski iş, konularıyla hazırlık ekranına gelir.
        let readiness = readiness_of(&path);
        assert_eq!((readiness[0].job, readiness[0].rows.len(), readiness[0].unmeasured), (2, 2, 0.5));
        drop(coach);
        assert_eq!(dump(&path), before);
    }
}

#[test]
fn new_features_work_on_an_old_database() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("coach.db");
    create_old(&path);

    let mut coach = Coach::open(&path).unwrap();
    let topic = coach.draft_topic("Kafka");
    coach.add_topic(&topic).unwrap();
    let origin = Origin { author: "Claude".into(), lang: Lang::Tr, source: None, video: None };
    let old = coach.bank().question("old-1").unwrap().clone();
    coach
        .add_question(Question { id: "new-1".into(), topic: topic.id.clone(), origin: Some(origin), ..old })
        .unwrap();
    let exercise = coach.add_exercise("Kafka", &["new-1".into(), "old-1".into()], NOW).unwrap();
    let Body::Choice { answer, .. } = coach.bank().question("new-1").unwrap().body.clone() else {
        panic!("şıklı soru olmalı");
    };
    coach.answer("new-1", &Answer::Choice { text: answer }, true, Some(exercise), NOW).unwrap();
    coach.attach(5, "ilan.txt", "Ekip yönetimi ve Kafka deneyimi arıyoruz.".as_bytes()).unwrap();
    let requirement = Requirement {
        id: 0,
        text: "Kafka deneyimi".into(),
        need: Need::Must,
        years: None,
        quote: "Kafka deneyimi".into(),
        topic: Some(topic.id.clone()),
        met: None,
    };
    coach.save_requirements(5, &[requirement]).unwrap();
    let mark = |points| Mark {
        name: "Sıralama".into(),
        topic: Some(topic.id.clone()),
        points,
        quote: String::new(),
        missing: String::new(),
    };
    let result = CaseResult {
        case: "case-1".into(),
        title: "Sipariş akışı".into(),
        job: Some(5),
        at: NOW,
        graded_by: None,
        marks: vec![mark(4), mark(3)],
    };
    // İkinci bağlantı: MCP sunucusu da aynı dosyayı uygulama açıkken kullanır.
    Store::open(&path).unwrap().add_case_result(&result).unwrap();
    let request = MentorRequest {
        at: NOW,
        provider: "claude".into(),
        work: "case".into(),
        tokens: Some(Tokens { input: 5, cached: 0, output: 2 }),
        failed: false,
    };
    coach.count_request(&request).unwrap();
    assert_eq!(coach.usage(NOW, NOW).unwrap().total[0].input, 5);
    // Yeni işin numarası eskilerle çakışmaz.
    let job =
        Job { company: "Yeni".into(), role: "Dev".into(), from_posting: false, topics: vec![], status: None };
    assert_eq!(coach.add_job(&job).unwrap(), 6);
    coach.remove_job(6).unwrap();
    drop(coach);

    let mut coach = Coach::open(&path).unwrap();
    check_old_data(&mut coach);
    let board = coach.score_board(NOW).unwrap();
    assert_eq!(board.answered, 5);
    let past = &board.exercises[0];
    assert_eq!((past.id, past.total, past.answered, past.correct), (exercise, 2, 1, 1));
    assert!(board.topics.iter().any(|row| row.id == topic.id && row.name == "Kafka"));
    let round =
        coach.start(&Scope::Exercise { id: exercise }, NOW + DAY, &mut StdRng::seed_from_u64(7)).unwrap();
    assert_eq!(round.len(), 2);
    let overview = coach.overview(NOW).unwrap();
    assert_eq!(overview.jobs[1].documents[0].name, "ilan.txt");
    assert!(overview.jobs[1].job.topics.contains(&topic.id));
    assert_eq!(Store::open(&path).unwrap().case_results().unwrap(), [result]);
    // (4/4 + 3/4) / 2 = 0,875; tek quiz yanıtı henüz ölçüm sayılmaz.
    let readiness = readiness_of(&path);
    assert_eq!((readiness[1].job, readiness[1].score, readiness[1].rows.len()), (5, Some(0.875), 1));
}

#[test]
fn company_facts_are_shared_by_its_jobs_and_age_visibly() {
    use coach_core::companies::{Company, Fact, Match, Skip};
    let mut coach = Coach::new(Store::in_memory().unwrap()).unwrap();
    let job = |company: &str, role: &str| Job {
        company: company.into(),
        role: role.into(),
        from_posting: true,
        topics: vec![],
        status: None,
    };
    let first = coach.add_job(&job("Örnek Yazılım", "Dev")).unwrap();
    let second = coach.add_job(&job("ÖRNEK YAZILIM", "Lead")).unwrap();
    let hidden = coach.add_job(&job("Gizli firma", "Dev")).unwrap();
    assert_eq!(coach.company(first, 0).unwrap().company, None);
    let found = Company {
        name: "Örnek Yazılım".into(),
        at: 1_000,
        author: "Claude".into(),
        lang: Lang::Tr,
        found: Match::Employer,
        about: vec![Fact {
            text: "Yazılım üretir.".into(),
            url: "https://ornek.example/".into(),
            date: None,
        }],
        products: vec![],
        technologies: vec![],
        news: vec![],
        reasons: vec![],
    };
    coach.save_company(&found).unwrap();
    let view = coach.company(second, 1_000 + 30 * 86_400).unwrap();
    assert_eq!((view.company.as_ref(), view.stale), (Some(&found), false));
    assert!(coach.company(second, 1_001 + 30 * 86_400).unwrap().stale);
    assert_eq!(coach.company(hidden, 0).unwrap().skip, Some(Skip::Hidden));
    assert!(coach.company_to_find(hidden).is_err(), "adı gizli işveren aramaya çıkmamalı");
    assert_eq!(coach.company_to_find(second).unwrap(), ("ÖRNEK YAZILIM".into(), "Lead".into()));
}
