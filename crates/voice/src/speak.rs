//! Soruyu bilgisayarın kendi sesiyle okur. Metin hiçbir yere gönderilmez.
//!
//! Uygulama penceresinin tarayıcısı da konuşabilir ama Mac'te yalnızca en düşük kaliteli sesleri
//! gösterir. Burada işletim sisteminin sentezleyicisi doğrudan kullanılır, kurulu doğal sesler de
//! gelir. Öteki sistemlerde liste boş döner ve arayüz tarayıcının sesine geçer.

use std::time::{Duration, Instant};

use coach_core::model::Lang;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Voice {
    pub id: String,
    pub name: String,
    /// "tr-TR" gibi.
    pub lang: String,
    /// İşletim sistemi sesi "gelişmiş" ya da "premium" diye mi tanıtıyor?
    pub natural: bool,
    /// Bilinmiyorsa `None`.
    pub female: Option<bool>,
}

/// Bir dilin sesleri, doğal olanlar önce. Aynı sesin iki kalitesi varsa iyisi kalır.
pub fn of(voices: Vec<Voice>, lang: Lang) -> Vec<Voice> {
    let code = match lang {
        Lang::Tr => "tr",
        Lang::En => "en",
    };
    let mut mine: Vec<Voice> = voices
        .into_iter()
        .filter(|voice| voice.lang.split('-').next() == Some(code))
        // Eğlencelik sesler ve eski robot sesler.
        .filter(|voice| {
            !voice.id.starts_with("com.apple.speech.synthesis.voice.")
                && !voice.id.starts_with("com.apple.eloquence.")
        })
        .collect();
    mine.sort_by_key(|voice| !voice.natural);
    let mut seen = std::collections::HashSet::new();
    mine.retain(|voice| seen.insert((voice.name.clone(), voice.lang.clone())));
    mine
}

/// Kullanıcının seçtiği ses; seçmediyse ya da silinmişse listenin başındaki.
pub fn pick<'a>(voices: &'a [Voice], wanted: &str) -> Option<&'a Voice> {
    voices.iter().find(|voice| voice.id == wanted).or_else(|| voices.first())
}

/// Cümleler. Aralarına kısa bir es konur; tek parça okununca durum ile soru birbirine yapışıyor.
pub fn sentences(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    for (at, letter) in text.char_indices() {
        let after = at + letter.len_utf8();
        // ".NET" ve "8.4" içindeki nokta cümle bitirmez: ardından boşluk gelmeli.
        if matches!(letter, '.' | '?' | '!') && text[after..].starts_with(char::is_whitespace) {
            found.push(text[start..after].trim());
            start = after;
        }
    }
    found.push(text[start..].trim());
    found.retain(|sentence| !sentence.is_empty());
    found
}

/// Okumanın bittiğini anlar. Sentezleyici "konuşuyorum" demeye biraz geç başlar; ilk "hayır" bitti
/// sayılırsa düğme okuma sürerken "Yeniden oku"ya dönerdi.
pub struct Ending {
    since: Instant,
    started: bool,
}

impl Ending {
    /// Bu sürede hiç başlamayan okuma başlamayacaktır.
    const START: Duration = Duration::from_secs(2);

    pub fn new(since: Instant) -> Self {
        Self { since, started: false }
    }

    pub fn reached(&mut self, speaking: bool, now: Instant) -> bool {
        self.started |= speaking;
        !speaking && (self.started || now - self.since > Self::START)
    }
}

#[cfg(target_os = "macos")]
mod system {
    use objc2::rc::Retained;
    use objc2_avf_audio::{
        AVSpeechBoundary, AVSpeechSynthesisVoice, AVSpeechSynthesisVoiceGender,
        AVSpeechSynthesisVoiceQuality, AVSpeechSynthesizer, AVSpeechUtterance,
        AVSpeechUtteranceDefaultSpeechRate,
    };
    use objc2_foundation::NSString;

    use super::{Voice, sentences};

    /// Cümle arasındaki es, saniye.
    const PAUSE: f64 = 0.3;

    pub fn voices() -> Vec<Voice> {
        // SAFETY: Apple'ın belgelediği, bağımsız değişken almayan okuma çağrıları.
        unsafe {
            AVSpeechSynthesisVoice::speechVoices()
                .iter()
                .map(|voice| Voice {
                    id: voice.identifier().to_string(),
                    name: voice.name().to_string(),
                    lang: voice.language().to_string(),
                    natural: voice.quality() != AVSpeechSynthesisVoiceQuality::Default,
                    female: match voice.gender() {
                        AVSpeechSynthesisVoiceGender::Female => Some(true),
                        AVSpeechSynthesisVoiceGender::Male => Some(false),
                        _ => None,
                    },
                })
                .collect()
        }
    }

