//! Bir turda hangi soruların, hangi sırayla sorulacağını seçer.

use std::collections::{HashMap, HashSet};

use rand::Rng;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

use crate::mastery::WEAK_BELOW;
use crate::model::{Body, Question};
use crate::schedule::Card;

pub const SESSION_SIZE: usize = 7;
const MAX_DUE: usize = 3;
const MAX_WEAK: usize = 2;

/// Turun kapsamı.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum Scope {
    /// Karışık günlük tur.
    Daily,
    /// Yalnızca zayıf konular.
    Weak,
    /// Seçilen konular: tek konu ya da bir işin istediği konular.
    Topics { ids: Vec<String> },
    /// Oluşturulmuş bir egzersiz: soruları bellidir, seçim yapılmaz.
    Exercise { id: i64 },
}

/// Sorunun neden bu tura girdiği. Ekranda kullanıcıya söylenir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    Due,
    Weak,
    New,
    Past,
    /// Kullanıcının istediği egzersizden.
    Exercise,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub question_id: String,
    pub reason: Reason,
}

/// Seçim için gereken her şey. Tek struct'ta toplamak, uzun parametre listesinden okunaklıdır.
///
/// `'a` bir yaşam süresi (lifetime) işaretidir: "bu struct, ödünç aldığı verilerden
/// uzun yaşayamaz" der. C#'ta çöp toplayıcının yaptığı işi burada derleyici denetler.
pub struct Input<'a> {
    pub questions: &'a [Question],
    pub cards: &'a HashMap<String, Card>,
    pub mastery: &'a HashMap<String, f64>,
    /// Konuyu isteyen başvuru sayısı; çok istenen konunun yeni soruları öne geçer.
    pub demand: &'a HashMap<String, usize>,
    pub now: i64,
}

pub fn plan(input: &Input, scope: &Scope, rng: &mut impl Rng) -> Vec<Planned> {
    let mut pool: Vec<&Question> =
        input.questions.iter().filter(|question| in_scope(question, scope, input.mastery)).collect();
    // Önce karıştır, sonra kararlı sırala: eşit öncelikliler her turda farklı gelir.
    pool.shuffle(rng);

    let is_weak =
        |question: &Question| input.mastery.get(&question.topic).is_some_and(|score| *score < WEAK_BELOW);
    let card = |question: &Question| input.cards.get(&question.id);

    // 1) Vakti gelen tekrarlar, en çok gecikmiş olan önce.
    let mut due: Vec<_> =
        pool.iter().copied().filter(|q| card(q).is_some_and(|c| c.due <= input.now)).collect();
    due.sort_by_key(|q| card(q).map(|c| c.due));

    // 2) Zayıf konular, en zayıf önce; o konuda henüz görülmemiş sorular öncelikli.
    let mut weak: Vec<_> = pool.iter().copied().filter(|q| is_weak(q)).collect();
    weak.sort_by(|a, b| {
        let key = |q: &Question| (input.mastery[&q.topic], card(q).is_some());
        key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
    });

    // 3) Yeni sorular: konu başına az görülen önce, eşitlikte işlerin çok istediği önce.
    let fresh = spread_over_topics(pool.iter().copied().filter(|q| card(q).is_none()).collect(), input);

    // 4) Geçmişten: vakti gelmemiş ama daha önce görülmüş sorular, en eski aralıklar önce.
    let mut past: Vec<_> = pool.iter().copied().filter(|q| card(q).is_some()).collect();
    past.sort_by_key(|q| card(q).map(|c| c.due));

    let mut picker = Picker::default();
    picker.take(&due, MAX_DUE, Reason::Due);
    picker.take(&weak, MAX_WEAK, Reason::Weak);
    // Vakti gelen tekrar yoksa bile araya geçmişten bir soru serpiştir.
    if picker.count(Reason::Due) == 0 {
        picker.take(&past, 1, Reason::Past);
    }
    picker.take(&fresh, SESSION_SIZE, Reason::New);
    // Yeni soru bittiyse kalan yerleri tekrarlar ve geçmiş doldurur.
    picker.take(&due, SESSION_SIZE, Reason::Due);
    picker.take(&past, SESSION_SIZE, Reason::Past);

    interleave(picker.picked)
}

