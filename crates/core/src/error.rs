//! Hata tipleri.
//!
//! Rust'ta exception yoktur. Hata verebilen her fonksiyon `Result<T, E>` döndürür
//! ve çağıran taraf bunu görmezden gelemez. `?` işareti "hata varsa hemen yukarı ilet" demektir.

use crate::documents::Problem;

/// `thiserror`, C#'ta elle yazacağın `class XException : Exception` kodunu üretir.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Veritabanı hatası: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("JSON okunamadı: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Soru bulunamadı: {0}")]
    UnknownQuestion(String),
    #[error("Yanıt türü soru türüyle uyuşmuyor")]
    AnswerMismatch,
    #[error("İçerik hatalı ({id}): {reason}")]
    InvalidContent { id: String, reason: String },
    #[error("Belge okunamadı: {0}")]
    Document(#[from] Problem),
}

impl Error {
    /// Arayüzün çevirisini seçtiği kısa kod. Her veritabanı sorununda yapılacak şey farklıdır.
    pub fn code(&self) -> &'static str {
        use rusqlite::ErrorCode::*;
        match self {
            Error::Document(problem) => problem.code(),
            Error::Database(error) => match error.sqlite_error_code() {
                Some(DatabaseBusy | DatabaseLocked) => "db_locked",
                Some(DiskFull) => "db_full",
                Some(DatabaseCorrupt | NotADatabase) => "db_broken",
                Some(CannotOpen | ReadOnly | PermissionDenied | SystemIoFailure) => "db_closed",
                _ => "core",
            },
            _ => "core",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::{Connection, ffi};

    #[test]
    fn each_database_trouble_has_its_own_code() {
        for (raw, code) in [
            (ffi::SQLITE_BUSY, "db_locked"),
            (ffi::SQLITE_FULL, "db_full"),
            (ffi::SQLITE_CORRUPT, "db_broken"),
            (ffi::SQLITE_CANTOPEN, "db_closed"),
            (ffi::SQLITE_CONSTRAINT, "core"),
        ] {
            let error = rusqlite::Error::SqliteFailure(ffi::Error::new(raw), None);
            assert_eq!(Error::from(error).code(), code);
        }
    }

    /// Gerçek SQLite'ın dolu diskte verdiği yanıt: sayfa sayısı sınırlanıp aşılır.
    #[test]
    fn a_full_disk_is_recognised() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE t (x); PRAGMA max_page_count = 3;").unwrap();
        let error = db.execute("INSERT INTO t VALUES (zeroblob(100000))", []).unwrap_err();
        assert_eq!(Error::from(error).code(), "db_full");
    }
}
