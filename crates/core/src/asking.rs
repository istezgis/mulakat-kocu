//! Prova sorularının sırası ve kural tabanlı eleyici.
//!
//! Mentor soruyu yazar, bu dosya yazılanı denetler. Denetim kural olduğu için token harcamaz ve
//! aynı soruya hep aynı yanıtı verir. Kurallar kullanıcının kötü bulduğu gerçek sorulardan çıktı:
//! tanım soran, tek seferde üç şey soran, her ilana uyan sorular.

use serde::{Deserialize, Serialize};

use crate::keywords::fold;
use crate::model::Lang;
use crate::rehearsal::{Kind, Planned};
use crate::similarity::{COPY, alike};

/// Sorunun görüşmedeki yeri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Beat {
    /// Isınma: işe bağlı, kolay başlanan soru.
    Opening,
    Technical,
    /// Tasarım ya da vaka.
    Design,
    /// Yaşanmış bir olay.
    Behavioural,
    /// Adayın soruları. Metni sabittir, mentora yazdırılmaz.
    Closing,
}

/// Bu kadar soruluk görüşmenin sonunda aday da soru sorar.
const LONG: usize = 6;

/// Görüşmenin akışı: ısınma, derinleşen teknik, tasarım, davranışsal, adayın soruları.
pub fn arc(kind: Kind, count: usize) -> Vec<Beat> {
    use Beat::{Behavioural, Closing, Design, Opening, Technical};
    let closing = usize::from(kind != Kind::Case && count >= LONG);
    let body = count - closing;
    let fill = |list: &[(Beat, usize)]| -> Vec<Beat> {
        list.iter().flat_map(|&(beat, times)| std::iter::repeat_n(beat, times)).collect()
    };
    let mut beats = match kind {
        Kind::Case => fill(&[(Design, body)]),
        Kind::Intro => fill(&[(Opening, 1), (Behavioural, body.saturating_sub(1))]),
        Kind::Technical => fill(&[(Technical, body - body / 3), (Design, body / 3)]),
        Kind::Mixed => {
            // Kısa görüşmede davranışsal soruya yer yoktur; teknik ve tasarım daha çok şey ölçer.
            let behavioural = body / 5;
            let design = (body / 4).max(1);
            let technical = body.saturating_sub(1 + design + behavioural);
            fill(&[(Opening, 1), (Technical, technical), (Design, design), (Behavioural, behavioural)])
        }
    };
    beats.truncate(body);
    beats.extend(std::iter::repeat_n(Closing, closing));
    beats
}

/// Son soru: aday sorar. Değerlendirmede sorularının ne kadar düşünülmüş olduğuna bakılır.
pub fn closing(lang: Lang) -> Planned {
    let (question, looks_for, measures, trap): (_, [&str; 3], _, _) = match lang {
        Lang::Tr => (
            "Bizim sorularımız bitti. Siz bize ne sormak istersiniz?",
            [
                "İşin kendisine dair somut bir soru: ekip, sistem ya da ilk aylar",
                "Cevabı kararını etkileyecek bir soru",
                "Görüşmede konuşulan bir şeye bağlanması",
            ],
            "İşi ne kadar ciddi düşündüğü",
            "Sorusu olmadığını söylemek ya da yalnızca ücret ve izin sormak",
        ),
        Lang::En => (
            "That was all from our side. What would you like to ask us?",
            [
                "A concrete question about the work: the team, the system or the first months",
                "A question whose answer would affect their decision",
                "A link to something discussed in the interview",
            ],
            "How seriously they have thought about the job",
            "Having no questions, or asking only about pay and leave",
        ),
    };
    Planned {
        question: question.into(),
        looks_for: looks_for.map(String::from).to_vec(),
        measures: measures.into(),
        trap: trap.into(),
        beat: Some(Beat::Closing),
        ..Planned::default()
    }
}

/// Sorunun kusuru. Metni mentora yeniden yazdırırken gider, bu yüzden İngilizcedir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flaw {
    Several,
    Definition,
    Long,
    /// Durum anlatmıyor.
    Bare,
    Copy,
}

impl Flaw {
    pub fn reason(self) -> &'static str {
        match self {
            Flaw::Several => "asks more than one thing",
            Flaw::Definition => "asks for a definition or an explanation of a concept",
            Flaw::Long => "too long to follow by ear",
            Flaw::Bare => "describes no concrete situation",
            Flaw::Copy => "too close to another question",
        }
    }
}

/// Dinleyerek anlaşılabilecek en uzun soru, kelime olarak.
pub fn longest(beat: Beat) -> usize {
    match beat {
        Beat::Design => 75,
        Beat::Technical => 50,
        _ => 40,
    }
}

/// Bundan kısa teknik soru bir durum anlatmaya yetmez.
const SITUATION: usize = 14;

