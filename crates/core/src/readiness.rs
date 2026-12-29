//! İşlere hazırlık: şartlar ile gerçek yanıtları buluşturur.
//!
//! Çıkan sayı "ölçülen şartlara ne kadar hâkimsin" demektir; işe alınma ihtimali değildir.
//! Ölçülmeyen kısım skora gizlice sıfır ya da tam puan olarak girmez, `unmeasured` ile ayrıca söylenir.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use crate::mastery::{self, State};
use crate::model::{CaseResult, Need, Outcome, Requirement};
use crate::store::{Attempt, SavedJob};

/// Quiz daha ağır basar: çok sayıda kısa sorudan gelir ve cevabı kesindir. Vakada ise ölçüt azdır,
/// puanı da yorum içerir. İkisinin toplamı 1'dir.
const QUIZ_SHARE: f64 = 0.7;
const CASE_SHARE: f64 = 0.3;
/// Quiz ölçümü yokken tek bir ölçütle hüküm vermeyiz; [`mastery::MIN_ANSWERS`] ile aynı düşünce.
/// Sayı daha küçük, çünkü bir ölçüt tek soruluk yanıttan daha çok şey gösterir.
const MIN_CASE_MARKS: usize = 2;
/// Bir ölçütün tam puanı.
const FULL_POINTS: u8 = 4;
/// Zorunlu şart, tercih edilenin üç katı sayılır: birkaç "olsa iyi olur" bir zorunlu eksiği örtmesin.
const MUST_WEIGHT: f64 = 3.0;
const NICE_WEIGHT: f64 = 1.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JobReadiness {
    pub job: i64,
    pub company: String,
    pub role: String,
    /// Ölçülmüş konuların ağırlıklı ortalaması, 0 ile 1 arası. Hiçbiri ölçülmediyse `None`.
    pub score: Option<f64>,
    pub state: State,
    /// Ağırlığın ölçülmemiş payı, 0 ile 1 arası.
    pub unmeasured: f64,
    pub rows: Vec<RequirementRow>,
    /// Quizle ölçülemeyen şartlar; skora katılmaz.
    pub others: Vec<Requirement>,
    pub gap: Option<Gap>,
    /// Bu iş için değerlendirilmiş son prova. Skora katılmaz: prova az sayıda soruya ve mentorun
    /// yorumuna dayanır, quizle toplanırsa ikisinin de anlamı bulanır.
    pub rehearsal: Option<LastRehearsal>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LastRehearsal {
    pub at: i64,
    pub score: f64,
    /// Bu iş için değerlendirilmiş prova sayısı.
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RequirementRow {
    /// `None`: şart çıkarılmamış, satır işin konusundan geliyor.
    pub requirement: Option<Requirement>,
    pub topic: String,
    pub text: String,
    pub need: Need,
    pub score: Option<f64>,
    /// Kaç quiz yanıtı ve kaç vaka ölçütü var.
    pub answered: usize,
    pub case_marks: usize,
    pub state: State,
}

/// En büyük açık ve o konunun kaç işte istendiği.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Gap {
    pub text: String,
    pub topic: String,
    pub jobs: usize,
}

/// `attempts` en yeniden en eskiye sıralı gelir. `topic_name` konu kimliğini ekranda görünen ada çevirir.
pub fn of_jobs(
    jobs: &[(SavedJob, Vec<Requirement>)],
    attempts: &[Attempt],
    cases: &[CaseResult],
    topic_name: &dyn Fn(&str) -> String,
) -> Vec<JobReadiness> {
    let evidence = Evidence::new(attempts, cases);
    let rows: Vec<Vec<RequirementRow>> = jobs
        .iter()
        .map(|(saved, requirements)| rows(&saved.job.topics, requirements, &evidence, topic_name))
        .collect();
    // Açığın kaç işte istendiğini bilmek için önce bütün işlerin satırları hazır olmalı.
    let demand = demand(&rows);
    jobs.iter()
        .zip(rows)
        .map(|((saved, requirements), rows)| {
            let (score, unmeasured) = total(&rows);
            JobReadiness {
                job: saved.id,
                company: saved.job.company.clone(),
                role: saved.job.role.clone(),
                score,
                state: State::of(score),
                unmeasured,
                gap: biggest_gap(&rows).map(|row| Gap {
                    text: row.text.clone(),
                    topic: row.topic.clone(),
                    jobs: demand.get(&row.topic).copied().unwrap_or(0),
                }),
                rehearsal: None,
                rows,
                others: requirements.iter().filter(|r| r.topic.is_none()).cloned().collect(),
            }
        })
        .collect()
}

/// Konu başına toplanmış kanıt. Bir kez gruplanır (LINQ'teki `ToLookup`), her satır buradan okur.
struct Evidence<'a> {
    quiz: HashMap<&'a str, Vec<Outcome>>,
    /// Vaka ölçütlerinin 0 ile 1 arasına çekilmiş puanları.
    marks: HashMap<&'a str, Vec<f64>>,
}

