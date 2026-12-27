//! Skor tablosu. Yalnızca gerçek yanıt kayıtlarından hesaplanır; puan, rozet ya da rakip yoktur.

use std::collections::HashSet;

use serde::Serialize;

use crate::level::Level;
use crate::mastery::{self, State};
use crate::model::{Outcome, Topic};
use crate::schedule::DAY;
use crate::store::Attempt;

/// Değişim bu kadar gün öncesiyle karşılaştırılır.
const CHANGE_DAYS: i64 = 30;

#[derive(Debug, Clone, Serialize)]
pub struct ScoreBoard {
    pub answered: usize,
    /// Doğru yanıtların oranı, 0 ile 1 arası. Hiç yanıt yoksa `None`.
    pub accuracy: Option<f64>,
    pub overconfident: usize,
    pub topics: Vec<ScoreRow>,
    pub exercises: Vec<PastExercise>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScoreRow {
    pub id: String,
    pub name: String,
    /// `None`: hüküm vermek için yeterli yanıt yok.
    pub score: Option<f64>,
    pub state: State,
    /// Bu konuda şu an sorulan seviye.
    pub level: Level,
    pub answered: usize,
    /// En az bir kez yanıtlanan farklı soru.
    pub questions: usize,
    pub accuracy: Option<f64>,
    pub overconfident: usize,
    /// Son çalışma zamanı (Unix saniyesi).
    pub last: Option<i64>,
    /// Puanın 30 gün öncesine göre farkı. O gün de ölçülmüş değilse `None`.
    pub change: Option<f64>,
}

/// Oluşturulmuş bir egzersiz ve sonucu.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PastExercise {
    pub id: i64,
    pub title: String,
    pub at: i64,
    pub total: u32,
    pub answered: u32,
    pub correct: u32,
}

/// `attempts` en yeniden en eskiye sıralı gelir.
pub fn row(topic: &Topic, attempts: &[Attempt], level: Level, now: i64) -> ScoreRow {
    let own: Vec<&Attempt> = attempts.iter().filter(|attempt| attempt.topic == topic.id).collect();
    let score_until = |time: i64| {
        let outcomes: Vec<Outcome> = own.iter().filter(|a| a.at <= time).map(|a| a.outcome).collect();
        mastery::score(&outcomes)
    };
    let score = score_until(i64::MAX);
    ScoreRow {
        id: topic.id.clone(),
        name: topic.name.clone(),
        score,
        state: State::of(score),
        level,
        answered: own.len(),
        questions: own.iter().map(|a| a.question_id.as_str()).collect::<HashSet<_>>().len(),
        accuracy: accuracy(own.iter().copied()),
        overconfident: overconfident(own.iter().copied()),
        last: own.first().map(|a| a.at),
        // `zip`: iki değer de varsa eşle, biri yoksa `None`.
        change: score.zip(score_until(now - CHANGE_DAYS * DAY)).map(|(new, old)| new - old),
    }
}

pub fn accuracy<'a>(attempts: impl Iterator<Item = &'a Attempt>) -> Option<f64> {
    let (mut all, mut correct) = (0_u32, 0_u32);
    for attempt in attempts {
        all += 1;
        correct += u32::from(attempt.outcome.is_correct());
    }
    (all > 0).then(|| f64::from(correct) / f64::from(all))
}

pub fn overconfident<'a>(attempts: impl Iterator<Item = &'a Attempt>) -> usize {
    attempts.filter(|attempt| attempt.outcome == Outcome::Overconfident).count()
}