/// `others`: aynı plandaki, önceki provalardaki ve yönergedeki örnek sorular.
pub fn flaw(question: &str, beat: Beat, lang: Lang, others: &[&str]) -> Option<Flaw> {
    let words = question.split_whitespace().count();
    let situation = matches!(beat, Beat::Technical | Beat::Design);
    if asks_several(question, lang) {
        Some(Flaw::Several)
    } else if asks_definition(question, lang) {
        Some(Flaw::Definition)
    } else if words > longest(beat) {
        Some(Flaw::Long)
    } else if situation && words < SITUATION {
        Some(Flaw::Bare)
    } else if others.iter().any(|other| alike(question, other) > COPY) {
        Some(Flaw::Copy)
    } else {
        None
    }
}

/// Tek seferde birden çok soru: iki soru işareti ya da bir cümleye bağlanmış iki soru sözü.
pub fn asks_several(question: &str, lang: Lang) -> bool {
    if question.matches('?').count() > 1 {
        return true;
    }
    let Some((before, _)) = question.split_once('?') else { return false };
    // Yalnızca soru cümlesine bakılır; durumu anlatan cümlelerdeki "neden olduğu" soru değildir.
    // ".NET" ya da "8.4" içindeki nokta cümle bitirmez.
    let start = before
        .rmatch_indices(['.', '!', ':', '\n'])
        .find(|(at, mark)| before[at + mark.len()..].chars().next().is_none_or(char::is_whitespace));
    let sentence = fold(&before[start.map_or(0, |(at, _)| at + 1)..]);
    let spaced = sentence.replace([',', ';'], " , ");
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let (asking, joining): (&[&str], &[&str]) = match lang {
        Lang::Tr => (
            &[
                "nasil", "neden", "nicin", "niye", "ne", "neyi", "neye", "neler", "nelere", "nerede",
                "hangi", "hangisi", "kim", "kac",
            ],
            &[",", "ve", "ayrica", "peki", "de", "da", "hem"],
        ),
        Lang::En => (&["how", "why", "what", "which", "who", "where"], &[",", "and", "or", "also", "then"]),
    };
    // "Peki" ve "ayrıca" önceki sorunun üstüne yenisini bindirir; sorunun başındaysa zararsızdır.
    let adds: &[&str] = match lang {
        Lang::Tr => &["ayrica", "peki"],
        Lang::En => &["also"],
    };
    let mut asked = false;
    let mut joined = false;
    for (at, word) in words.iter().enumerate() {
        if at > 0 && adds.contains(word) || at > 0 && words[at - 1] == "bir" && *word == "de" {
            return true;
        }
        if asking.contains(word) {
            if asked && joined {
                return true;
            }
            (asked, joined) = (true, false);
        } else if joining.contains(word) {
            joined = true;
        }
    }
    false
}

/// Birden çok soru sorulmuşsa yalnızca ilki; o da tek başına bir şey sormuyorsa `None`.
pub fn first_question(text: &str, lang: Lang) -> Option<&str> {
    let end = text.find('?')? + 1;
    let first = text[..end].trim();
    (!asks_several(first, lang)).then_some(first)
}

fn asks_definition(question: &str, lang: Lang) -> bool {
    let text = fold(question);
    let short = question.split_whitespace().count() < SITUATION;
    let (always, when_short): (&[&str], &[&str]) = match lang {
        Lang::Tr => (
            &[
                "ne demek",
                "nasil calisir",
                "nasil calistigini",
                "arasindaki fark",
                "farki nedir",
                "farklari",
                "ne ise yarar",
                "tanimla",
                "avantajlari ne",
                "aciklar misin",
            ],
            &["nedir", "nelerdir"],
        ),
        Lang::En => (
            &[
                "difference between",
                "define ",
                "what does it mean",
                "explain the concept",
                "explain how",
                "pros and cons",
                "advantages and disadvantages",
                "what is meant by",
            ],
            &["what is ", "what are ", "how does "],
        ),
    };
    always.iter().any(|sign| text.contains(sign))
        || short && when_short.iter().any(|sign| text.contains(sign))
}

/// Kullanıcının bir soruyu neden kötü bulduğu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    Easy,
    Irrelevant,
    Unclear,
}

impl Why {
    pub fn reason(self) -> &'static str {
        match self {
            Why::Easy => "too easy",
            Why::Irrelevant => "not relevant to the job",
            Why::Unclear => "hard to understand",
        }
    }
}

