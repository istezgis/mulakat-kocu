//! Arka planda soru üretimi.
//!
//! Mentor dakikalarca çalışabilir. O sırada çekirdeğin kilidini tutmayız; kilit yalnızca
//! başta özeti okurken ve sonda soruları kaydederken alınır. Kullanıcı bu arada quiz çözebilir.

use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use coach_core::view::Brief;
use coach_mentor::account::{Limit, WEEK};
use coach_mentor::links::Online;
use coach_mentor::{cli, questions};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::Failure;
use crate::{AppState, now};

/// Bir parti iki konuya beşer soru, toplam 10 soru.
const TOPICS_PER_BATCH: usize = 2;
/// Havuza bu aralıkla bakılır; bakmak mentora istek göndermez.
const CHECK_EVERY: Duration = Duration::from_secs(30 * 60);
/// Mentorun haftalık hakkının yüzde bu kadarı kalmadan arka planda yazılmaz.
const KEEP_FREE: f64 = 20.0;

/// Arayüze gönderilen durum bildirimi.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
enum Writing {
    Started,
    Done {
        count: usize,
    },
    Failed {
        code: &'static str,
        message: String,
    },
    /// Kendiliğinden başlayan parti soru ekleyemedi. Çalışmayı bölmez, nedeni Ayarlar'da durur.
    Stopped,
}

/// Uygulama açık kaldıkça yeni sorusu azalan konuları doldurur.
pub fn start_refill(app: AppHandle) {
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(5));
        loop {
            if refill_is_allowed(&app.state::<AppState>()) {
                write(&app, true, &[]);
            }
            thread::sleep(CHECK_EVERY);
        }
    });
}

fn refill_is_allowed(state: &AppState) -> bool {
    let (due, preference) = {
        let mut coach = state.coach();
        let preference = coach.settings().map(|settings| settings.mentor).unwrap_or_default();
        (coach.refill_is_due(now()).unwrap_or(false), preference)
    };
    if !due || state.writing.load(Ordering::SeqCst) {
        return false;
    }
    // Mentor bağlı değilse beklenir; kullanıcı gün içinde giriş yapabilir.
    let Ok(mentor) = cli::choose(&preference) else { return false };
    // Kilit bırakıldı: kalan hakkı sormak birkaç saniye sürer.
    let limits = mentor.account().map(|account| account.limits).unwrap_or_default();
    match weekly_left(&limits) {
        Some(left) if left >= KEEP_FREE => true,
        left => {
            let why = if left.is_some() { "limit" } else { "unknown" };
            let _ = state.coach().hold_refill(why);
            false
        }
    }
}

/// Haftalık hakkın kalan yüzdesi. Birden çok haftalık sınır varsa en çok dolanı; hiç yoksa `None`.
fn weekly_left(limits: &[Limit]) -> Option<f64> {
    let weekly = limits.iter().filter(|limit| limit.minutes == Some(WEEK));
    weekly.map(|limit| (100.0 - limit.used_percent).max(0.0)).min_by(f64::total_cmp)
}

/// Bir parti soru ürettirir ve sonucu arayüze bildirir. Zaten çalışıyorsa hiçbir şey yapmaz.
///
/// `topics` boşsa yeni sorusu azalan konular seçilir.
pub fn write(app: &AppHandle, auto: bool, topics: &[String]) {
    let state = app.state::<AppState>();
    // `swap` eski değeri döndürür: okuma ve yazma tek adımda olduğu için iki iş aynı anda giremez.
    if state.writing.swap(true, Ordering::SeqCst) {
        return;
    }
    // Pencere kapanıyorsa bildirim gönderilemez; yapılacak bir şey olmadığı için sonucu yok sayarız.
    let _ = app.emit("writing", Writing::Started);
    let result = match write_batch(&state, auto, topics) {
        Ok(0) | Err(_) if auto => Writing::Stopped,
        Ok(count) => Writing::Done { count },
        Err(error) => Writing::Failed { code: error.code, message: error.message },
    };
    state.writing.store(false, Ordering::SeqCst);
    let _ = app.emit("writing", result);
}

fn write_batch(state: &AppState, auto: bool, topics: &[String]) -> Result<usize, Failure> {
    // Kayıt dosyası açılamadıysa soru yazdırma: kullanım hakkı gider, sorular da kaydedilemez.
    state.open_again()?;
    let (brief, preference, id) = {
        let mut coach = state.coach();
        let mut chosen: Vec<String> = topics.iter().take(TOPICS_PER_BATCH).cloned().collect();
        if chosen.is_empty() {
            chosen = coach.running_low(TOPICS_PER_BATCH, now())?;
        }
        // Hiçbir konu azalmamışsa kullanıcının istediği parti en riskli konulara yazılır.
        let brief = if chosen.is_empty() {
            coach.brief(TOPICS_PER_BATCH, now())?
        } else {
            coach.topic_brief(&chosen, now())?
        };
        (brief, coach.settings()?.mentor, coach.start_writing(auto, now())?)
    }; // Kilit burada bırakılır.

    let mut added = 0;
    let result = fill(state, &brief, &preference, &mut added);
    let error = result.as_ref().err().map(|failure| failure.code);
    state.coach().finish_writing(id, added, error)?;
    // İlk konunun soruları eklendiyse ikincinin hatası onları gizlemesin; hata kaydı Ayarlar'da durur.
    match result {
        Err(failure) if added == 0 => Err(failure),
        _ => Ok(added),
    }
}

/// Konuları tek tek yazdırır ki biri hata verirse ötekinin soruları kaybolmasın.
fn fill(state: &AppState, brief: &Brief, preference: &str, added: &mut usize) -> Result<(), Failure> {
    let mentor = state.mentor(preference, "questions")?;
    for topic in &brief.topics {
        let one = Brief { topics: vec![topic.clone()], ..brief.clone() };
        let written = questions::write(&mentor, &Online::default(), &one, now(), &mut rand::rng())?;
        let mut coach = state.coach();
        for question in written {
            // Mentorun gözünden kaçan yakın kopya burada elenir. Tek hatalı soru partiyi düşürmez.
            if !coach.has_copy_of(&question) && coach.add_question(question).is_ok() {
                *added += 1;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fullest_weekly_limit_decides() {
        let limit = |minutes, used_percent| Limit {
            minutes: Some(minutes),
            model: None,
            used_percent,
            resets_at: None,
            resets_text: None,
        };
        assert_eq!(weekly_left(&[limit(300, 99.0), limit(WEEK, 40.0), limit(WEEK, 85.0)]), Some(15.0));
        assert_eq!(weekly_left(&[limit(WEEK, 130.0)]), Some(0.0));
        // Beş saatlik sınır haftalığın yerini tutmaz: bilinmiyorsa arka planda harcanmaz.
        assert_eq!(weekly_left(&[limit(300, 1.0)]), None);
    }
}