    /// Ana iş parçacığında kurulmalı: sentezleyici haberlerini oranın olay döngüsünden alır, başka yerde
    /// konuşmadan biter. `Send` olmadığı için derleyici de başka parçacığa geçirtmez.
    pub struct Speaker(Retained<AVSpeechSynthesizer>);

    impl Default for Speaker {
        fn default() -> Self {
            // SAFETY: Sıradan nesne oluşturma.
            Self(unsafe { AVSpeechSynthesizer::new() })
        }
    }

    impl Speaker {
        /// `pace`: 1 olağan hız. `volume`: 0 ile 1 arası; testler sessiz okur.
        pub fn say(&mut self, text: &str, voice: &str, pace: f32, volume: f32) {
            self.stop();
            // Durdurulan sentezleyici hemen ardından gelen metni yutabiliyor; yenisi temiz başlar.
            *self = Self::default();
            // SAFETY: Nesneler bu işlev boyunca elimizde; sentezleyici okuyacağını kendisi saklar.
            unsafe {
                let voice = AVSpeechSynthesisVoice::voiceWithIdentifier(&NSString::from_str(voice));
                for sentence in sentences(text) {
                    let words = AVSpeechUtterance::speechUtteranceWithString(&NSString::from_str(sentence));
                    words.setVoice(voice.as_deref());
                    words.setVolume(volume);
                    words.setRate(AVSpeechUtteranceDefaultSpeechRate * pace);
                    words.setPostUtteranceDelay(PAUSE);
                    self.0.speakUtterance(&words);
                }
            }
        }

        pub fn stop(&self) {
            if self.speaking() {
                // SAFETY: Bağımsız değişkeni sabit olan sıradan çağrı.
                unsafe { self.0.stopSpeakingAtBoundary(AVSpeechBoundary::Immediate) };
            }
        }

        pub fn speaking(&self) -> bool {
            // SAFETY: Yalnızca okuma.
            unsafe { self.0.isSpeaking() }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod system {
    use super::Voice;

    pub fn voices() -> Vec<Voice> {
        Vec::new()
    }

    /// Süslü parantezli: Mac'teki gibi `Speaker::default()` ile kurulur, alansız yapı için Clippy bunu reddeder.
    #[derive(Default)]
    pub struct Speaker {}

    impl Speaker {
        pub fn say(&mut self, _text: &str, _voice: &str, _pace: f32, _volume: f32) {}
        pub fn stop(&self) {}
        pub fn speaking(&self) -> bool {
            false
        }
    }
}

pub use system::{Speaker, voices};

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(id: &str, name: &str, lang: &str, natural: bool) -> Voice {
        Voice { id: id.into(), name: name.into(), lang: lang.into(), natural, female: None }
    }

    #[test]
    fn the_most_natural_installed_voice_is_the_default() {
        let all = vec![
            voice("com.apple.voice.compact.tr-TR.Yelda", "Yelda", "tr-TR", false),
            voice("com.apple.voice.super-compact.tr-TR.Yelda", "Yelda", "tr-TR", false),
            voice("n1", "Ses 1", "tr-TR", true),
            voice("n2", "Ses 2", "tr-TR", true),
            voice("com.apple.speech.synthesis.voice.Bells", "Bells", "en-US", false),
            voice("com.apple.eloquence.en-US.Eddy", "Eddy", "en-US", false),
        ];
        let mine = of(all.clone(), Lang::Tr);
        assert_eq!(
            mine.iter().map(|voice| voice.name.as_str()).collect::<Vec<_>>(),
            ["Ses 1", "Ses 2", "Yelda"]
        );
        assert_eq!(pick(&mine, "").unwrap().id, "n1");
        assert_eq!(pick(&mine, "n2").unwrap().id, "n2");
        assert_eq!(pick(&mine, "silinmiş").unwrap().id, "n1");
        assert!(of(all, Lang::En).is_empty());
    }

    #[test]
    fn reading_ends_only_after_it_started_or_never_starts() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let mut ending = Ending::new(start);
        assert!(!ending.reached(false, at(10)), "daha başlamadı");
        assert!(!ending.reached(true, at(200)));
        assert!(ending.reached(false, at(300)));
        assert!(Ending::new(start).reached(false, at(2_100)), "hiç başlamadıysa beklemek biter");
    }

    #[test]
    fn a_pause_comes_only_between_sentences() {
        assert_eq!(
            sentences("Servis .NET 8.4 ile çalışıyor. Bellek artıyor! Ne yaparsınız?"),
            ["Servis .NET 8.4 ile çalışıyor.", "Bellek artıyor!", "Ne yaparsınız?"]
        );
        assert_eq!(sentences("  "), Vec::<&str>::new());
    }
}
