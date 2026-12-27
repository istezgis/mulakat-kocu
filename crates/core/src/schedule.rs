//! Aralıklı tekrar: bir soru ne zaman yeniden sorulmalı?
//!
//! Fikir basit: hatırladıkça aralık uzar, unuttukça kısalır. Böylece eski konular
//! tam unutulmaya başlarken araya serpiştirilir.

use crate::model::Outcome;

pub const DAY: i64 = 86_400;
const FIRST_INTERVAL: f64 = 3.0;
const MAX_INTERVAL: f64 = 120.0;
const START_EASE: f64 = 2.3;
/// Yanıtın üstünden bu kadar geçmeden doğru bilmek hatırlamak sayılmaz: açıklama daha akılda.
pub const REST: i64 = 8 * 3600;

/// Bir sorunun tekrar durumu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Card {
    /// Son aralık, gün cinsinden.
    pub interval: f64,
    /// Kolaylık katsayısı: her sağlam cevapta aralık bununla çarpılır.
    pub ease: f64,
    /// Sıradaki tekrarın zamanı (Unix saniyesi).
    pub due: i64,
    /// Arka arkaya sağlam cevap sayısı.
    pub streak: u32,
}

/// Önceki duruma ve yeni sonuca bakıp sorunun bir sonraki durumunu hesaplar.
/// `previous` ilk karşılaşmada `None` olur; `last` o durumun yazıldığı yanıtın zamanıdır.
pub fn next(previous: Option<Card>, last: Option<i64>, outcome: Outcome, now: i64) -> Card {
    let elapsed = last.map_or(i64::MAX, |last| now - last);
    // Az önce açıklamasını okuduğun soruyu doğru bilmen yarınki tekrarı ertelemez.
    if let Some(card) = previous.filter(|_| outcome.is_correct() && elapsed < REST) {
        return card;
    }
    let (interval, ease, streak) = match previous {
        Some(card) => (card.interval, card.ease, card.streak),
        None => (0.0, START_EASE, 0),
    };

    let (interval, ease, streak) = match outcome {
        Outcome::Solid if streak == 0 => (FIRST_INTERVAL, ease, 1),
        // Zamanından önce gelen doğru yanıt daha zayıf bir kanıttır: aralık, geçen süre kadar uzar.
        Outcome::Solid => {
            let waited = (elapsed as f64 / (interval * DAY as f64)).min(1.0);
            (interval * (1.0 + (ease - 1.0) * waited), ease + 0.05, streak + 1)
        }
        // Tahminle doğru: ceza yok ama ilerleme de yok, yarın tekrar.
        Outcome::Lucky => (1.0, ease, 0),
        Outcome::Wrong => (1.0, ease - 0.15, 0),
        // Emin olunan yanlış en tehlikelisi: en erken bu geri gelir, ama aynı gün değil (bkz. `session`).
        Outcome::Overconfident => (0.5, ease - 0.25, 0),
    };

    let interval = interval.min(MAX_INTERVAL);
    Card { interval, ease: ease.clamp(1.3, 2.8), due: now + (interval * DAY as f64) as i64, streak }
}
