//! Kalıcı kayıt: SQLite.
//!
//! EF Core yerine düz SQL kullanıyoruz; tablolar az ve sorguları görmek öğretici.
//! `params!` parametreleri bağlar, yani SQL injection'a kapalıdır.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};

use crate::companies::Company;
use crate::courses::{ExamResult, Grade, Progress};
use crate::error::Result;
use crate::level::LevelChoice;
use crate::model::{Case, CaseResult, Document, Job, Outcome, Question, Requirement, Topic};
use crate::rehearsal::Rehearsal;
use crate::schedule::Card;
use crate::score::PastExercise;
use crate::usage::{MentorRequest, UsageRow};

pub struct Store {
    db: Connection,
}

/// Geçmişteki tek bir yanıt.
#[derive(Debug, Clone, PartialEq)]
pub struct Attempt {
    pub question_id: String,
    pub topic: String,
    pub outcome: Outcome,
    /// Yanıt zamanı (Unix saniyesi).
    pub at: i64,
}

/// Kayıtlı iş ve veritabanı kimliği. Aynı şirket ve rol iki kez yazılabildiği için kimlik gerekir.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedJob {
    pub id: i64,
    pub job: Job,
}

/// Mentora yazdırılmış bir parti soru.
#[derive(Debug, Clone, PartialEq)]
pub struct Writing {
    pub at: i64,
    /// Uygulama mı başlattı, kullanıcı mı?
    pub auto: bool,
    pub added: u32,
    /// Hata olduysa kodu.
    pub error: Option<String>,
}