fn in_scope(question: &Question, scope: &Scope, mastery: &HashMap<String, f64>) -> bool {
    match scope {
        Scope::Daily => true,
        Scope::Weak => mastery.get(&question.topic).is_some_and(|score| *score < WEAK_BELOW),
        Scope::Topics { ids } => ids.contains(&question.topic),
        // Egzersizin soruları kayıtlıdır; `Coach::start` onları doğrudan okur.
        Scope::Exercise { .. } => false,
    }
}

/// Yeni soruları konulara yayar: her konudan bir soru, sonra ikinciler...
fn spread_over_topics<'a>(questions: Vec<&'a Question>, input: &Input) -> Vec<&'a Question> {
    // Konu başına daha önce görülen soru sayısından başla ki az çalışılan konu öne geçsin.
    let mut turn: HashMap<&str, usize> = HashMap::new();
    for question in input.questions {
        if input.cards.contains_key(&question.id) {
            *turn.entry(&question.topic).or_default() += 1;
        }
    }
    let mut ranked: Vec<_> = questions
        .into_iter()
        .map(|question| {
            let seen = turn.entry(&question.topic).or_default();
            let rank = *seen;
            *seen += 1;
            let demand = input.demand.get(&question.topic).copied().unwrap_or(0);
            // `Reverse` büyükten küçüğe sıralatır.
            ((rank, std::cmp::Reverse(demand)), question)
        })
        .collect();
    ranked.sort_by_key(|(key, _)| *key);
    ranked.into_iter().map(|(_, question)| question).collect()
}

/// Aynı soruyu iki kez almadan, tur dolana kadar seçim yapar.
#[derive(Default)]
struct Picker<'a> {
    picked: Vec<(&'a Question, Reason)>,
    ids: HashSet<&'a str>,
}

impl<'a> Picker<'a> {
    fn take(&mut self, candidates: &[&'a Question], limit: usize, reason: Reason) {
        let mut taken = 0;
        for question in candidates {
            if taken == limit || self.picked.len() == SESSION_SIZE {
                return;
            }
            if self.ids.insert(&question.id) {
                self.picked.push((question, reason));
                taken += 1;
            }
        }
    }

    fn count(&self, reason: Reason) -> usize {
        self.picked.iter().filter(|(_, r)| *r == reason).count()
    }
}

/// Aynı konunun ve aynı soru türünün art arda gelmesini önler.
/// Karışık sıra hem sıkmaz hem de kalıcı öğrenmeye yardım eder (interleaving).
fn interleave(mut rest: Vec<(&Question, Reason)>) -> Vec<Planned> {
    let mut ordered: Vec<(&Question, Reason)> = Vec::with_capacity(rest.len());
    while !rest.is_empty() {
        let best = match ordered.last() {
            None => rest.iter().position(|(q, _)| matches!(q.body, Body::Choice { .. })).unwrap_or(0),
            Some((last, _)) => {
                let cost = |q: &Question| {
                    let same_topic = q.topic == last.topic;
                    // `discriminant` yalnızca enum'un hangi seçenek olduğuna bakar.
                    let same_kind = std::mem::discriminant(&q.body) == std::mem::discriminant(&last.body)
                        && !matches!(q.body, Body::Choice { .. });
                    (same_topic, same_kind)
                };
                (0..rest.len()).min_by_key(|i| cost(rest[*i].0)).unwrap_or(0)
            }
        };
        ordered.push(rest.remove(best));
    }
    ordered
        .into_iter()
        .map(|(question, reason)| Planned { question_id: question.id.clone(), reason })
        .collect()
}
