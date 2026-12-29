//! Sesli cevabın ölçüleri: süre, dakikadaki kelime ve dolgu olabilecek sözler.
//!
//! Hepsi bu bilgisayarda, yazıya dökülmüş metinden hesaplanır. Ses tonu, telaffuz ya da duygu
//! ölçülmez; o konuda söyleyecek güvenilir bir şeyimiz yok.

use serde::{Deserialize, Serialize};

use crate::keywords::{count, fold};
use crate::model::Lang;

/// Bundan kısa konuşmada hız ölçülmez: iki kelimelik cevap "dakikada 200 kelime" çıkardı.
const MIN_SECONDS: u32 = 10;

/// Dolgu *olabilecek* sözler: "yani" bazen yerindedir. Ekran bunu kesin hata gibi yazmaz.
const FILLERS_TR: &[&str] = &["şey", "yani", "hani", "işte", "falan", "filan", "nasıl desem"];
const FILLERS_EN: &[&str] = &["you know", "i mean", "kind of", "sort of", "basically", "actually"];

/// Uzatılmış bir ses ve onu tanıyan koşul.
type Sound = (&'static str, fn(&str) -> bool);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Speech {
    pub seconds: u32,
    pub words: usize,
    /// Dakikadaki kelime; konuşma çok kısaysa `None`.
    pub per_minute: Option<u32>,
    /// Çok geçen önce.
    pub fillers: Vec<Filler>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filler {
    pub word: String,
    pub times: usize,
}

/// `heard`: konuşma tanımanın yazdığı metin. Kullanıcı sonradan düzeltse de ölçü söylediğinden alınır.
pub fn measure(heard: &str, seconds: u32, lang: Lang) -> Speech {
    let folded = fold(heard);
    let tokens = || folded.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty());
    let words = heard.split_whitespace().filter(|word| word.chars().any(char::is_alphanumeric)).count();
    let (listed, sounds): (_, &[Sound]) = match lang {
        Lang::Tr => (FILLERS_TR, &[("eee", |w| drawn(w, "e", "")), ("ııı", |w| drawn(w, "i", ""))]),
        Lang::En => (FILLERS_EN, &[("um", |w| drawn(w, "u", "m")), ("uh", |w| drawn(w, "u", "h"))]),
    };
    let mut fillers: Vec<Filler> = listed
        .iter()
        .map(|word| Filler { word: word.to_string(), times: count(&folded, &fold(word)) })
        .chain(sounds.iter().map(|(name, fits)| Filler {
            word: name.to_string(),
            times: tokens().filter(|word| fits(word)).count(),
        }))
        .filter(|filler| filler.times > 0)
        .collect();
    fillers.sort_by_key(|filler| std::cmp::Reverse(filler.times));
    Speech {
        seconds,
        words,
        per_minute: (seconds >= MIN_SECONDS).then(|| (words as u32 * 60).div_ceil(seconds)),
        fillers,
    }
}

/// "eee", "ııııı", "ummm" gibi uzatılmış sesler. Tek harflik "e" bir söz olabilir, sayılmaz.
fn drawn(word: &str, first: &str, last: &str) -> bool {
    let rest = word.trim_start_matches(first);
    let end = rest.trim_start_matches(last);
    word.chars().count() >= 2
        && rest.len() < word.len()
        && end.is_empty()
        && (last.is_empty() || !rest.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(speech: &Speech) -> Vec<(&str, usize)> {
        speech.fillers.iter().map(|filler| (filler.word.as_str(), filler.times)).collect()
    }

    #[test]
    fn turkish_fillers_are_counted_as_whole_words() {
        let speech = measure("Eee, şey, yani ŞEY yaptık. Iıı işteş fiil, e tabii.", 30, Lang::Tr);
        assert_eq!(found(&speech), [("şey", 2), ("yani", 1), ("eee", 1), ("ııı", 1)]);
        assert_eq!((speech.words, speech.per_minute), (10, Some(20)));
    }

    #[test]
    fn english_sounds_and_phrases_are_counted() {
        let speech = measure("Um, you know, ummm, I mean the number. Uh.", 9, Lang::En);
        assert_eq!(found(&speech), [("um", 2), ("you know", 1), ("i mean", 1), ("uh", 1)]);
        assert_eq!(speech.per_minute, None, "çok kısa konuşmada hız söylenmez");
    }

    #[test]
    fn silence_is_not_an_error() {
        assert_eq!(
            measure(" ... ", 0, Lang::Tr),
            Speech { seconds: 0, words: 0, per_minute: None, fillers: vec![] }
        );
    }
}