/// Bir belgenin özgün hâli.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredFile {
    pub name: String,
    pub content: Vec<u8>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    /// Testler için: diske yazmayan geçici veritabanı.
    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(db: Connection) -> Result<Self> {
        // WAL: masaüstü uygulaması ile MCP sunucusu aynı dosyayı aynı anda kullanabilsin.
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.busy_timeout(Duration::from_secs(3))?;
        // `IF NOT EXISTS`: eski veritabanı açılınca yalnızca eksik tablolar eklenir, veriye dokunulmaz.
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS attempts (
                 id          INTEGER PRIMARY KEY,
                 question_id TEXT    NOT NULL,
                 topic       TEXT    NOT NULL,
                 outcome     TEXT    NOT NULL,
                 at          INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS ix_attempts_at ON attempts (at);
             CREATE TABLE IF NOT EXISTS cards (
                 question_id TEXT PRIMARY KEY,
                 interval    REAL    NOT NULL,
                 ease        REAL    NOT NULL,
                 due         INTEGER NOT NULL,
                 streak      INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS custom_questions (
                 id   TEXT PRIMARY KEY,
                 json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS jobs (
                 position INTEGER PRIMARY KEY,
                 json     TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS settings (
                 key   TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS documents (
                 id      INTEGER PRIMARY KEY,
                 job     INTEGER NOT NULL,
                 name    TEXT    NOT NULL,
                 text    TEXT    NOT NULL,
                 content BLOB    NOT NULL
             );
             CREATE INDEX IF NOT EXISTS ix_documents_job ON documents (job);
             CREATE TABLE IF NOT EXISTS topics (
                 id   TEXT PRIMARY KEY,
                 name TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS exercises (
                 id        INTEGER PRIMARY KEY,
                 title     TEXT    NOT NULL,
                 at        INTEGER NOT NULL,
                 questions TEXT    NOT NULL
             );
             CREATE TABLE IF NOT EXISTS exercise_answers (
                 exercise    INTEGER NOT NULL,
                 question_id TEXT    NOT NULL,
                 correct     INTEGER NOT NULL,
                 PRIMARY KEY (exercise, question_id)
             );
             CREATE TABLE IF NOT EXISTS requirements (
                 id   INTEGER PRIMARY KEY,
                 job  INTEGER NOT NULL,
                 json TEXT    NOT NULL
             );
             CREATE INDEX IF NOT EXISTS ix_requirements_job ON requirements (job);
             CREATE TABLE IF NOT EXISTS cases (
                 id   TEXT PRIMARY KEY,
                 job  INTEGER,
                 json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS case_results (
                 id   INTEGER PRIMARY KEY,
                 at   INTEGER NOT NULL,
                 json TEXT    NOT NULL
             );
             CREATE TABLE IF NOT EXISTS mentor_requests (
                 id       INTEGER PRIMARY KEY,
                 at       INTEGER NOT NULL,
                 provider TEXT    NOT NULL,
                 work     TEXT    NOT NULL,
                 input    INTEGER,
                 cached   INTEGER,
                 output   INTEGER,
                 failed   INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS ix_mentor_requests_at ON mentor_requests (at);
             CREATE TABLE IF NOT EXISTS writings (
                 id    INTEGER PRIMARY KEY,
                 at    INTEGER NOT NULL,
                 auto  INTEGER NOT NULL,
                 added INTEGER NOT NULL DEFAULT 0,
                 error TEXT
             );
             CREATE TABLE IF NOT EXISTS companies (
                 key  TEXT PRIMARY KEY,
                 json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS rehearsals (
                 id   INTEGER PRIMARY KEY AUTOINCREMENT,
                 at   INTEGER NOT NULL,
                 json TEXT    NOT NULL
             );
             CREATE TABLE IF NOT EXISTS course_marks (
                 id TEXT PRIMARY KEY,
                 at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS course_places (
                 id   TEXT PRIMARY KEY,
                 json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS course_grades (
                 exam    TEXT PRIMARY KEY,
                 at      INTEGER NOT NULL,
                 correct INTEGER NOT NULL,
                 total   INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS course_answers (
                 question TEXT PRIMARY KEY,
                 at       INTEGER NOT NULL,
                 correct  INTEGER NOT NULL
             );",
        )?;
        Ok(Self { db })
    }

    /// Yanıtı ve yeni tekrar tarihini birlikte yazar. Transaction sayesinde ya ikisi de
    /// kaydolur ya hiçbiri.
    /// `exercise` doluysa yanıt o egzersizin sonucuna da yazılır.
    /// `exercise`: egzersiz ve yanıtın onun listesinde doldurduğu yer.
    pub fn record(&mut self, attempt: &Attempt, card: Card, exercise: Option<(i64, &str)>) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO attempts (question_id, topic, outcome, at) VALUES (?1, ?2, ?3, ?4)",
            params![attempt.question_id, attempt.topic, attempt.outcome.as_str(), attempt.at],
        )?;
        tx.execute(
            "INSERT INTO cards (question_id, interval, ease, due, streak) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (question_id) DO UPDATE SET
                 interval = excluded.interval, ease = excluded.ease,
                 due = excluded.due, streak = excluded.streak",
            params![attempt.question_id, card.interval, card.ease, card.due, card.streak],
        )?;
        if let Some((exercise, place)) = exercise {
            // Aynı egzersiz yeniden çözülürse son sonuç geçerlidir.
            tx.execute(
                "INSERT INTO exercise_answers (exercise, question_id, correct) VALUES (?1, ?2, ?3)
                 ON CONFLICT (exercise, question_id) DO UPDATE SET correct = excluded.correct",
                params![exercise, place, attempt.outcome.is_correct()],
            )?;
        }
        // commit çağrılmazsa transaction kendiliğinden geri alınır (C#'taki `using` + Rollback).
        tx.commit()?;
        Ok(())
    }

    /// Eğitimlerdeki bütün ilerleme.
    pub fn course_progress(&self) -> Result<Progress> {
        let count = |saved: i64| usize::try_from(saved).unwrap_or(0);
        let marks = self
            .db
            .prepare("SELECT id, at FROM course_marks")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let grades = self
            .db
            .prepare("SELECT exam, at, correct, total FROM course_grades")?
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    Grade { at: row.get(1)?, correct: count(row.get(2)?), total: count(row.get(3)?) },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let answers = self
            .db
            .prepare("SELECT question, at, correct FROM course_answers")?
            .query_map([], |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))))?
            .collect::<rusqlite::Result<_>>()?;
        let places = self
            .db
            .prepare("SELECT id FROM course_places")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Progress { marks, grades, answers, places })
    }

    /// Biten ders, yapılan görev ya da geçilen sınav. `done: false` işareti kaldırır.
    pub fn mark_course(&self, id: &str, done: bool, now: i64) -> Result<()> {
        if done {
            self.db
                .execute("INSERT OR IGNORE INTO course_marks (id, at) VALUES (?1, ?2)", params![id, now])?;
        } else {
            self.db.execute("DELETE FROM course_marks WHERE id = ?1", [id])?;
        }
        Ok(())
    }

    /// Yarıda bırakılan ders ya da sınavın yeri. Biçimini arayüz belirler.
    pub fn course_place(&self, id: &str) -> Result<Option<String>> {
        Ok(self
            .db
            .query_row("SELECT json FROM course_places WHERE id = ?1", [id], |row| row.get(0))
            .optional()?)
    }

    /// `None`: iş bitti, yer silinir.
    pub fn save_course_place(&self, id: &str, json: Option<&str>) -> Result<()> {
        match json {
            Some(json) => self.db.execute(
                "INSERT OR REPLACE INTO course_places (id, json) VALUES (?1, ?2)",
                params![id, json],
            )?,
            None => self.db.execute("DELETE FROM course_places WHERE id = ?1", [id])?,
        };
        Ok(())
    }

    pub fn save_course_answer(&self, question: &str, correct: bool, now: i64) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO course_answers (question, at, correct) VALUES (?1, ?2, ?3)",
            params![question, now, correct],
        )?;
        Ok(())
    }

    /// Sınavın sonucu ve tek tek yanıtları birlikte yazılır.
    pub fn save_course_exam(&mut self, id: &str, result: &ExamResult, now: i64) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO course_grades (exam, at, correct, total) VALUES (?1, ?2, ?3, ?4)",
            params![id, now, result.correct as i64, result.total as i64],
        )?;
        for item in &result.items {
            tx.execute(
                "INSERT OR REPLACE INTO course_answers (question, at, correct) VALUES (?1, ?2, ?3)",
                params![item.id, now, item.correct],
            )?;
        }
        tx.execute("DELETE FROM course_places WHERE id = ?1", [id])?;
        if result.passed {
            tx.execute("INSERT OR IGNORE INTO course_marks (id, at) VALUES (?1, ?2)", params![id, now])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn cards(&self) -> Result<HashMap<String, Card>> {
        let mut statement = self.db.prepare("SELECT question_id, interval, ease, due, streak FROM cards")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get(0)?,
                Card { interval: row.get(1)?, ease: row.get(2)?, due: row.get(3)?, streak: row.get(4)? },
            ))
        })?;
        // `collect` hem HashMap'i kurar hem de ilk hatada durur.
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Bütün yanıtlar, en yeniden en eskiye.
    pub fn attempts(&self) -> Result<Vec<Attempt>> {
        let mut statement = self
            .db
            .prepare("SELECT question_id, topic, outcome, at FROM attempts ORDER BY at DESC, id DESC")?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, String>(2)?, row.get(3)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(question_id, topic, text, at)| {
                Outcome::parse(&text).map(|outcome| Attempt { question_id, topic, outcome, at })
            })
            .collect())
    }

    pub fn custom_questions(&self) -> Result<Vec<Question>> {
        self.read_json("SELECT json FROM custom_questions ORDER BY rowid")
    }

    pub fn add_custom_question(&self, question: &Question) -> Result<()> {
        self.db.execute(
            "INSERT INTO custom_questions (id, json) VALUES (?1, ?2)",
            params![question.id, serde_json::to_string(question)?],
        )?;
        Ok(())
    }

    /// Mentorun ürettiği bir soruyu ve tekrar kaydını siler. Gömülü sorulara dokunmaz.
    pub fn remove_custom_question(&mut self, id: &str) -> Result<bool> {
        let tx = self.db.transaction()?;
        let removed = tx.execute("DELETE FROM custom_questions WHERE id = ?1", [id])? > 0;
        if removed {
            tx.execute("DELETE FROM cards WHERE question_id = ?1", [id])?;
            tx.execute("DELETE FROM attempts WHERE question_id = ?1", [id])?;
            tx.execute("DELETE FROM exercise_answers WHERE question_id = ?1", [id])?;
        }
        tx.commit()?;
        Ok(removed)
    }

    /// Konuya özel seviye seçimi ayarların yanında durur; ayrı tablo gerekmez.
    pub fn topic_level(&self, topic: &str) -> Result<Option<LevelChoice>> {
        Ok(self.setting(&topic_level_key(topic))?.as_deref().and_then(LevelChoice::parse))
    }

    /// `None` seçimi siler, konu yeniden genel seviyeyi izler.
    pub fn set_topic_level(&self, topic: &str, level: Option<LevelChoice>) -> Result<()> {
        let key = topic_level_key(topic);
        match level {
            Some(level) => self.set_setting(&key, level.as_str()),
            None => {
                self.db.execute("DELETE FROM settings WHERE key = ?1", [key])?;
                Ok(())
            }
        }
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        // `optional()` "satır yok" hatasını None'a çevirir; diğer hatalar hata olarak kalır.
        Ok(self
            .db
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| row.get(0))
            .optional()?)
    }

    pub fn remove_setting(&self, key: &str) -> Result<()> {
        self.db.execute("DELETE FROM settings WHERE key = ?1", [key])?;
        Ok(())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    pub fn jobs(&self) -> Result<Vec<SavedJob>> {
        let mut statement = self.db.prepare("SELECT position, json FROM jobs ORDER BY position")?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(|(id, json)| Ok(SavedJob { id, job: serde_json::from_str(&json)? })).collect()
    }

    pub fn add_job(&self, job: &Job) -> Result<i64> {
        self.db.execute("INSERT INTO jobs (json) VALUES (?1)", [serde_json::to_string(job)?])?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn update_job(&self, id: i64, job: &Job) -> Result<()> {
        self.db.execute(
            "UPDATE jobs SET json = ?2 WHERE position = ?1",
            params![id, serde_json::to_string(job)?],
        )?;
        Ok(())
    }

    /// İşi belgeleriyle birlikte siler. Yanıt geçmişine dokunmaz.
    pub fn remove_job(&mut self, id: i64) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM documents WHERE job = ?1", [id])?;
        tx.execute("DELETE FROM requirements WHERE job = ?1", [id])?;
        tx.execute("DELETE FROM cases WHERE job = ?1", [id])?;
        tx.execute("DELETE FROM settings WHERE key = ?1", [crate::read_key(id)])?;
        // SQLite silinen son satırın numarasını yeniden verebilir; eski sonuç yeni işe ait görünmesin.
        tx.execute(
            "UPDATE case_results SET json = json_set(json, '$.job', NULL)
             WHERE json_extract(json, '$.job') = ?1",
            [id],
        )?;
        tx.execute(
            "UPDATE rehearsals SET json = json_set(json, '$.setup.job', NULL)
             WHERE json_extract(json, '$.setup.job') = ?1",
            [id],
        )?;
        tx.execute("DELETE FROM jobs WHERE position = ?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn company(&self, key: &str) -> Result<Option<Company>> {
        let sql = "SELECT json FROM companies WHERE key = ?1";
        let json: Option<String> = self.db.query_row(sql, [key], |row| row.get(0)).optional()?;
        Ok(json.map(|json| serde_json::from_str(&json)).transpose()?)
    }

    /// Yeni araştırma eskisinin yerine geçer.
    pub fn save_company(&self, key: &str, company: &Company) -> Result<()> {
        self.db.execute(
            "INSERT INTO companies (key, json) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET json = excluded.json",
            params![key, serde_json::to_string(company)?],
        )?;
        Ok(())
    }

    /// Yeni provayı ekler ya da süreni günceller. Kimliği döndürür.
    pub fn save_rehearsal(&self, rehearsal: &Rehearsal) -> Result<i64> {
        let json = serde_json::to_string(rehearsal)?;
        if rehearsal.id == 0 {
            self.db
                .execute("INSERT INTO rehearsals (at, json) VALUES (?1, ?2)", params![rehearsal.at, json])?;
            return Ok(self.db.last_insert_rowid());
        }
        self.db.execute("UPDATE rehearsals SET json = ?2 WHERE id = ?1", params![rehearsal.id, json])?;
        Ok(rehearsal.id)
    }

    /// Bütün provalar, en yeni önce.
    pub fn rehearsals(&self) -> Result<Vec<Rehearsal>> {
        let mut statement = self.db.prepare("SELECT id, json FROM rehearsals ORDER BY at DESC, id DESC")?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, json)| {
                let mut rehearsal: Rehearsal = serde_json::from_str(&json)?;
                rehearsal.id = id;
                Ok(rehearsal)
            })
            .collect()
    }

    pub fn remove_rehearsal(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM rehearsals WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Yanıt yazmadan tekrar tarihi koyar; skor yalnızca gerçek yanıtlardan hesaplanır.
    pub fn set_card(&self, question: &str, card: Card) -> Result<()> {
        self.db.execute(
            "INSERT INTO cards (question_id, interval, ease, due, streak) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (question_id) DO UPDATE SET due = excluded.due",
            params![question, card.interval, card.ease, card.due, card.streak],
        )?;
        Ok(())
    }

    pub fn documents(&self, job: i64) -> Result<Vec<Document>> {
        let mut statement =
            self.db.prepare("SELECT id, name, length(content) FROM documents WHERE job = ?1 ORDER BY id")?;
        let rows = statement.query_map([job], |row| {
            Ok(Document { id: row.get(0)?, name: row.get(1)?, bytes: row.get(2)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn document_texts(&self, job: i64) -> Result<Vec<String>> {
        let mut statement = self.db.prepare("SELECT text FROM documents WHERE job = ?1 ORDER BY id")?;
        let rows = statement.query_map([job], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_document(&self, job: i64, name: &str, text: &str, content: &[u8]) -> Result<()> {
        self.db.execute(
            "INSERT INTO documents (job, name, text, content) VALUES (?1, ?2, ?3, ?4)",
            params![job, name, text, content],
        )?;
        Ok(())
    }

    pub fn file(&self, document: i64) -> Result<Option<StoredFile>> {
        Ok(self
            .db
            .query_row("SELECT name, content FROM documents WHERE id = ?1", [document], |row| {
                Ok(StoredFile { name: row.get(0)?, content: row.get(1)? })
            })
            .optional()?)
    }

    pub fn remove_document(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM documents WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn requirements(&self, job: i64) -> Result<Vec<Requirement>> {
        let mut statement =
            self.db.prepare("SELECT id, json FROM requirements WHERE job = ?1 ORDER BY id")?;
        let rows = statement
            .query_map([job], |row| Ok((row.get(0)?, row.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(|(id, json)| Ok(Requirement { id, ..serde_json::from_str(&json)? })).collect()
    }

    /// İşin şart listesini yenisiyle değiştirir.
    pub fn replace_requirements(&mut self, job: i64, requirements: &[Requirement]) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM requirements WHERE job = ?1", [job])?;
        for requirement in requirements {
            tx.execute(
                "INSERT INTO requirements (job, json) VALUES (?1, ?2)",
                params![job, serde_json::to_string(requirement)?],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_requirement(&self, requirement: &Requirement) -> Result<()> {
        self.db.execute(
            "UPDATE requirements SET json = ?2 WHERE id = ?1",
            params![requirement.id, serde_json::to_string(requirement)?],
        )?;
        Ok(())
    }

    pub fn remove_requirement(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM requirements WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn add_case(&self, job: Option<i64>, case: &Case) -> Result<()> {
        self.db.execute(
            "INSERT INTO cases (id, job, json) VALUES (?1, ?2, ?3)",
            params![case.id, job, serde_json::to_string(case)?],
        )?;
        Ok(())
    }

    /// Bir iş için yazdırılmış vakalar, en yeni önce.
    pub fn cases(&self, job: i64) -> Result<Vec<Case>> {
        let mut statement = self.db.prepare("SELECT json FROM cases WHERE job = ?1 ORDER BY rowid DESC")?;
        let texts = statement
            .query_map([job], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        texts.iter().map(|text| Ok(serde_json::from_str(text)?)).collect()
    }

    pub fn add_case_result(&self, result: &CaseResult) -> Result<()> {
        self.db.execute(
            "INSERT INTO case_results (at, json) VALUES (?1, ?2)",
            params![result.at, serde_json::to_string(result)?],
        )?;
        Ok(())
    }

    /// Bütün vaka sonuçları, en yeni önce.
    pub fn case_results(&self) -> Result<Vec<CaseResult>> {
        self.read_json("SELECT json FROM case_results ORDER BY at DESC, id DESC")
    }

    /// Kullanıcının egzersiz oluştururken açtığı konular.
    pub fn topics(&self) -> Result<Vec<Topic>> {
        let mut statement = self.db.prepare("SELECT id, name FROM topics ORDER BY rowid")?;
        let rows = statement.query_map([], |row| Ok(Topic { id: row.get(0)?, name: row.get(1)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_topic(&self, topic: &Topic) -> Result<()> {
        self.db.execute("INSERT INTO topics (id, name) VALUES (?1, ?2)", [&topic.id, &topic.name])?;
        Ok(())
    }

    /// Kullanıcının açtığı konuyu, sorularını ve yanıtlarını siler. Hazır konular tabloda olmadığı
    /// için silinemez; `false` döner.
    pub fn remove_topic(&mut self, id: &str) -> Result<bool> {
        let questions = self.custom_questions()?;
        let tx = self.db.transaction()?;
        let removed = tx.execute("DELETE FROM topics WHERE id = ?1", [id])? > 0;
        if removed {
            for question in questions.iter().filter(|question| question.topic == id) {
                tx.execute("DELETE FROM custom_questions WHERE id = ?1", [&question.id])?;
                tx.execute("DELETE FROM cards WHERE question_id = ?1", [&question.id])?;
                tx.execute("DELETE FROM exercise_answers WHERE question_id = ?1", [&question.id])?;
            }
            tx.execute("DELETE FROM attempts WHERE topic = ?1", [id])?;
            tx.execute("DELETE FROM settings WHERE key = ?1", [topic_level_key(id)])?;
            // Şart ilanda durur ama konusu kalmadı: ölçülemeyen şartlara geçer.
            tx.execute(
                "UPDATE requirements SET json = json_set(json, '$.topic', NULL)
             WHERE json_extract(json, '$.topic') = ?1",
                [id],
            )?;
        }
        tx.commit()?;
        Ok(removed)
    }

    pub fn add_exercise(&self, title: &str, questions: &[String], now: i64) -> Result<i64> {
        self.db.execute(
            "INSERT INTO exercises (title, at, questions) VALUES (?1, ?2, ?3)",
            params![title, now, serde_json::to_string(questions)?],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    /// Egzersizin soru kimlikleri, sırasıyla. Egzersiz yoksa boş.
    pub fn exercise_questions(&self, id: i64) -> Result<Vec<String>> {
        let json: Option<String> = self
            .db
            .query_row("SELECT questions FROM exercises WHERE id = ?1", [id], |row| row.get(0))
            .optional()?;
        Ok(json.map(|json| serde_json::from_str(&json)).transpose()?.unwrap_or_default())
    }

    /// Geçmiş egzersizler, en yeni önce.
    pub fn exercises(&self) -> Result<Vec<PastExercise>> {
        let mut statement = self.db.prepare(
            "SELECT e.id, e.title, e.at, json_array_length(e.questions),
                    COUNT(a.question_id), COALESCE(SUM(a.correct), 0)
             FROM exercises e LEFT JOIN exercise_answers a ON a.exercise = e.id
             GROUP BY e.id ORDER BY e.at DESC, e.id DESC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(PastExercise {
                id: row.get(0)?,
                title: row.get(1)?,
                at: row.get(2)?,
                total: row.get(3)?,
                answered: row.get(4)?,
                correct: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_mentor_request(&self, request: &MentorRequest) -> Result<()> {
        let tokens = request.tokens;
        self.db.execute(
            "INSERT INTO mentor_requests (at, provider, work, input, cached, output, failed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                request.at,
                request.provider,
                request.work,
                tokens.map(|t| t.input),
                tokens.map(|t| t.cached),
                tokens.map(|t| t.output),
                request.failed
            ],
        )?;
        Ok(())
    }

    /// `since` ve sonrasındaki istekler, mentora ve işe göre toplanmış.
    pub fn mentor_usage(&self, since: i64) -> Result<Vec<UsageRow>> {
        // SQL'de `SUM` boş değerleri atlar; hepsi boşsa boş döner, `COALESCE` onu sıfır yapar.
        let mut statement = self.db.prepare(
            "SELECT provider, work, COUNT(*), SUM(failed), SUM(input IS NULL),
                    COALESCE(SUM(input), 0), COALESCE(SUM(cached), 0), COALESCE(SUM(output), 0)
             FROM mentor_requests WHERE at >= ?1
             GROUP BY provider, work ORDER BY provider, work",
        )?;
        let rows = statement.query_map([since], |row| {
            Ok(UsageRow {
                provider: row.get(0)?,
                work: row.get(1)?,
                requests: row.get(2)?,
                failed: row.get(3)?,
                uncounted: row.get(4)?,
                input: row.get(5)?,
                cached: row.get(6)?,
                output: row.get(7)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Bilgisayarın saatine göre o günün başlangıcı. Yaz saatini SQLite hesaba katar.
    pub fn day_start(&self, now: i64) -> Result<i64> {
        Ok(self.db.query_row(
            "SELECT CAST(strftime('%s', ?1, 'unixepoch', 'localtime', 'start of day', 'utc') AS INTEGER)",
            [now],
            |row| row.get(0),
        )?)
    }

    /// Yazılmaya başlanan parti. Önce kaydedilir ki yarıda kapanan uygulama hakkı yeniden kullanmasın.
    pub fn add_writing(&self, auto: bool, now: i64) -> Result<i64> {
        self.db.execute("INSERT INTO writings (at, auto) VALUES (?1, ?2)", params![now, auto])?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn finish_writing(&self, id: i64, added: usize, error: Option<&str>) -> Result<()> {
        self.db.execute(
            "UPDATE writings SET added = ?2, error = ?3 WHERE id = ?1",
            params![id, added as i64, error],
        )?;
        Ok(())
    }

    /// `since` ve sonrasındaki partiler, en yeni önce.
    pub fn writings(&self, since: i64) -> Result<Vec<Writing>> {
        let mut statement =
            self.db.prepare("SELECT at, auto, added, error FROM writings WHERE at >= ?1 ORDER BY id DESC")?;
        let rows = statement.query_map([since], |row| {
            Ok(Writing { at: row.get(0)?, auto: row.get(1)?, added: row.get(2)?, error: row.get(3)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn first_mentor_request(&self) -> Result<Option<i64>> {
        Ok(self.db.query_row("SELECT MIN(at) FROM mentor_requests", [], |row| row.get(0))?)
    }

    /// Generic yardımcı: `T`, JSON'dan okunabilen herhangi bir tip olabilir.
    /// C#'taki `where T : ...` kısıtının Rust'taki hâli `T: DeserializeOwned`.
    fn read_json<T: serde::de::DeserializeOwned>(&self, sql: &str) -> Result<Vec<T>> {
        let mut statement = self.db.prepare(sql)?;
        let texts =
            statement.query_map([], |row| row.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        texts.iter().map(|text| Ok(serde_json::from_str(text)?)).collect()
    }
}

fn topic_level_key(topic: &str) -> String {
    format!("level:{topic}")
}