/// Kullanıcının kötü bulduğu soru; sonraki yönergelere girer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Complaint {
    pub question: String,
    pub why: Why,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(question: &str) -> Option<Flaw> {
        flaw(question, Beat::Technical, Lang::Tr, &[])
    }

    #[test]
    fn the_questions_that_started_this_file_are_rejected() {
        let intro = "Kendinizi kısaca tanıtır mısınız? Şimdiye kadar .NET ile hangi tür projelerde çalıştınız ve bu rol sizi neden cezbediyor?";
        let textbook = "Bir ASP.NET uygulamasında async metodu Task.Result ile çağıran bir kod gördünüz. Bu hangi sorunlara yol açabilir? async/await nasıl çalışır?";
        let double = "Siparişler message broker üzerinden stok servisine gidiyor. Aynı mesaj iki kez teslim edilirse stok iki kez düşebilir. Bunu nasıl engellersiniz, ayrıca mesaj kaybı olmaması için neye dikkat edersiniz?";
        for question in [intro, textbook, double] {
            assert_eq!(found(question), Some(Flaw::Several), "{question}");
        }
    }

    #[test]
    fn one_question_with_a_situation_passes() {
        for question in [
            "Gece 02.00'de ödeme kuyruğu birikti, tüketiciler ayakta ama saniyede üç mesaj işliyor. Loglarda hata yok. İlk on dakikada neye bakarsınız?",
            "Bir .NET 8 servisi her dağıtımdan sonra iki dakika boyunca zaman aşımı veriyor. Trafik kesilemiyor. Dağıtımı nasıl değiştirirsiniz?",
            "Ekip tek veritabanını ikiye ayırmak istiyor, ama raporlar iki tarafı birleştiriyor. Yayın altı hafta sonra. Ayırır mısınız, yoksa ertelemeyi mi savunursunuz?",
            "Gecikmenin neden olduğu iadeler arttı, ekip suçu bankaya atıyor ve elinizde yalnızca loglar var. Hangi kanıtı ararsınız?",
        ] {
            assert_eq!(found(question), None, "{question}");
        }
    }

    #[test]
    fn hidden_second_questions_are_caught_in_both_languages() {
        assert!(asks_several("Kuyruk doldu. Hangi mesajı atarsınız ve neden?", Lang::Tr));
        assert!(asks_several("Kuyruk doldu. Bunu çözersiniz, bir de ekibe anlatır mısınız?", Lang::Tr));
        assert!(asks_several("The queue is full. What do you drop, and why?", Lang::En));
        assert!(!asks_several("The queue is full. What would you drop when the disk runs out?", Lang::En));
        assert!(!asks_several("Zorlandığınız bir yayını anlatın.", Lang::Tr));
    }

    /// İkisi de mentorun gerçek bir denemede yazdığı takip sorusu.
    #[test]
    fn the_first_question_is_kept_when_it_stands_alone() {
        let two = "Tüketici sayısını artırınca aynı mesaj yine hata alırsa ne olur? Arkadaki ödemeler gerçekten ilerler mi?";
        assert_eq!(
            first_question(two, Lang::Tr),
            Some("Tüketici sayısını artırınca aynı mesaj yine hata alırsa ne olur?")
        );
        let glued = "Geri dönüşü neden engelledi, ve parça parça taşısaydınız bunu nasıl değiştirirdi?";
        assert_eq!(first_question(glued, Lang::Tr), None);
        assert_eq!(first_question("Anlatın.", Lang::Tr), None);
    }

    #[test]
    fn definitions_bare_long_and_copied_questions_are_rejected() {
        assert_eq!(found("Dependency injection nedir?"), Some(Flaw::Definition));
        assert_eq!(
            found("IEnumerable ile IQueryable arasındaki fark size göre hangi durumda önem kazanır?"),
            Some(Flaw::Definition)
        );
        assert_eq!(flaw("What is a deadlock?", Beat::Technical, Lang::En, &[]), Some(Flaw::Definition));
        assert_eq!(found("Önbelleği nasıl tasarlarsınız?"), Some(Flaw::Bare));
        assert_eq!(found(&format!("{} ne yaparsınız?", "uzun ".repeat(60))), Some(Flaw::Long));
        let known = "Bir servis her gece aynı saatte yavaşlıyor, veritabanı sakin ve ekip nedenini bilmiyor. İlk neye bakarsınız?";
        assert_eq!(flaw(known, Beat::Technical, Lang::Tr, &[known]), Some(Flaw::Copy));
    }

    #[test]
    fn the_arc_starts_easy_and_ends_with_the_candidate() {
        use Beat::*;
        assert_eq!(arc(Kind::Mixed, 3), [Opening, Technical, Design]);
        assert_eq!(arc(Kind::Mixed, 6), [Opening, Technical, Technical, Design, Behavioural, Closing]);
        assert_eq!(arc(Kind::Technical, 3), [Technical, Technical, Design]);
        for kind in [Kind::Intro, Kind::Technical, Kind::Case, Kind::Mixed] {
            for count in 1..=10 {
                assert_eq!(arc(kind, count).len(), count, "{kind:?} {count}");
            }
        }
    }

    #[test]
    fn the_fixed_closing_passes_the_filter() {
        for lang in [Lang::Tr, Lang::En] {
            assert_eq!(flaw(&closing(lang).question, Beat::Closing, lang, &[]), None);
        }
    }
}
