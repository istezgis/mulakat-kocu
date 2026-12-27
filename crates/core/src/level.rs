//! Soruların zorluğu ve kullanıcının seviye seçimi.
//!
//! - Kolay: tek ve açık bir fikir; konuya yeni başlayan için.
//! - Orta: çalışan bir geliştiricinin karşılaştığı gerçek bir tercih.
//! - Zor: birbirini etkileyen birkaç kısıt ya da fark edilmesi güç bir hata; kıdemli mülakatı gibi.
//!
//! Hazır soruların seviyesi `content/levels.json` içindedir. İki dilin dosyasına ayrı ayrı yazılmaz,
//! böylece Türkçe ve İngilizce soru farklı seviyede olamaz.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::mastery::State;

const BUILT_IN: &str = include_str!("../content/levels.json");

/// Sıra önemlidir: `Ord` ve [`Level::distance`] bu sıraya dayanır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

impl Level {
    /// İki seviye arasındaki adım: kolay ile zor arası 2.
    pub fn distance(self, other: Self) -> u8 {
        (self as u8).abs_diff(other as u8)
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_lowercase().as_str() {
            "easy" => Some(Self::Easy),
            "medium" => Some(Self::Medium),
            "hard" => Some(Self::Hard),
            _ => None,
        }
    }
}

/// Kullanıcının seçimi. `Auto` seviyeyi konunun durumuna bırakır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LevelChoice {
    #[default]
    Auto,
    Easy,
    Medium,
    Hard,
}

impl LevelChoice {
    pub fn resolve(self, state: State) -> Level {
        match self {
            Self::Easy => Level::Easy,
            Self::Medium => Level::Medium,
            Self::Hard => Level::Hard,
            Self::Auto => match state {
                State::Weak => Level::Easy,
                State::Growing | State::Unmeasured => Level::Medium,
                State::Ready => Level::Hard,
            },
        }
    }

    /// Veritabanında saklanan metin karşılığı.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Easy => "easy",
            Self::Medium => "medium",
            Self::Hard => "hard",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Auto, Self::Easy, Self::Medium, Self::Hard].into_iter().find(|choice| choice.as_str() == text)
    }
}

/// Hazır sorunun kimliği → seviyesi.
pub fn built_in() -> Result<HashMap<String, Level>> {
    let groups: HashMap<Level, Vec<String>> = serde_json::from_str(BUILT_IN)?;
    Ok(groups.into_iter().flat_map(|(level, ids)| ids.into_iter().map(move |id| (id, level))).collect())
}
