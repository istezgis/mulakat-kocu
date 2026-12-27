//! Bir turda hangi soruların, hangi sırayla sorulacağını seçer.

use std::collections::{HashMap, HashSet};

use rand::Rng;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

use crate::level::Level;
use crate::mastery::State;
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
    /// İstenen seviyede görülmemiş soru kalmadığı için en yakını geldiyse, istenen seviye.
    pub wanted: Option<Level>,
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
    /// Konu → istenen seviye. Yeni ve zayıf konu sorularına uygulanır; tekrarlar seviyeye bakmaz,
    /// çünkü zamanı geçen tekrar unutulur.
    pub levels: &'a HashMap<String, Level>,
    pub now: i64,
}

pub fn plan(input: &Input, scope: &Scope, rng: &mut impl Rng) -> Vec<Planned> {
    let mut pool: Vec<&Question> =
        input.questions.iter().filter(|question| in_scope(question, scope, input.mastery)).collect();
    // Önce karıştır, sonra kararlı sırala: eşit öncelikliler her turda farklı gelir.
    pool.shuffle(rng);

    let card = |question: &Question| input.cards.get(&question.id);

    // 1) Vakti gelen tekrarlar, en çok gecikmiş olan önce.
    let mut due: Vec<_> =
        pool.iter().copied().filter(|q| card(q).is_some_and(|c| c.due <= input.now)).collect();
    due.sort_by_key(|q| card(q).map(|c| c.due));

    // 2) Zayıf konular: görülmemiş olan, istenen seviyeye en yakın olan, en zayıf olan önce.
    let mut weak: Vec<_> = pool.iter().copied().filter(|q| is_weak(q, input.mastery)).collect();
    weak.sort_by(|a, b| {
        let key = |q: &Question| (card(q).is_some(), level_gap(q, input), input.mastery[&q.topic]);
        key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
    });

    // 3) Yeni sorular: istenen seviyeye yakın, sonra konu başına az görülen, sonra işlerin çok
    // istediği önce.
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
        .into_iter()
        .map(|(question, reason)| {
            let wanted = wanted_level(question, input);
            let missed = matches!(reason, Reason::New | Reason::Weak) && question.level != Some(wanted);
            Planned { question_id: question.id.clone(), reason, wanted: missed.then_some(wanted) }
        })
        .collect()
}

fn wanted_level(question: &Question, input: &Input) -> Level {
    input.levels.get(&question.topic).copied().unwrap_or(Level::Medium)
}

/// İstenen seviyeye uzaklık. Seviyesi bilinmeyen soru en sona kalır.
fn level_gap(question: &Question, input: &Input) -> u8 {
    question.level.map_or(u8::MAX, |level| level.distance(wanted_level(question, input)))
}

fn in_scope(question: &Question, scope: &Scope, mastery: &HashMap<String, f64>) -> bool {
    match scope {
        Scope::Daily => true,
        Scope::Weak => is_weak(question, mastery),
        Scope::Topics { ids } => ids.contains(&question.topic),
        // Egzersizin soruları kayıtlıdır; `Coach::start` onları doğrudan okur.
        Scope::Exercise { .. } => false,
    }
}

fn is_weak(question: &Question, mastery: &HashMap<String, f64>) -> bool {
    State::of(mastery.get(&question.topic).copied()) == State::Weak
}

/// Yeni soruları konulara yayar: her konudan bir soru, sonra ikinciler...
fn spread_over_topics<'a>(mut questions: Vec<&'a Question>, input: &Input) -> Vec<&'a Question> {
    // Konu başına daha önce görülen soru sayısından başla ki az çalışılan konu öne geçsin.
    let mut turn: HashMap<&str, usize> = HashMap::new();
    for question in input.questions {
        if input.cards.contains_key(&question.id) {
            *turn.entry(&question.topic).or_default() += 1;
        }
    }
    questions.sort_by_key(|question| level_gap(question, input));
    let mut ranked: Vec<_> = questions
        .into_iter()
        .map(|question| {
            let seen = turn.entry(&question.topic).or_default();
            let rank = *seen;
            *seen += 1;
            let demand = input.demand.get(&question.topic).copied().unwrap_or(0);
            // `Reverse` büyükten küçüğe sıralatır.
            ((level_gap(question, input), rank, std::cmp::Reverse(demand)), question)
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
fn interleave(mut rest: Vec<(&Question, Reason)>) -> Vec<(&Question, Reason)> {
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
}
