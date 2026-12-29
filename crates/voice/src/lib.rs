//! Konuşma tanıma ve okuma: model dosyalarının indirilmesi, sesin yazıya, yazının sese çevrilmesi.
//!
//! İnternete yalnızca model dosyasını indirmek için çıkılır, o da kullanıcı düğmeye basınca.
//! Ses bellekte gelir, yazıya çevrilir ve bırakılır; diske yazılmaz, gönderilmez.

pub mod hear;
pub mod model;
pub mod natural;
pub mod script;
pub mod speak;

use std::io::ErrorKind;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Konuşma tanıma dosyası yok")]
    Missing,
    #[error("Konuşma tanıma dosyası bozuk")]
    Broken,
    #[error("İndirme yarım kaldı: {0}")]
    Download(String),
    #[error("Dosya hatası: {0}")]
    Io(#[from] std::io::Error),
    #[error("Seste konuşma yok")]
    Silent,
    #[error("Konuşma yazıya çevrilemedi: {0}")]
    Engine(String),
    #[error("İptal edildi")]
    Cancelled,
}

impl Error {
    /// Arayüzün metnini seçtiği kod.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Missing => "voice_missing",
            Error::Broken => "voice_broken",
            Error::Download(_) => "voice_download",
            Error::Io(error) if error.kind() == ErrorKind::StorageFull => "db_full",
            Error::Io(_) => "io",
            Error::Silent => "voice_silent",
            Error::Engine(_) => "voice_failed",
            Error::Cancelled => "cancelled",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
