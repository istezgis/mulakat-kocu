//! Yanıtı değerlendirir. Saf fonksiyon: veritabanına ya da saate dokunmaz, testi kolaydır.

use crate::error::{Error, Result};
use crate::model::{Answer, Body, Outcome, Question};

pub fn grade(question: &Question, answer: &Answer, confident: bool) -> Result<Outcome> {
    // İki değeri birlikte eşleştiriyoruz: soru türü ile yanıt türü aynı olmalı.
    // C#'taki `switch` ifadesinin tuple pattern'i ile aynı fikir.
    match (&question.body, answer) {
        (Body::Choice { answer: correct, .. }, Answer::Choice { text }) => {
            Ok(from_correctness(text == correct, confident))
        }
        (Body::Order { steps }, Answer::Order { steps: given }) => {
            Ok(from_correctness(given == steps, confident))
        }
        (Body::Recall { points }, Answer::Recall { covered }) => {
            let ratio = *covered as f64 / points.len() as f64;
            Ok(if ratio >= 0.7 {
                Outcome::Solid
            } else if ratio >= 0.4 {
                Outcome::Lucky
            } else {
                Outcome::Wrong
            })
        }
        _ => Err(Error::AnswerMismatch),
    }
}

fn from_correctness(correct: bool, confident: bool) -> Outcome {
    match (correct, confident) {
        (true, true) => Outcome::Solid,
        (true, false) => Outcome::Lucky,
        (false, false) => Outcome::Wrong,
        (false, true) => Outcome::Overconfident,
    }
}