impl<'a> Evidence<'a> {
    fn new(attempts: &'a [Attempt], cases: &'a [CaseResult]) -> Self {
        let mut quiz: HashMap<&str, Vec<Outcome>> = HashMap::new();
        for attempt in attempts {
            quiz.entry(&attempt.topic).or_default().push(attempt.outcome);
        }
        let mut marks: HashMap<&str, Vec<f64>> = HashMap::new();
        for mark in cases.iter().flat_map(|case| &case.marks) {
            // Konusu olmayan ölçüt (anlatım, yapı gibi) hiçbir şarta kanıt sayılmaz.
            if let Some(topic) = &mark.topic {
                let points = f64::from(mark.points.min(FULL_POINTS)) / f64::from(FULL_POINTS);
                marks.entry(topic).or_default().push(points);
            }
        }
        Self { quiz, marks }
    }

    fn row(&self, requirement: Option<Requirement>, topic: &str, text: String, need: Need) -> RequirementRow {
        let quiz = self.quiz.get(topic).map_or(&[][..], Vec::as_slice);
        let marks = self.marks.get(topic).map_or(&[][..], Vec::as_slice);
        let score = combine(mastery::score(quiz), marks);
        RequirementRow {
            requirement,
            topic: topic.to_string(),
            text,
            need,
            score,
            answered: quiz.len(),
            case_marks: marks.len(),
            state: State::of(score),
        }
    }
}

fn combine(quiz: Option<f64>, marks: &[f64]) -> Option<f64> {
    let case = (!marks.is_empty()).then(|| marks.iter().sum::<f64>() / marks.len() as f64);
    match (quiz, case) {
        (Some(quiz), Some(case)) => Some(QUIZ_SHARE * quiz + CASE_SHARE * case),
        (Some(quiz), None) => Some(quiz),
        (None, case) => case.filter(|_| marks.len() >= MIN_CASE_MARKS),
    }
}

/// Şart listesi varsa satırlar ondan, yoksa işin konularından gelir. İkisi karışmaz: şartlar
/// okunduysa kelimeden tahmin edilen konulara gerek kalmaz.
fn rows(
    topics: &[String],
    requirements: &[Requirement],
    evidence: &Evidence,
    topic_name: &dyn Fn(&str) -> String,
) -> Vec<RequirementRow> {
    if requirements.is_empty() {
        return topics.iter().map(|id| evidence.row(None, id, topic_name(id), Need::Must)).collect();
    }
    requirements
        .iter()
        .filter_map(|requirement| {
            let topic = requirement.topic.as_deref()?;
            Some(evidence.row(Some(requirement.clone()), topic, requirement.text.clone(), requirement.need))
        })
        .collect()
}

/// İşin skoru ve ölçülmemiş payı.
fn total(rows: &[RequirementRow]) -> (Option<f64>, f64) {
    // Aynı konuya bağlı şartlar aynı kanıta dayanır. Her birini saymak, ilanda üç cümleyle geçen
    // konuyu üç kat önemli yapardı; bu yüzden konu bir kez, en yüksek ağırlığıyla sayılır.
    // `BTreeMap` (SortedDictionary) hep aynı sırayla toplar; ondalık sonuç her açılışta aynı çıkar.
    let mut topics: BTreeMap<&str, (f64, Option<f64>)> = BTreeMap::new();
    for row in rows {
        let entry = topics.entry(&row.topic).or_insert((0.0, row.score));
        entry.0 = entry.0.max(weight(row.need));
    }
    let (mut all, mut measured, mut points) = (0.0, 0.0, 0.0);
    for (weight, score) in topics.into_values() {
        all += weight;
        if let Some(score) = score {
            measured += weight;
            points += weight * score;
        }
    }
    if measured == 0.0 {
        // Hiç satır yoksa da buraya düşer; sıfıra bölme olmaz.
        return (None, 1.0);
    }
    (Some(points / measured), (all - measured) / all)
}

fn weight(need: Need) -> f64 {
    match need {
        Need::Must => MUST_WEIGHT,
        Need::Nice => NICE_WEIGHT,
    }
}

/// Önce ölçülmüş ama henüz hazır olmayanlar (zorunlular önde, en düşük skor önce), yoksa ilk ölçülmemiş zorunlu.
/// Bilinen bir zayıflık, bilinmeyenden daha kesin bir çalışma nedenidir.
fn biggest_gap(rows: &[RequirementRow]) -> Option<&RequirementRow> {
    let measured = |row: &&RequirementRow| matches!(row.state, State::Weak | State::Growing);
    let weakest = rows.iter().filter(measured).min_by(|a, b| {
        let optional = |row: &RequirementRow| row.need == Need::Nice;
        // `false < true`: zorunlular öne gelir. `then_with`, LINQ'teki `ThenBy` gibidir.
        optional(a).cmp(&optional(b)).then_with(|| {
            let score = |row: &RequirementRow| row.score.unwrap_or(1.0);
            score(a).total_cmp(&score(b))
        })
    });
    weakest.or_else(|| rows.iter().find(|row| row.state == State::Unmeasured && row.need == Need::Must))
}

/// Konu → o konuyu isteyen iş sayısı. Bir iş aynı konuyu iki şartla istese de bir kez sayılır.
fn demand(jobs: &[Vec<RequirementRow>]) -> HashMap<String, usize> {
    let mut demand = HashMap::new();
    for rows in jobs {
        for topic in rows.iter().map(|row| &row.topic).collect::<HashSet<_>>() {
            *demand.entry(topic.clone()).or_default() += 1;
        }
    }
    demand
}
