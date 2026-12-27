//! Yapay zekâ mentor.
//!
//! Üç iş yapar: yeni soru yazar, takıldığın yeri açıklar, iş ilanından beceri çıkarır.
//! Hangi yapay zekânın çalıştığını bilmesi gerekmez; [`Model`] arayüzüyle konuşur.
//!
//! Okuma sırası: bu dosya → `cli` (programı bulup çalıştırma) → `questions` → `talk` → `links`.

pub mod cli;
pub mod links;
pub mod questions;
pub mod talk;

use serde_json::Value;

/// Mentorun arkasındaki yapay zekâ. `trait`, C#'taki `interface`'tir.
///
/// Bugün iki uygulaması var: Claude Code ve Codex. Yarın "kullanıcının kendi API anahtarı"
/// eklenirse bu paketin geri kalanı değişmez. Testler de buraya sahte bir model takar.
pub trait Model {
    /// Kullanıcıya gösterilecek ad.
    fn name(&self) -> &'static str;

    /// İstemi gönderir, yanıtı verilen JSON şemasına uygun olarak döndürür.
    fn complete(&self, prompt: &str, schema: &Value, web: Web) -> Result<Value>;
}

/// Modelin internette arama yapıp yapamayacağı.
///
/// `bool` yerine enum: çağrı yerinde `true` yazınca neyin doğru olduğu okunmuyor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Web {
    Search,
    Off,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Claude Code ya da Codex bulunamadı veya oturum açık değil")]
    NoMentor,
    #[error("Mentor {0} saniyede yanıt vermedi")]
    Timeout(u64),
    #[error("Mentor çalışırken hata verdi: {0}")]
    Failed(String),
    #[error("Mentorun yanıtı beklenen biçimde değil: {0}")]
    BadOutput(String),
    #[error("Dosya ya da süreç hatası: {0}")]
    Io(#[from] std::io::Error),
}

impl Error {
    /// Arayüzün çevirisini seçtiği kısa kod.
    pub fn code(&self) -> &'static str {
        match self {
            Error::NoMentor => "no_mentor",
            Error::Timeout(_) => "timeout",
            Error::Failed(_) => "failed",
            Error::BadOutput(_) => "bad_output",
            Error::Io(_) => "io",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Şemaya uyan JSON'u Rust tipine çevirir.
fn parse<T: serde::de::DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|error| Error::BadOutput(error.to_string()))
}
