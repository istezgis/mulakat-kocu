//! Arka planda soru üretimi.
//!
//! Mentor dakikalarca çalışabilir. O sırada çekirdeğin kilidini tutmayız; kilit yalnızca
//! başta özeti okurken ve sonda soruları kaydederken alınır. Kullanıcı bu arada quiz çözebilir.

use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use coach_mentor::links::Online;
use coach_mentor::{cli, questions};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::Failure;
use crate::{AppState, now};

const TOPICS_PER_BATCH: usize = 3;

/// Arayüze gönderilen durum bildirimi.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
enum Writing {
    Started,
    Done { count: usize },
    Failed { code: &'static str, message: String },
}

/// Açılıştan kısa süre sonra, günde en çok bir kez soru ürettirir.
pub fn start_daily(app: AppHandle) {
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(5));
        if daily_batch_is_due(&app) {
            write(&app);
        }
    });
}

fn daily_batch_is_due(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let preference = match state.coach().settings() {
        Ok(settings) => settings.mentor,
        Err(_) => return false,
    };
    // Mentor yoksa günlük hakkı harcama; kullanıcı gün içinde giriş yapabilir.
    if cli::choose(&preference).is_err() {
        return false;
    }
    let mut coach = state.coach();
    // Hiç soru çözülmediyse zayıf konu bilinmez; üretmek için erken.
    let started = coach.overview(now()).is_ok_and(|overview| overview.answered > 0);
    started && coach.take_daily_batch(now()).unwrap_or(false)
}

/// Bir parti soru ürettirir ve sonucu arayüze bildirir. Zaten çalışıyorsa hiçbir şey yapmaz.
pub fn write(app: &AppHandle) {
    let state = app.state::<AppState>();
    // `swap` eski değeri döndürür: okuma ve yazma tek adımda olduğu için iki iş aynı anda giremez.
    if state.writing.swap(true, Ordering::SeqCst) {
        return;
    }
    // Pencere kapanıyorsa bildirim gönderilemez; yapılacak bir şey olmadığı için sonucu yok sayarız.
    let _ = app.emit("writing", Writing::Started);
    let result = match write_batch(&state) {
        Ok(count) => Writing::Done { count },
        Err(error) => Writing::Failed { code: error.code, message: error.message },
    };
    state.writing.store(false, Ordering::SeqCst);
    let _ = app.emit("writing", result);
}

fn write_batch(state: &AppState) -> Result<usize, Failure> {
    // Kayıt dosyası açılamadıysa soru yazdırma: kullanım hakkı gider, sorular da kaydedilemez.
    state.open_again()?;
    let (brief, preference) = {
        let mut coach = state.coach();
        let brief = coach.brief(TOPICS_PER_BATCH, now())?;
        (brief, coach.settings()?.mentor)
    }; // Kilit burada bırakılır.

    let mentor = state.mentor(&preference, "questions")?;
    let written = questions::write(&mentor, &Online::default(), &brief, now(), &mut rand::rng())?;

    let mut coach = state.coach();
    // Tek bir hatalı soru bütün partiyi düşürmesin; geçenler sayılır.
    Ok(written.into_iter().filter(|question| coach.add_question(question.clone()).is_ok()).count())
}
