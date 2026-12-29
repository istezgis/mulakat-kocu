//! Sesi yazıya çevirir.
//!
//! Motor her cevapta yeniden açılır: yarım saniye sürer, karşılığında cevaplar arasında
//! yarım gigabayttan çok bellek boşuna tutulmaz.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use coach_core::model::Lang;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::{Error, Result};

/// Motorun beklediği ses: saniyede 16 bin örnek, tek kanal.
pub const RATE: usize = 16_000;
/// Ses düzeyi bunun altındaysa konuşma yoktur.
const QUIET: f32 = 0.003;
/// Konuşma, kaydın en sakin anlarından en az bu kadar yüksektir. Klima gibi düz bir uğultu değildir.
const OVER_FLOOR: f32 = 2.5;
/// Bir pencere (50 ms). Kısa bir tıkırtı bütün kaydı "sesli" göstermesin diye pencereler sayılır.
const WINDOW: usize = RATE / 20;
/// Konuşma sayılmak için en az bu kadar sesli pencere (0,3 saniye) gerekir.
const LOUD_WINDOWS: usize = 6;

/// Motor "ıı", "um" gibi sesleri temizlemeye eğilimlidir; örnek metin onları da yazmasını söyler.
fn example(lang: Lang) -> &'static str {
    match lang {
        Lang::Tr => "Iıı, şey, yani ben hani, eee, C# ve SQL Server ile çalıştım.",
        Lang::En => "Um, so, uh, you know, I worked with C# and SQL Server.",
    }
}

/// 16 bit örnekler, küçük bayt önce: arayüz sesi böyle yollar.
pub fn samples(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(2).map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32_768.0).collect()
}

/// Kayıtta konuşma yok mu? Motor sessizlikte ve uğultuda hiç söylenmemiş cümleler yazdığı için
/// (denendi: "İzlediğiniz için teşekkür ederim") buna motordan önce bakılır.
pub fn is_silent(samples: &[f32]) -> bool {
    let mut levels: Vec<f32> = samples
        .chunks(WINDOW)
        .map(|window| (window.iter().map(|sample| sample * sample).sum::<f32>() / window.len() as f32).sqrt())
        .collect();
    levels.sort_by(f32::total_cmp);
    let floor = levels.get(levels.len() / 10).copied().unwrap_or(0.0);
    let loud = QUIET.max(floor * OVER_FLOOR);
    levels.iter().filter(|level| **level > loud).count() < LOUD_WINDOWS
}

pub fn transcribe(model: &Path, samples: &[f32], lang: Lang, cancel: &Arc<AtomicBool>) -> Result<String> {
    if is_silent(samples) {
        return Err(Error::Silent);
    }
    // Motorun kendi günlüğü ekrana yazılmasın.
    whisper_rs::install_logging_hooks();
    let engine = |error: whisper_rs::WhisperError| Error::Engine(error.to_string());
    let context =
        WhisperContext::new_with_params(model, WhisperContextParameters::default()).map_err(engine)?;
    let mut state = context.create_state().map_err(engine)?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some(match lang {
        Lang::Tr => "tr",
        Lang::En => "en",
    }));
    params.set_initial_prompt(example(lang));
    params.set_suppress_blank(true);
    params.set_suppress_nst(true);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_special(false);
    params.set_print_timestamps(false);
    let stop = Arc::clone(cancel);
    // Kutunun türü bilerek açık yazıldı: kütüphane işaretçiyi verilen türe geri çevirir. Düz closure
    // verilseydi tür tutmaz, yanlış bellek okunurdu (whisper-rs 0.16.0, `set_abort_callback_safe`).
    let ask: Box<dyn FnMut() -> bool> = Box::new(move || stop.load(Ordering::SeqCst));
    params.set_abort_callback_safe::<_, Box<dyn FnMut() -> bool>>(ask);
    let result = state.full(params, samples);
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    result.map_err(engine)?;
    let text: String = state.as_iter().map(|segment| segment.to_string()).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() { Err(Error::Silent) } else { Ok(text) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_become_samples() {
        assert_eq!(samples(&[0, 0, 0, 64, 0, 128, 7]), [0.0, 0.5, -1.0]);
    }

    #[test]
    fn a_click_is_not_speech() {
        let mut sound = vec![0.0; RATE * 3];
        assert!(is_silent(&sound) && is_silent(&[]));
        sound[100..180].fill(0.9);
        assert!(is_silent(&sound), "tek tıkırtı konuşma sayılmaz");
        sound[RATE..RATE * 2].iter_mut().enumerate().for_each(|(i, s)| *s = (i as f32 * 0.1).sin() * 0.05);
        assert!(!is_silent(&sound));
        let hum: Vec<f32> = (0..RATE * 3).map(|i| (i as f32 * 0.04).sin() * 0.05).collect();
        assert!(is_silent(&hum), "düz uğultu konuşma değildir");
    }
}
