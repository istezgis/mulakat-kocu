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

pub type Result<T> = std::result::Result<T, Error>;
