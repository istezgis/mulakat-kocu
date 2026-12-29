//! Şirket hakkında internetten toplanan, kaynaklı bilgi.
//!
//! Bilgiyi mentor bulur (`coach_mentor::companies`), kaynağını uygulama açıp denetler. Burada
//! yalnızca neyin saklandığı ve hangi şirketin hiç aranmayacağı durur.

use serde::{Deserialize, Serialize};

use crate::keywords::fold;
use crate::model::Lang;
use crate::schedule::DAY;

/// Bundan eski bilgi ekranda "eski olabilir" diye işaretlenir.
const STALE_AFTER: i64 = 30 * DAY;

/// Kaynaklı tek bir bilgi. Kaynağı olmayan bilgi hiç saklanmaz.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    pub text: String,
    /// Bilginin okunduğu sayfa; uygulama açıp denetlemiştir.
    pub url: String,
    /// Sayfanın kendi tarihi: "2026-11-03" ya da "2026-11". Sayfada yazmıyorsa `None`.
    pub date: Option<String>,
}

/// Aramanın sonucu ne çıktı?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Match {
    /// İlanı veren şirketin kendisi bulundu.
    Employer,
    /// İşe alım ya da danışmanlık firması; asıl işveren başkası.
    Agency,
    /// Aynı adda birden çok şirket var ya da hiçbiri bulunamadı. Yanlış bilgi vermektense boş kalır.
    Unclear,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Company {
    pub name: String,
    /// Bilginin çekildiği an (Unix saniyesi).
    pub at: i64,
    pub author: String,
    pub lang: Lang,
    pub found: Match,
    /// Ne iş yapıyor?
    pub about: Vec<Fact>,
    pub products: Vec<Fact>,
    pub technologies: Vec<Fact>,
    /// Son 12 aydan, en çok üç gelişme.
    pub news: Vec<Fact>,
    /// "Bize neden başvurdun?" sorusuna dayanak olabilecekler.
    pub reasons: Vec<Fact>,
}

impl Company {
    pub fn is_stale(&self, now: i64) -> bool {
        now - self.at > STALE_AFTER
    }

    /// Soru ve vaka yazarken verilecek kısa metin: ne yaptığı, ürünleri, teknolojileri.
    pub fn context(&self) -> Vec<String> {
        let parts = [&self.about, &self.products, &self.technologies];
        parts.into_iter().flatten().map(|fact| fact.text.clone()).collect()
    }
}

impl Company {
    /// Provada "neden biz?" sorusu da var; gelişmeler ve gerekçeler yalnızca orada verilir.
    pub fn interview_context(&self) -> Vec<String> {
        let extra = self.news.iter().chain(&self.reasons).map(|fact| fact.text.clone());
        self.context().into_iter().chain(extra).collect()
    }
}

/// Şirketin hiç aranmama nedeni.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Skip {
    /// İlan şirket adını gizlemiş ya da ad boş.
    Hidden,
    /// Ad bir aracının; asıl işveren "müşterisi" diye geçiyor.
    Client,
}

/// Bir işin sayfasında gösterilecek şirket bilgisi.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompanyView {
    pub skip: Option<Skip>,
    /// `None`: henüz araştırılmadı.
    pub company: Option<Company>,
    pub stale: bool,
}

/// Aynı şirkete yapılan iki başvuru tek kayıt kullanır.
pub fn key(name: &str) -> String {
    fold(name).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Adı belli olmayan işveren aranmaz: bulunan her bilgi başka bir şirketin olurdu.
pub fn skip(name: &str) -> Option<Skip> {
    let name = key(name);
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if name.is_empty() || has(&["gizli firma", "gizli şirket", "confidential", "undisclosed"]) {
        Some(Skip::Hidden)
    } else if has(&["müşterisi", "client of", "'s client", "(client"]) {
        Some(Skip::Client)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_employers_and_clients_of_agencies_are_not_searched() {
        assert_eq!(skip("Gizli firma (sağlık)"), Some(Skip::Hidden));
        assert_eq!(skip("GİZLİ FİRMA"), Some(Skip::Hidden));
        assert_eq!(skip("  "), Some(Skip::Hidden));
        assert_eq!(skip("Örnek Aracı (bir banka müşterisi)"), Some(Skip::Client));
        assert_eq!(skip("Örnek Yazılım"), None);
    }

    #[test]
    fn two_spellings_share_one_record() {
        assert_eq!(key("ÖRNEK  YAZILIM"), key("Örnek Yazılım"));
        assert_ne!(key("Örnek Yazılım"), key("Örnek Holding"));
    }
}
