//! Arka planda soru üretimi.
//!
//! Mentor dakikalarca çalışabilir. O sırada çekirdeğin kilidini tutmayız; kilit yalnızca
//! başta özeti okurken ve sonda soruları kaydederken alınır. Kullanıcı bu arada quiz çözebilir.

use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use coach_core::view::Brief;
use coach_mentor::account::{FIVE_HOURS, Limit, WEEK};
use coach_mentor::cli::{self, Cli};
use coach_mentor::links::Online;
use coach_mentor::questions;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::Failure;
use crate::{AppState, now};

/// Bir parti iki konuya beşer soru, toplam 10 soru.
const TOPICS_PER_BATCH: usize = 2;
/// Havuza bu aralıkla bakılır; bakmak mentora istek göndermez.
const CHECK_EVERY: Duration = Duration::from_secs(30 * 60);
/// Arka planda yazmak için haftalık hakkın en az bu yüzdesi kalmış olmalı.
const KEEP_WEEKLY: f64 = 20.0;
/// Beş saatlik hak için bu eşik daha yüksektir: kullanıcı o an çalışıyor olabilir.
const KEEP_SHORT: f64 = 50.0;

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
    has_room(state, &mentor)
}

/// Kendiliğinden başlayan işe yer var mı? Yoksa nedeni Ayarlar'da gösterilmek üzere yazılır.
/// Kullanıcının kendi başlattığı iş buraya sorulmaz.
fn has_room(state: &AppState, mentor: &Cli) -> bool {
    // Kilit tutulmaz: kalan hakkı sormak birkaç saniye sürer, ama kullanım hakkından düşmez.
    let limits = mentor.account().map(|account| account.limits).unwrap_or_default();
    let Some(why) = why_wait(&limits) else { return true };
    let _ = state.coach().hold_refill(why);
    false
}

/// Arka plan neden beklemeli? `None` ise beklemesi gerekmez.
///
/// Beş saatlik hakkı her hesap bildirmez (Claude çoğu zaman yalnızca haftalığı yazar). O zaman haftalık
/// hakka bakılır; harcamayı çekirdekteki günlük parti sınırı ve partiler arası bekleme tutar.
/// Haftalık da okunamıyorsa beklenir: yanlışlıkla harcamak, bir parti eksik yazmaktan kötüdür.
fn why_wait(limits: &[Limit]) -> Option<&'static str> {
    match (left(limits, WEEK), left(limits, FIVE_HOURS)) {
        (None, _) => Some("unknown"),
        (Some(week), _) if week < KEEP_WEEKLY => Some("limit"),
        (_, Some(short)) if short < KEEP_SHORT => Some("short"),
        _ => None,
    }
}

/// Bu süreli sınırın kalan yüzdesi. Aynı süreli birden çok sınır varsa en çok dolanı; hiç yoksa `None`.
fn left(limits: &[Limit], minutes: i64) -> Option<f64> {
    let same = limits.iter().filter(|limit| limit.minutes == Some(minutes));
    same.map(|limit| (100.0 - limit.used_percent).max(0.0)).min_by(f64::total_cmp)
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
    let result = fill(state, &brief, &preference, auto, &mut added);
    let error = result.as_ref().err().map(|failure| failure.code);
    state.coach().finish_writing(id, added, error)?;
    // İlk konunun soruları eklendiyse ikincinin hatası onları gizlemesin; hata kaydı Ayarlar'da durur.
    match result {
        Err(failure) if added == 0 => Err(failure),
        _ => Ok(added),
    }
}

/// Bir seferde işlenecek en çok token. Bir konu yaklaşık 35 bin tutar; olağan parti iki konudur.
const FILL_BUDGET: i64 = 140_000;

/// Konuları tek tek yazdırır ki biri hata verirse ötekinin soruları kaybolmasın.
///
/// Arka planda her konudan önce kalan hakka yeniden bakılır: kullanıcı bu arada mentoru kullanmış olabilir.
fn fill(
    state: &AppState,
    brief: &Brief,
    preference: &str,
    auto: bool,
    added: &mut usize,
) -> Result<(), Failure> {
    let mentor = state.mentor(preference, "questions")?.with_budget(FILL_BUDGET);
    for (index, topic) in brief.topics.iter().enumerate() {
        // İlk konudan önce `refill_is_allowed` zaten baktı.
        if auto && index > 0 && !has_room(state, &mentor) {
            break;
        }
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

    fn limit(minutes: i64, used_percent: f64) -> Limit {
        Limit { minutes: Some(minutes), model: None, used_percent, resets_at: None, resets_text: None }
    }

    #[test]
    fn background_work_waits_unless_every_known_limit_has_room() {
        let wait = |short, week| why_wait(&[limit(FIVE_HOURS, short), limit(WEEK, week)]);
        assert_eq!(wait(50.0, 80.0), None);
        assert_eq!(wait(51.0, 10.0), Some("short"));
        assert_eq!(wait(130.0, 10.0), Some("short"));
        assert_eq!(wait(10.0, 81.0), Some("limit"));
    }

    #[test]
    fn without_a_five_hour_limit_the_weekly_one_decides_and_without_that_nothing_is_written() {
        assert_eq!(why_wait(&[limit(WEEK, 80.0)]), None);
        assert_eq!(why_wait(&[limit(WEEK, 81.0)]), Some("limit"));
        assert_eq!(why_wait(&[limit(FIVE_HOURS, 1.0)]), Some("unknown"));
        assert_eq!(why_wait(&[]), Some("unknown"));
    }

    #[test]
    fn the_fullest_of_several_limits_decides() {
        let limits = [limit(FIVE_HOURS, 5.0), limit(WEEK, 40.0), limit(WEEK, 85.0)];
        assert_eq!(why_wait(&limits), Some("limit"));
    }
}
