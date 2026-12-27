//! Zayıf yön analizi: bir konuya ne kadar hâkimsin?

use crate::model::Outcome;

/// Bu sayının altında yanıt varsa hüküm vermeyiz; iki soruyla "zayıfsın" demek haksızlık olur.
pub const MIN_ANSWERS: usize = 4;
/// Bu puanın altı "zayıf" sayılır.
pub const WEAK_BELOW: f64 = 0.6;

const WINDOW: usize = 12;
const DECAY: f64 = 0.85;

/// 0 ile 1 arası hâkimiyet puanı. `outcomes` en yeniden en eskiye sıralı gelir.
/// Yeterli yanıt yoksa `None` döner.
///
/// Yeni yanıtlar daha ağır basar: her adım geriye gidişte ağırlık 0,85 ile çarpılır.
pub fn score(outcomes: &[Outcome]) -> Option<f64> {
    if outcomes.len() < MIN_ANSWERS {
        return None;
    }
    let mut weight = 1.0;
    let mut total = 0.0;
    let mut weights = 0.0;
    for outcome in outcomes.iter().take(WINDOW) {
        total += weight * value(*outcome);
        weights += weight;
        weight *= DECAY;
    }
    Some((total / weights).clamp(0.0, 1.0))
}

fn value(outcome: Outcome) -> f64 {
    match outcome {
        Outcome::Solid => 1.0,
        Outcome::Lucky => 0.5,
        Outcome::Wrong => 0.0,
        Outcome::Overconfident => -0.25,
    }
}
