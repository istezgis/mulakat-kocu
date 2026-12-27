//! Kalıcı kayıt: SQLite.
//!
//! EF Core yerine düz SQL kullanıyoruz; tablolar az ve sorguları görmek öğretici.
//! `params!` parametreleri bağlar, yani SQL injection'a kapalıdır.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::Result;
use crate::model::{Job, Outcome, Question};
use crate::schedule::Card;

pub struct Store {
    db: Connection,
}

/// Geçmişteki tek bir yanıt.
#[derive(Debug, Clone, PartialEq)]
pub struct Attempt {
    pub question_id: String,
    pub topic: String,
    pub outcome: Outcome,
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
             );",
        )?;
        Ok(Self { db })
    }

    /// Yanıtı ve yeni tekrar tarihini birlikte yazar. Transaction sayesinde ya ikisi de
    /// kaydolur ya hiçbiri.
    pub fn record(&mut self, attempt: &Attempt, card: Card, now: i64) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO attempts (question_id, topic, outcome, at) VALUES (?1, ?2, ?3, ?4)",
            params![attempt.question_id, attempt.topic, attempt.outcome.as_str(), now],
        )?;
        tx.execute(
            "INSERT INTO cards (question_id, interval, ease, due, streak) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (question_id) DO UPDATE SET
                 interval = excluded.interval, ease = excluded.ease,
                 due = excluded.due, streak = excluded.streak",
            params![attempt.question_id, card.interval, card.ease, card.due, card.streak],
        )?;
        // commit çağrılmazsa transaction kendiliğinden geri alınır (C#'taki `using` + Rollback).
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
        let mut statement =
            self.db.prepare("SELECT question_id, topic, outcome FROM attempts ORDER BY at DESC, id DESC")?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, String>(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(question_id, topic, text)| {
                Outcome::parse(&text).map(|outcome| Attempt { question_id, topic, outcome })
            })
            .collect())
    }

    /// Çalışılan günler: bugünden kaç gün önce (0 = bugün), yerel saate göre.
    pub fn active_days_ago(&self, now: i64) -> Result<Vec<i64>> {
        let mut statement = self.db.prepare(
            "SELECT DISTINCT CAST(julianday(date(?1, 'unixepoch', 'localtime'))
                                - julianday(date(at, 'unixepoch', 'localtime')) AS INTEGER) AS days_ago
             FROM attempts ORDER BY days_ago",
        )?;
        let rows = statement.query_map([now], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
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
        }
        tx.commit()?;
        Ok(removed)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        // `optional()` "satır yok" hatasını None'a çevirir; diğer hatalar hata olarak kalır.
        Ok(self
            .db
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| row.get(0))
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    pub fn jobs(&self) -> Result<Vec<Job>> {
        self.read_json("SELECT json FROM jobs ORDER BY position")
    }

    pub fn add_job(&self, job: &Job) -> Result<()> {
        self.db.execute("INSERT INTO jobs (json) VALUES (?1)", [serde_json::to_string(job)?])?;
        Ok(())
    }

    /// İş listesini yenisiyle değiştirir. Yanıt geçmişine dokunmaz.
    pub fn replace_jobs(&mut self, jobs: &[Job]) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM jobs", [])?;
        for job in jobs {
            tx.execute("INSERT INTO jobs (json) VALUES (?1)", [serde_json::to_string(job)?])?;
        }
        tx.commit()?;
        Ok(())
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
