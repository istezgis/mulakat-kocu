//! Vaka çalışmaları: hazır vakalar ve kendi kendine puanlama.
//!
//! Mentor bağlı değilken de vaka çözülebilsin diye birkaç vaka uygulamanın içinde gelir.
//! Kullanıcı bu durumda rubriğe bakarak kendini puanlar.

use std::collections::HashSet;

use crate::error::{Error, Result};
use crate::model::{Case, CaseResult, Lang, Mark};

const TR: &str = include_str!("../content/cases/tr.json");
const EN: &str = include_str!("../content/cases/en.json");

/// Bir ölçütten alınabilecek en yüksek puan.
pub const FULL_POINTS: u8 = 4;

/// Gömülü vakaları seçilen dilde yükler. Tek bir hatalı vaka bile varsa hata döner.
pub fn built_in(lang: Lang) -> Result<Vec<Case>> {
    let text = match lang {
        Lang::Tr => TR,
        Lang::En => EN,
    };
    let cases: Vec<Case> = serde_json::from_str(text)?;
    let mut seen = HashSet::new();
    for case in &cases {
        validate(case)?;
        if !seen.insert(&case.id) {
            return Err(invalid(case, "aynı kimlikte başka vaka var"));
        }
    }
    Ok(cases)
}

/// Vakanın eksiksiz olduğunu denetler. Hem hazır hem mentorun yazdığı vakalar buradan geçer.
pub fn validate(case: &Case) -> Result<()> {
    let blank = |text: &String| text.trim().is_empty();

    if blank(&case.id) {
        return Err(invalid(case, "kimlik boş"));
    }
    if [&case.title, &case.situation, &case.question, &case.hint, &case.strong_answer].into_iter().any(blank)
    {
        return Err(invalid(case, "başlık, durum, soru, ipucu ve örnek cevap dolu olmalı"));
    }
    if !(3..=5).contains(&case.constraints.len()) || case.constraints.iter().any(blank) {
        return Err(invalid(case, "3 ile 5 arasında dolu kısıt olmalı"));
    }
    if !(4..=5).contains(&case.rubric.len()) {
        return Err(invalid(case, "rubrikte 4 ya da 5 ölçüt olmalı"));
    }
    if case.rubric.iter().any(|criterion| blank(&criterion.name) || blank(&criterion.expect)) {
        return Err(invalid(case, "her ölçütün adı ve beklentisi dolu olmalı"));
    }
    let mut seen = HashSet::new();
    if !case.rubric.iter().all(|criterion| seen.insert(criterion.name.trim())) {
        return Err(invalid(case, "aynı ölçüt iki kez yazılmış"));
    }
    Ok(())
}

/// Kullanıcının rubriğe bakarak kendine verdiği puanları sonuca çevirir. `points`, rubrikle aynı sıradadır.
pub fn self_graded(case: &Case, job: Option<i64>, points: &[u8], at: i64) -> Result<CaseResult> {
    // `zip` kısa olan listede sessizce durur; eksik puan fark edilmeden kaybolmasın diye önce sayıyoruz.
    if points.len() != case.rubric.len() {
        return Err(invalid(case, "her ölçüte bir puan verilmeli"));
    }
    if points.iter().any(|points| *points > FULL_POINTS) {
        return Err(invalid(case, "puan 0 ile 4 arasında olmalı"));
    }
    let marks = case
        .rubric
        .iter()
        .zip(points)
        .map(|(criterion, points)| Mark {
            name: criterion.name.clone(),
            topic: criterion.topic.clone(),
            points: *points,
            quote: String::new(),
            missing: String::new(),
        })
        .collect();
    Ok(CaseResult { case: case.id.clone(), title: case.title.clone(), job, at, graded_by: None, marks })
}

fn invalid(case: &Case, reason: &str) -> Error {
    Error::InvalidContent { id: case.id.clone(), reason: reason.to_string() }
}
