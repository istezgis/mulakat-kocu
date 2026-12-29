//! Uygulamanın temel veri tipleri.
//!
//! C# karşılığı: `struct` ≈ `record`, `enum` ise C#'takinden güçlüdür.
//! Rust'ta her enum seçeneği kendi verisini taşıyabilir (aşağıdaki [`Body`] gibi).

use serde::{Deserialize, Serialize};

use crate::level::Level;

/// Bir quiz konusu, örneğin "Kubernetes ve CI/CD".
///
/// `#[derive(...)]` derleyiciye "bu yetenekleri benim için yaz" der.
/// `Serialize`/`Deserialize`, System.Text.Json'ın yaptığı işi derleme anında üretir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Topic {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub topic: String,
    /// Soru metni.
    pub q: String,
    /// `Option<T>`, C#'taki `T?` gibidir; ama derleyici boş ihtimalini ele almanı zorunlu tutar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(flatten)]
    pub body: Body,
    /// Doğru cevabın nedeni.
    pub explain: String,
    /// Mentor notu: bir adım ötesi, akılda tutma yolu ya da mülakatta nasıl söyleneceği.
    pub mentor: String,
    /// `None`: seviyesi bilinmiyor. Seviye seçimi eklenmeden önce yazılmış mentor sorularında böyledir.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Level>,
    /// Sorunun ölçtüğü tek fikir, örneğin "cache-stampede". Tekrar zamanı soruya değil kavrama bakar.
    /// `None`: kavram etiketi eklenmeden önce yazılmış mentor sorusu; tek başına bir kavram sayılır.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concept: Option<String>,
    /// Emekliye ayrılmış hazır soruda, yerine geçen sorunun kimliği (`content/retired.json`).
    /// Emekli soru yeni turlarda sorulmaz; geçmiş yanıtlar okunabilsin diye bankada kalır.
    #[serde(skip)]
    pub successor: Option<String>,
    /// Yalnızca yapay zekâ mentorun ürettiği sorularda doludur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
}

impl Question {
    /// Aynı fikri ölçen sorular aynı adı döndürür.
    pub fn concept(&self) -> &str {
        self.concept.as_deref().unwrap_or(&self.id)
    }
}

/// Mentorun ürettiği bir sorunun künyesi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Origin {
    /// "Claude" ya da "ChatGPT".
    pub author: String,
    pub lang: Lang,
    /// Sorunun dayandığı sayfa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<Video>,
}

/// Var olduğu YouTube'dan doğrulanmış bir video.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Video {
    pub url: String,
    pub title: String,
    pub channel: String,
}

/// Arayüz ve içerik dili.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Tr,
    En,
}

/// Soru türleri. JSON'daki `"kind"` alanı hangisi olduğunu belirler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Body {
    /// Tek doğru cevaplı soru.
    Choice { answer: String, wrong: Vec<WrongOption> },
    /// Adımları doğru sıraya dizme. `steps` dosyada doğru sırasıyla durur.
    Order { steps: Vec<String> },
    /// Açık uçlu mülakat sorusu. Kullanıcı yanıtını `points` listesiyle karşılaştırır.
    Recall { points: Vec<String> },
}

/// Yanlış şık ve neden yanlış olduğu. Öğretmenin yarısı bu gerekçede.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WrongOption {
    pub t: String,
    pub why: String,
}

/// Kullanıcının verdiği yanıt.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Answer {
    Choice { text: String },
    Order { steps: Vec<String> },
    Recall { covered: usize },
}

/// Yanıtın öğrenme açısından anlamı.
///
/// Yalnızca doğru/yanlış tutmak yetmez: tahminle bulunan doğru henüz öğrenilmemiştir,
/// emin olunan yanlış ise mülakatta en pahalıya patlayan hatadır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// Emindi ve doğru.
    Solid,
    /// Doğru ama tahmin (ya da açık uçluda kısmen).
    Lucky,
    /// Yanlış, zaten emin değildi.
    Wrong,
    /// Emindi ama yanlış.
    Overconfident,
}

impl Outcome {
    pub fn is_correct(self) -> bool {
        matches!(self, Outcome::Solid | Outcome::Lucky)
    }

    /// Veritabanında saklanan metin karşılığı.
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Solid => "solid",
            Outcome::Lucky => "lucky",
            Outcome::Wrong => "wrong",
            Outcome::Overconfident => "overconfident",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Solid, Self::Lucky, Self::Wrong, Self::Overconfident]
            .into_iter()
            .find(|outcome| outcome.as_str() == text)
    }
}

/// Başvurulan bir iş ve istediği konular. Kullanıcının kendi dosyasından içe aktarılır.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub company: String,
    pub role: String,
    /// Konular ilan metninden mi alındı (`true`), yoksa rol adından mı çıkarıldı (`false`)?
    #[serde(default)]
    pub from_posting: bool,
    pub topics: Vec<String>,
    /// Başvurunun son durumu, kullanıcının listesindeki sözlerle: "CV görüntülendi (27.12)".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

/// İlandaki şart zorunlu mu, tercih mi?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Need {
    Must,
    Nice,
}

/// İlandan çıkarılmış tek bir şart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Requirement {
    /// Veritabanı kimliği; henüz kaydedilmemişse 0.
    #[serde(default)]
    pub id: i64,
    pub text: String,
    pub need: Need,
    /// İstenen deneyim süresi (yıl).
    #[serde(default)]
    pub years: Option<u32>,
    /// İlandaki dayanak cümle. Belgede gerçekten geçtiği denetlenmiştir.
    pub quote: String,
    /// Quizle ölçülebilen şartın konusu. `None`: dil, diploma, deneyim yılı gibi ölçülemeyen şart.
    #[serde(default)]
    pub topic: Option<String>,
    /// Ölçülemeyen şartı karşılayıp karşılamadığını kullanıcı kendisi işaretler.
    #[serde(default)]
    pub met: Option<bool>,
}

/// Vaka çalışması: kurgu bir iş senaryosu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Case {
    pub id: String,
    pub title: String,
    pub situation: String,
    pub constraints: Vec<String>,
    pub question: String,
    pub hint: String,
    /// Puanlama ölçütleri. Cevaptan önce yazılır ki cevaba göre uydurulmasın.
    pub rubric: Vec<Criterion>,
    pub strong_answer: String,
    /// Hazır vakalarda ve eski mentor vakalarında `None`.
    #[serde(default)]
    pub level: Option<Level>,
    /// Yazan mentor; hazır vakada `None`.
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Criterion {
    pub name: String,
    /// Tam puan için cevapta ne olmalı.
    pub expect: String,
    #[serde(default)]
    pub topic: Option<String>,
}

/// Bir vakanın puanlanmış cevabı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseResult {
    pub case: String,
    pub title: String,
    /// Vaka bir iş için çözüldüyse o iş.
    #[serde(default)]
    pub job: Option<i64>,
    pub at: i64,
    /// Puanlayan mentor. `None`: kullanıcı kendini puanladı.
    #[serde(default)]
    pub graded_by: Option<String>,
    pub marks: Vec<Mark>,
}

/// Tek bir ölçütün puanı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub name: String,
    #[serde(default)]
    pub topic: Option<String>,
    /// 0 (yok) ile 4 (tam) arası.
    pub points: u8,
    /// Cevaptan birebir alıntı; yoksa boş.
    #[serde(default)]
    pub quote: String,
    #[serde(default)]
    pub missing: String,
}

/// Bir işe bağlanmış belgenin künyesi. İçeriği ayrı okunur; listelemek için megabaytlar taşınmaz.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Document {
    pub id: i64,
    pub name: String,
    pub bytes: u32,
}
