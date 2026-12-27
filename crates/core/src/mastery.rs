//! Zayıf yön analizi: bir konuya ne kadar hâkimsin?

use serde::Serialize;

use crate::model::Outcome;

/// Bu sayının altında yanıt varsa hüküm vermeyiz; iki soruyla "zayıfsın" demek haksızlık olur.
pub const MIN_ANSWERS: usize = 4;
/// Durum sınırları, yüzde olarak. Uygulamadaki tek kaynak burasıdır: arayüz sayıyı bilmez,
/// yalnızca [`State`] alır; tur planı ve iş hazırlığı da aynı sınırı kullanır.
const GROWING_FROM: f64 = 50.0;
const READY_FROM: f64 = 70.0;

/// Bir konunun ya da şartın durumu. Ekrandaki üç grup ve "ölçülmedi" yazısı buradan gelir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Weak,
    Growing,
    Ready,
    Unmeasured,
}

impl State {
    /// Ekranda yazan yuvarlanmış yüzdeye bakar; yoksa 0,496 için "%50" yazıp "zayıf" derdik.
    pub fn of(score: Option<f64>) -> Self {
        match score.map(|score| (score * 100.0).round()) {
            None => Self::Unmeasured,
            Some(percent) if percent < GROWING_FROM => Self::Weak,
            Some(percent) if percent < READY_FROM => Self::Growing,
            Some(_) => Self::Ready,
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Sınır, ekranda görünen yüzdeyle aynı yerde olmalı.
    #[test]
    fn state_matches_the_percentage_on_screen() {
        let states =
            [None, Some(0.0), Some(0.494), Some(0.496), Some(0.694), Some(0.696), Some(1.0)].map(State::of);
        use State::{Growing, Ready, Unmeasured, Weak};
        assert_eq!(states, [Unmeasured, Weak, Weak, Growing, Growing, Ready, Ready]);
    }
}
