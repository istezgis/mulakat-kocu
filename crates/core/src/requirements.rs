//! İlandan çıkarılan şartların denetimi.
//!
//! Şartları yapay zekâ çıkarır ve bazen ilanda olmayanı ekler. Her şart ilandan bir cümleye
//! dayanmak zorundadır; cümle belgede yoksa şart da yok sayılır.

use crate::keywords::fold;
use crate::model::{Need, Requirement};

/// Bundan kısa alıntı ("ve", "5") her belgede geçer, hiçbir şeyi kanıtlamaz.
const MIN_QUOTE: usize = 3;

/// Dayanağı belgelerden birinde gerçekten geçen şartları tutar, tekrarları birleştirir.
pub fn keep_quoted(found: Vec<Requirement>, texts: &[String]) -> Vec<Requirement> {
    let texts: Vec<String> = texts.iter().map(|text| plain(text)).collect();
    let mut kept: Vec<Requirement> = Vec::new();
    for mut requirement in found {
        let quote = plain(&requirement.quote);
        // Model alıntıyı tırnağa almış ya da sonuna nokta koymuş olabilir; kelimeler aynıysa sorun değil.
        let quote = quote.trim_matches(|letter: char| " \"'.,;:•*-".contains(letter));
        let long_enough = quote.chars().filter(|letter| letter.is_alphanumeric()).count() >= MIN_QUOTE;
        if requirement.text.trim().is_empty()
            || !long_enough
            || !texts.iter().any(|text| has_words(text, quote))
        {
            continue;
        }
        requirement.years = requirement.years.filter(|years| *years > 0 && has_number(quote, *years));

        let name = plain(&requirement.text);
        match kept.iter_mut().find(|known| plain(&known.text) == name) {
            // Aynı şart bir yerde zorunlu, bir yerde tercihse zorunlu sayılır.
            Some(known) => {
                if requirement.need == Need::Must {
                    known.need = Need::Must;
                }
                known.years = known.years.or(requirement.years);
                known.topic = known.topic.take().or(requirement.topic);
            }
            None => kept.push(requirement),
        }
    }
    kept
}

/// Yalnızca biçim farklarını giderir: büyük/küçük harf, boşluk, satır sonu, tırnak ve tire çeşidi.
fn plain(text: &str) -> String {
    let same: String = fold(text)
        .chars()
        .filter(|letter| !matches!(letter, '\u{ad}' | '\u{200b}' | '\u{feff}'))
        .map(|letter| match letter {
            '‘' | '’' | '‚' | '‛' | '′' | '`' | '´' => '\'',
            '“' | '”' | '„' | '‟' | '″' | '«' | '»' => '"',
            '‐' | '‑' | '‒' | '–' | '—' | '―' | '−' => '-',
            other => other,
        })
        .collect();
    same.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Alıntı tam kelimelerle geçmeli: "5 yıl", "15 yıl" içinde; "Java", "JavaScript" içinde sayılmaz.
fn has_words(text: &str, quote: &str) -> bool {
    text.match_indices(quote).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = text[start + quote.len()..].chars().next();
        let edge = |letter: Option<char>| letter.is_none_or(|letter| !letter.is_alphanumeric());
        edge(before) && edge(after)
    })
}

fn has_number(quote: &str, number: u32) -> bool {
    quote.split(|letter: char| !letter.is_ascii_digit()).any(|part| part.parse() == Ok(number))
}

#[cfg(test)]
mod tests {
    use super::*;

    const POSTING: &str =
        "ARANAN ŞARTLAR\nEn az 15 yıl  deneyim,\nİleri düzey “PostgreSQL” – Redis\nJavaScript bilen";

    fn requirement(text: &str, quote: &str, years: Option<u32>) -> Requirement {
        Requirement {
            id: 0,
            text: text.into(),
            need: Need::Nice,
            years,
            quote: quote.into(),
            topic: None,
            met: None,
        }
    }

    fn keeps(quote: &str) -> bool {
        !keep_quoted(vec![requirement("şart", quote, None)], &["başka belge".into(), POSTING.into()])
            .is_empty()
    }

    #[test]
    fn only_the_form_of_a_quote_may_differ() {
        assert!(keeps("en az 15 yıl deneyim"));
        assert!(keeps("aranan şartlar En az"));
        assert!(keeps("ILERI DÜZEY \"postgresql\" - redis"));
        assert!(keeps("\u{201c}JavaScript bilen.\u{201d}"));

        assert!(!keeps("en az 15 yıl tecrübe"));
        assert!(!keeps("en az deneyim"));
        assert!(!keeps("5 yıl deneyim"), "15 içindeki 5 sayılmaz");
        assert!(!keeps("Java"), "JavaScript içindeki Java sayılmaz");
    }

    #[test]
    fn empty_and_tiny_quotes_prove_nothing() {
        for quote in ["", "  ", "\"\"", "15", "..."] {
            assert!(!keeps(quote), "{quote:?}");
        }
        assert!(keep_quoted(vec![requirement(" ", "JavaScript bilen", None)], &[POSTING.into()]).is_empty());
    }

    #[test]
    fn a_quote_may_not_be_stitched_from_two_documents() {
        let texts = ["C# bilen".to_string(), "Redis bilen".to_string()];
        assert!(keep_quoted(vec![requirement("x", "C# bilen Redis bilen", None)], &texts).is_empty());
    }

    #[test]
    fn years_must_be_written_in_the_quote() {
        let texts = [POSTING.to_string(), "3-5 yıl C#".to_string()];
        let years =
            |quote: &str, years| keep_quoted(vec![requirement("x", quote, Some(years))], &texts)[0].years;
        assert_eq!(years("En az 15 yıl deneyim", 15), Some(15));
        assert_eq!(years("En az 15 yıl deneyim", 5), None);
        assert_eq!(years("3-5 yıl C#", 3), Some(3));
        assert_eq!(years("JavaScript bilen", 2), None);
    }

    #[test]
    fn repeated_requirement_is_merged_and_must_wins() {
        let again = Requirement {
            need: Need::Must,
            topic: Some("frontend".into()),
            ..requirement("JAVASCRIPT  bilgisi", "javascript bilen", None)
        };
        let first = requirement("JavaScript bilgisi", "JavaScript bilen", None);
        let kept = keep_quoted(vec![first, again], &[POSTING.into()]);
        assert_eq!(kept.len(), 1);
        assert_eq!((kept[0].need, kept[0].topic.as_deref()), (Need::Must, Some("frontend")));
    }
}
