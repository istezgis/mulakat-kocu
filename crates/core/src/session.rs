//! Bir turda hangi soruların, hangi sırayla sorulacağını seçer.
//!
//! Tekrar kuralları:
//! - Bugün yanıtlanan soru bugün geri gelmez. Kullanıcı isterse yanlışlarını kendisi açar.
//! - Tekrar zamanı sorunun değil kavramın zamanıdır: elde varsa aynı kavramın görülmemiş sorusu gelir.
//! - Bir turda birebir tekrar en çok [`MAX_REPEATS`]. Fazlası kaybolmaz, sonraki turlara kalır.
//! - Soru yetmezse tur kısa kalır; boş yer eski sorularla sessizce doldurulmaz.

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
/// Daha önce yanıtlanmış bir sorunun aynısı.
pub const MAX_REPEATS: usize = 2;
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
    /// Yalnızca zamanı gelen tekrarlar; kullanıcı ister.
    Due,
    /// Son yanıtı yanlış olan sorular; kullanıcı ister, bugünküler de gelir.
    Mistakes,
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
    /// Kullanıcının yeniden açtığı yanlışı.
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
    /// Emekli sorular da içindedir: kavramın son yanıtı onlardan birinde olabilir.
    pub questions: &'a [Question],
    pub cards: &'a HashMap<String, Card>,
    /// Soru → son yanıtının zamanı.
    pub last: &'a HashMap<String, i64>,
    /// Gösterilmiş ama yanıtlanmamış sorular; başka soru varken yeniden gösterilmez.
    pub shown: &'a HashSet<String>,
    pub mastery: &'a HashMap<String, f64>,
    /// Konuyu isteyen başvuru sayısı; çok istenen konunun yeni soruları öne geçer.
    pub demand: &'a HashMap<String, usize>,
    /// Konu → istenen seviye. Yeni ve zayıf konu sorularına uygulanır; tekrarlar seviyeye bakmaz,
    /// çünkü zamanı geçen tekrar unutulur.
    pub levels: &'a HashMap<String, Level>,
    pub now: i64,
    /// Bu andan sonra yanıtlanan soru bugün geri gelmez.
    pub today: i64,
}

impl Input<'_> {
    fn card(&self, question: &Question) -> Option<Card> {
        self.cards.get(&question.id).copied()
    }

    fn answered_at(&self, question: &Question) -> i64 {
        self.last.get(&question.id).copied().unwrap_or(i64::MIN)
    }

    fn rested(&self, question: &Question) -> bool {
        self.answered_at(question) < self.today
    }
}

/// Kavram → en son yanıtlanan sorusu. Kavramın tekrar zamanı bu sorunun kartında durur.
pub fn latest_by_concept<'a>(
    questions: &'a [Question],
    last: &HashMap<String, i64>,
) -> HashMap<&'a str, &'a Question> {
    let mut latest: HashMap<&str, &Question> = HashMap::new();
    for question in questions.iter().filter(|question| last.contains_key(&question.id)) {
        let known = latest.entry(question.concept()).or_insert(question);
        if last[&question.id] > last[&known.id] {
            *known = question;
        }
    }
    latest
}

