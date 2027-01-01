//! Yazıyı doğal ses modelinin okuyacağı hâle getirir: teknik sözcükler okunuşuyla yazılır, metin
//! modelin sınırına sığan parçalara bölünür.
//!
//! Metin temizliği Supertonic'in örnek kodundan uyarlandı: Copyright (c) 2025 Supertone Inc., MIT
//! (`licenses/supertonic-code-MIT.txt`).

use coach_core::model::Lang;
use unicode_normalization::UnicodeNormalization;

use crate::speak::sentences;

/// Modelin tek seferde okuyabildiği en uzun metin, karakter.
const MOST: usize = 300;

/// Okunuşu yazılışından farklı olanlar. Sıra önemli: "ASP.NET", ".NET"ten önce denenir.
const TR: &[(&str, &str)] = &[
    ("ASP.NET", "ey es pi dat net"),
    (".NET", "dat net"),
    ("C#", "si şarp"),
    ("EF Core", "i ef kor"),
    ("NoSQL", "no es kü el"),
    ("SQL", "es kü el"),
    ("CQRS", "si kü ar es"),
    ("API", "ey pi ay"),
    ("HTTP", "eyç ti ti pi"),
    ("JSON", "ceysın"),
    ("JWT", "cey dabılyu ti"),
    ("CPU", "si pi yu"),
    ("LLM", "el el em"),
    ("LoRA", "lora"),
    ("RAG", "rag"),
    ("OCR", "o si ar"),
    ("GPU", "ci pi yu"),
    ("SDK", "es di key"),
    ("PDF", "pe de fe"),
    ("AUC", "ey yu si"),
    ("SHAP", "şep"),
    ("PSI", "pi es ay"),
    ("token", "tokın"),
    ("Python", "paytın"),
    ("Spark", "spark"),
    ("MCP", "em si pi"),
    ("async", "eysink"),
    ("await", "eveyt"),
    ("thread", "tred"),
    ("deadlock", "dedlok"),
    ("cache", "keş"),
    ("queue", "kyu"),
    ("Docker", "dokır"),
    ("Kubernetes", "kubernetis"),
    ("Rust", "rast"),
];

const EN: &[(&str, &str)] = &[
    ("ASP.NET", "A S P dot net"),
    (".NET", "dot net"),
    ("C#", "C sharp"),
    ("NoSQL", "no sequel"),
    ("SQL", "sequel"),
    ("CQRS", "C Q R S"),
    ("JWT", "J W T"),
    ("async", "ay-sink"),
    ("kubectl", "kube control"),
];

/// Okunacak parçalar, sırayla. İlki üretilir üretilmez çalınır, bu yüzden cümle cümle bölünür.
pub fn pieces(text: &str, lang: Lang) -> Vec<String> {
    let text = pronounced(text, lang);
    sentences(&text).into_iter().flat_map(|sentence| fitted(sentence, MOST)).collect()
}

fn pronounced(text: &str, lang: Lang) -> String {
    let words = match lang {
        Lang::Tr => TR,
        Lang::En => EN,
    };
    let mut text = text.to_string();
    for (written, said) in words {
        text = replace_word(&text, written, said);
    }
    text
}

/// Yalnızca tam sözcüğü değiştirir: "cache" okunur, "cached" olduğu gibi kalır. Kesme işaretinden
/// sonra gelen Türkçe ek korunur ("Kubernetes'te").
fn replace_word(text: &str, word: &str, with: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let same = rest.get(..word.len()).is_some_and(|part| part.eq_ignore_ascii_case(word));
        let starts = !text[..at].ends_with(char::is_alphanumeric);
        if same && starts && !rest[word.len()..].starts_with(char::is_alphanumeric) {
            result.push_str(with);
            at += word.len();
        } else {
            let letter = rest.chars().next().expect("metnin sonuna gelinmedi");
            result.push(letter);
            at += letter.len_utf8();
        }
    }
    result
}

/// Uzun cümleyi önce virgülden, olmazsa boşluktan böler.
fn fitted(sentence: &str, most: usize) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = sentence.trim();
    while let Some((end, _)) = rest.char_indices().nth(most) {
        let head = &rest[..end];
        let cut = head.rfind(", ").map(|at| at + 1).or_else(|| head.rfind(' ')).filter(|at| *at > 0);
        let (piece, left) = rest.split_at(cut.unwrap_or(end));
        found.push(piece.trim().to_string());
        rest = left.trim();
    }
    if !rest.is_empty() {
        found.push(rest.to_string());
    }
    found
}

/// Modelin beklediği yazım: ayrıştırılmış harfler, sade noktalama, dil etiketi.
pub(crate) fn tagged(text: &str, lang: Lang) -> String {
    let mut clean = String::with_capacity(text.len());
    for letter in text.nfkd() {
        match letter {
            '–' | '—' | '‑' => clean.push('-'),
            '“' | '”' => clean.push('"'),
            '‘' | '’' | '´' | '`' => clean.push('\''),
            // `<` ve `>` modelin etiketleridir; "List<T>" etiket sanılmasın.
            '_' | '[' | ']' | '|' | '/' | '#' | '→' | '←' | '<' | '>' | '*' => clean.push(' '),
            '@' => clean.push_str(" at "),
            '\\' | '♥' | '☆' | '♡' | '©' | '\u{2600}'..='\u{27BF}' | '\u{1F000}'..='\u{1FAFF}' => {}
            other => clean.push(other),
        }
    }
    let mut text = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    for mark in [",", ".", "!", "?", ";", ":"] {
        text = text.replace(&format!(" {mark}"), mark);
    }
    if !text.ends_with(['.', '!', '?', ';', ':', ',', '\'', '"', ')', '…']) {
        text.push('.');
    }
    let tag = match lang {
        Lang::Tr => "tr",
        Lang::En => "en",
    };
    format!("<{tag}>{text}</{tag}>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn technical_words_are_written_as_they_are_said() {
        assert_eq!(
            pieces("ASP.NET servisi Kubernetes'te çalışıyor. .NET 8 ve C# ile SQL yazılır mı?", Lang::Tr),
            [
                "ey es pi dat net servisi kubernetis'te çalışıyor.",
                "dat net 8 ve si şarp ile es kü el yazılır mı?"
            ]
        );
        // Sözcüğün içinde geçen değişmez.
        assert_eq!(pieces("MySQL cached asynchronous", Lang::En), ["MySQL cached asynchronous"]);
    }

    #[test]
    fn a_long_sentence_is_cut_at_a_comma_and_loses_nothing() {
        let long = format!("{}, {}", "bir iki üç ".repeat(20).trim(), "dört beş ".repeat(30).trim());
        let parts = pieces(&long, Lang::Tr);
        assert!(parts.len() > 1 && parts.iter().all(|part| part.chars().count() <= MOST));
        assert_eq!(parts.join(" "), long);
        assert!(parts[0].ends_with(','));
        assert_eq!(fitted(&"ş".repeat(7), 3), ["şşş", "şşş", "ş"]);
    }

    #[test]
    fn the_text_is_cleaned_and_tagged() {
        assert_eq!(tagged("List<T> döner — “hızlı” mı", Lang::En), {
            let plain: String = "<en>List T döner - \"hızlı\" mı.</en>".nfkd().collect();
            plain
        });
        assert_eq!(tagged("Neden ?", Lang::Tr), "<tr>Neden?</tr>");
    }
}
