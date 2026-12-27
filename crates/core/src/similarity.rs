//! İki soru metni birbirine ne kadar benziyor?
//!
//! Kelimeler değil, üç harflik parçalar karşılaştırılır: Türkçe ekler ("siparişin", "siparişe")
//! aynı kelimeyi farklı gösterdiği için kelime saymak kopyayı kaçırırdı.
//!
//! Bu yalnızca kelimesi kelimesine yakın kopyaları yakalar. Aynı durumu bambaşka kelimelerle soran
//! soruyu, yazılanları denetleyen mentor ayıklar (`coach_mentor::questions`).

use std::collections::HashSet;

use crate::keywords::fold;

/// Bundan benzer iki soru aynı sayılır. 108 hazır soruda ve yazdırılmış sorularda ölçüldü: aynı konunun
/// farklı soruları en çok 0,4; aynı sorunun başka kelimelerle yazılmışı 0,57 ve üstü çıkıyor.
pub const COPY: f64 = 0.5;

/// 0: ortak parça yok, 1: aynı metin (Dice katsayısı).
pub fn alike(a: &str, b: &str) -> f64 {
    let (a, b) = (pieces(a), pieces(b));
    let total = a.len() + b.len();
    if total == 0 { 0.0 } else { 2.0 * a.intersection(&b).count() as f64 / total as f64 }
}

fn pieces(text: &str) -> HashSet<[char; 3]> {
    let folded = fold(text);
    let words: Vec<&str> =
        folded.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let letters: Vec<char> = format!(" {} ", words.join(" ")).chars().collect();
    letters.windows(3).map(|three| [three[0], three[1], three[2]]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Bank;
    use crate::model::Lang;

    #[test]
    fn a_reworded_question_is_a_copy_and_a_new_angle_is_not() {
        let known = "Kafka'da aynı siparişin olaylarının sırayla işlenmesini nasıl sağlarsın?";
        assert!(
            alike(known, "KAFKA'DA AYNI SİPARİŞİN OLAYLARININ SIRAYLA İŞLENMESİNİ NASIL SAĞLARSIN") > 0.95
        );
        assert!(alike(known, "Kafka kullanırken bir siparişin olaylarının sırasını nasıl korursun?") > COPY);
        assert!(alike(known, "Kafka'da consumer sayısı partition sayısını aşarsa ne olur?") < COPY);
        assert_eq!(alike("", "?!"), 0.0);
    }

    #[test]
    fn no_two_built_in_questions_of_a_topic_look_like_copies() {
        for lang in [Lang::Tr, Lang::En] {
            let questions = Bank::embedded(lang).unwrap().questions;
            for (index, a) in questions.iter().enumerate() {
                for b in questions[index + 1..].iter().filter(|b| b.topic == a.topic) {
                    assert!(alike(&a.q, &b.q) < COPY, "{} ve {}", a.id, b.id);
                }
            }
        }
    }
}