/// Zamanı gelen kavramlar, en acil olan önce; her biri için sorulacak soru.
///
/// Aciliyet, gecikmenin aralığa oranıdır. Yarın sorulması gereken bir yanlış 3 gün gecikince unutulur;
/// iki ay aralıklı bir soruda 3 gün önemsizdir. Yer sınırlı olduğu için sıra bu farkı gözetir.
pub fn due<'a>(input: &Input<'a>, pool: &[&'a Question]) -> Vec<&'a Question> {
    let latest = latest_by_concept(input.questions, input.last);
    // Provadan tekrara eklenen soru: kartı var, yanıtı yok.
    let planted: Vec<(&str, &Question)> = input
        .questions
        .iter()
        .filter(|question| input.card(question).is_some() && !latest.contains_key(question.concept()))
        .map(|question| (question.concept(), question))
        .collect();
    let mut found: Vec<(f64, &Question)> = latest
        .into_iter()
        .chain(planted)
        .filter(|(_, latest)| input.rested(latest))
        .filter_map(|(concept, latest)| {
            let card = input.card(latest)?;
            let late = (input.now - card.due) as f64 / card.interval;
            // Önce görülmemiş kardeş soru, seviyesi en yakın olan; yoksa en uzun süredir görülmeyen.
            let best = pool
                .iter()
                .filter(|question| question.concept() == concept && input.rested(question))
                .min_by_key(|question| match input.card(question) {
                    None => (false, i64::from(level_gap(question, input))),
                    Some(_) => (true, input.answered_at(question)),
                })?;
            (card.due <= input.now).then_some((late, *best))
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    found.into_iter().map(|(_, question)| question).collect()
}

pub fn plan(input: &Input, scope: &Scope, rng: &mut impl Rng) -> Vec<Planned> {
    let mut pool: Vec<&Question> =
        input.questions.iter().filter(|question| in_scope(question, scope, input.mastery)).collect();
    pool.retain(|question| question.successor.is_none());
    // Önce karıştır, sonra kararlı sırala: eşit öncelikliler her turda farklı gelir.
    pool.shuffle(rng);

    let due = due(input, &pool);
    let mut picker = Picker::new(input);
    if *scope == Scope::Due {
        picker.repeats = SESSION_SIZE;
        picker.take(&due, SESSION_SIZE, Reason::Due);
    } else {
        // Yeni sorular: istenen seviyeye yakın, sonra konu başına az görülen, sonra işlerin çok
        // istediği önce.
        let fresh: Vec<_> = pool.iter().copied().filter(|q| input.card(q).is_none()).collect();
        let fresh = spread_over_topics(fresh, input);
        // Zayıf konuların yenileri, en zayıf olan önce. Kararlı sıralama seviye sırasını korur.
        let mut weak: Vec<_> = fresh.iter().copied().filter(|q| is_weak(q, input.mastery)).collect();
        weak.sort_by(|a, b| {
            let key = |q: &Question| (level_gap(q, input), input.mastery[&q.topic]);
            key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
        });

        picker.take(&due, MAX_DUE, Reason::Due);
        picker.take(&weak, MAX_WEAK, Reason::Weak);
        picker.take(&fresh, SESSION_SIZE, Reason::New);
        // Yeni soru bittiyse kalan yerlere zamanı gelen öteki kavramların görülmemiş soruları gelir.
        picker.take(&due, SESSION_SIZE, Reason::Due);
    }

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
        Scope::Due => true,
        // Bu ikisinin soruları bellidir; `Coach::start` onları doğrudan okur.
        Scope::Mistakes | Scope::Exercise { .. } => false,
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
    let concepts = latest_by_concept(input.questions, input.last);
    questions.sort_by_key(|question| level_gap(question, input));
    let mut ranked: Vec<_> = questions
        .into_iter()
        .map(|question| {
            let seen = turn.entry(&question.topic).or_default();
            let rank = *seen;
            *seen += 1;
            let demand = input.demand.get(&question.topic).copied().unwrap_or(0);
            let known = concepts.contains_key(question.concept());
            let shown = input.shown.contains(&question.id);
            // `Reverse` büyükten küçüğe sıralatır. `false`, `true`dan önce gelir: bilinen bir kavramın
            // zamanı gelmemiş kardeş sorusu, hiç sorulmamış kavramların arkasında bekler.
            ((level_gap(question, input), known, shown, rank, std::cmp::Reverse(demand)), question)
        })
        .collect();
    ranked.sort_by_key(|(key, _)| *key);
    ranked.into_iter().map(|(_, question)| question).collect()
}

/// Tur dolana kadar seçim yapar: her kavramdan bir soru, sınırlı sayıda birebir tekrar.
struct Picker<'a> {
    input: &'a Input<'a>,
    picked: Vec<(&'a Question, Reason)>,
    concepts: HashSet<&'a str>,
    /// Kalan birebir tekrar hakkı.
    repeats: usize,
}

impl<'a> Picker<'a> {
    fn new(input: &'a Input<'a>) -> Self {
        Self { input, picked: Vec::new(), concepts: HashSet::new(), repeats: MAX_REPEATS }
    }

    fn take(&mut self, candidates: &[&'a Question], limit: usize, reason: Reason) {
        let mut taken = 0;
        for question in candidates {
            if taken == limit || self.picked.len() == SESSION_SIZE {
                return;
            }
            let repeat = self.input.card(question).is_some();
            if (repeat && self.repeats == 0) || !self.concepts.insert(question.concept()) {
                continue;
            }
            self.repeats -= usize::from(repeat);
            self.picked.push((question, reason));
            taken += 1;
        }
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
