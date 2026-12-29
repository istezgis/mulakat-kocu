//! Sesli ve görüntülü provanın komutları: dil dosyası, yazıya çevirme, kaydı saklama.
//!
//! Mikrofonu ve kamerayı arayüz açar, iznini işletim sistemi sorar. Buraya biten kaydın
//! baytları gelir; internete çıkan tek komut dosya indirmedir.

use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{PoisonError, mpsc};
use std::time::{Duration, Instant};

use coach_core::model::Lang;
use coach_voice::model::{self, Online, SPECS, Shelf, Shown, Size, Spec};
use coach_voice::speak::{self, Ending, Speaker, Voice};
use coach_voice::{Error, hear};
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, State};

use crate::commands::{CommandResult, Failure, safely};
use crate::work::Work;
use crate::{AppState, data_folder};

/// Tek kayıt için üst sınır: 5 dakikalık 16 kHz ses.
const MAX_SOUND: usize = 5 * 60 * hear::RATE * 2;

/// Bir soru bundan uzun sürmez; sentezleyici takılırsa düğme "Okumayı durdur"da kalmasın.
const MAX_READING: Duration = Duration::from_secs(120);

thread_local! {
    /// Yalnızca ana iş parçacığında dolar.
    static SPEAKER: RefCell<Option<Speaker>> = const { RefCell::new(None) };
}

/// Kaçıncı okuma? Yenisi başlayınca ya da durdurulunca eskisini bekleyen komut döner.
static READING: AtomicU64 = AtomicU64::new(0);

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self { code: error.code(), message: error.to_string() }
    }
}

#[derive(Clone, Serialize)]
struct Progress {
    size: Size,
    have: u64,
}

fn shelf() -> CommandResult<Shelf> {
    Ok(Shelf::new(data_folder().map_err(Error::from)?.join("models")))
}

fn spec(size: Size) -> &'static Spec {
    SPECS.iter().find(|spec| spec.size == size).expect("her boyun bir dosyası var")
}

#[tauri::command(async)]
pub fn voice_files() -> CommandResult<Vec<Shown>> {
    safely(|| Ok(shelf()?.shown()))
}

#[tauri::command(async)]
pub fn download_voice(app: AppHandle, state: State<AppState>, size: Size) -> CommandResult<Vec<Shown>> {
    safely(|| {
        let (shelf, spec) = (shelf()?, spec(size));
        let working = state.works.start(Work::Voice);
        // Her 64 KB'ta değil, yüzde değişince bildir.
        let mut told = u64::MAX;
        shelf.download(spec, &Online::default(), &working.cancel(), &mut |have| {
            let percent = have * 100 / spec.bytes;
            if percent != told {
                told = percent;
                let _ = app.emit("voice", Progress { size, have });
            }
        })?;
        Ok(shelf.shown())
    })
}

#[tauri::command(async)]
pub fn remove_voice(state: State<AppState>, size: Size) -> CommandResult<Vec<Shown>> {
    safely(|| {
        let shelf = shelf()?;
        shelf.remove(spec(size))?;
        *state.voice_checked.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(shelf.shown())
    })
}

/// Gövde ham sestir (16 kHz, tek kanal, 16 bit); dil başlıkta gelir. JSON'a çevirmek sesi üç kat şişirirdi.
#[tauri::command(async)]
pub fn transcribe(state: State<AppState>, request: Request<'_>) -> CommandResult<String> {
    safely(|| {
        let sound = raw(&request)?;
        let lang = if header(&request, "lang") == "en" { Lang::En } else { Lang::Tr };
        let (spec, path) = shelf()?.best().ok_or(Error::Missing)?;
        let working = state.works.start(Work::Hearing);
        // Kilit iş boyunca tutulur: iki kayıt aynı anda çevrilirse bellek ikiye katlanır.
        let mut checked = state.voice_checked.lock().unwrap_or_else(PoisonError::into_inner);
        if *checked != Some(spec.size) {
            model::check(spec, &path, &working.cancel())?;
            *checked = Some(spec.size);
        }
        Ok(hear::transcribe(
            &path,
            &hear::samples(&sound[..sound.len().min(MAX_SOUND)]),
            lang,
            &working.cancel(),
        )?)
    })
}

/// Kullanıcı "Sakla" dedi: görüntü kendi Filmler klasörüne yazılır. Var olan dosyanın üstüne yazılmaz.
#[tauri::command(async)]
pub fn keep_recording(request: Request<'_>) -> CommandResult<String> {
    safely(|| {
        let folder = recordings()?;
        std::fs::create_dir_all(&folder).map_err(Error::from)?;
        let kind = if header(&request, "kind") == "webm" { "webm" } else { "mp4" };
        let name = safe_name(&header(&request, "name"));
        let mut number = 1;
        loop {
            let tail = if number == 1 { String::new() } else { format!(" {number}") };
            let path = folder.join(format!("{name}{tail}.{kind}"));
            match std::fs::File::create_new(&path) {
                Ok(mut file) => {
                    if let Err(error) = file.write_all(raw(&request)?) {
                        // Yarım video oynamaz; az önce kendi açtığımız dosyayı geride bırakma.
                        let _ = std::fs::remove_file(&path);
                        return Err(Error::from(error).into());
                    }
                    return Ok(path.file_name().unwrap_or_default().to_string_lossy().into_owned());
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => number += 1,
                Err(error) => return Err(Error::from(error).into()),
            }
        }
    })
}

/// Klasör sabittir, arayüzden yol alınmaz.
#[tauri::command(async)]
pub fn show_recordings() -> CommandResult<()> {
    safely(|| {
        tauri_plugin_opener::open_path(recordings()?, None::<&str>)
            .map_err(|error| Failure { code: "io", message: error.to_string() })
    })
}

fn recordings() -> CommandResult<PathBuf> {
    let missing = || std::io::Error::other("video klasörü bulunamadı");
    Ok(dirs::video_dir().or_else(dirs::home_dir).ok_or_else(missing).map_err(Error::from)?.join("TUTOD"))
}

/// Dosya adında yalnızca harf, rakam, boşluk, nokta ve tire kalır; başka klasöre çıkılamaz.
fn safe_name(name: &str) -> String {
    let kept: String =
        name.chars().filter(|c| c.is_ascii_alphanumeric() || " .-".contains(*c)).take(60).collect();
    let kept = kept.trim_matches(['.', ' ']);
    if kept.is_empty() { "TUTOD".into() } else { kept.into() }
}

fn raw<'a>(request: &'a Request<'_>) -> CommandResult<&'a [u8]> {
    match request.body() {
        InvokeBody::Raw(bytes) => Ok(bytes),
        InvokeBody::Json(_) => Err(Failure { code: "core", message: "ham veri bekleniyordu".into() }),
    }
}

fn header(request: &Request<'_>, name: &str) -> String {
    request.headers().get(name).and_then(|value| value.to_str().ok()).unwrap_or_default().to_string()
}

#[cfg(test)]
mod tests {
    use super::safe_name;

    #[test]
    fn a_file_name_cannot_leave_its_folder() {
        assert_eq!(safe_name("2026-12-29 14.05 1"), "2026-12-29 14.05 1");
        assert_eq!(safe_name("../../etc/passwd"), "etcpasswd");
        assert_eq!(safe_name("/.."), "TUTOD");
    }
}

/// Bir dilin kurulu sesleri, en doğalı önce. Mac dışında boştur; arayüz tarayıcının sesini kullanır.
#[tauri::command(async)]
pub fn voices(lang: Lang) -> Vec<Voice> {
    speak::of(speak::voices(), lang)
}

/// Metni okur ve okuma bitince döner. `voice` boşsa ya da silinmişse en doğal ses okur.
#[tauri::command(async)]
pub fn speak(app: AppHandle, text: String, lang: Lang, voice: String) -> CommandResult<()> {
    safely(|| {
        let voices = voices(lang);
        let Some(voice) = speak::pick(&voices, &voice).map(|voice| voice.id.clone()) else { return Ok(()) };
        let mine = READING.fetch_add(1, Ordering::SeqCst) + 1;
        on_main(&app, move |speaker| {
            // Sıraya girerken yerine yenisi istendiyse ya da durdurulduysa hiç başlama.
            if READING.load(Ordering::SeqCst) == mine {
                speaker.say(&text, &voice, 1.0);
            }
        });
        let start = Instant::now();
        let mut ending = Ending::new(start);
        while READING.load(Ordering::SeqCst) == mine && start.elapsed() < MAX_READING {
            std::thread::sleep(Duration::from_millis(100));
            let Some(speaking) = on_main(&app, |speaker| speaker.speaking()) else { break };
            if ending.reached(speaking, Instant::now()) {
                break;
            }
        }
        Ok(())
    })
}

#[tauri::command(async)]
pub fn hush(app: AppHandle) {
    READING.fetch_add(1, Ordering::SeqCst);
    on_main(&app, |speaker| speaker.stop());
}

/// İşi ana iş parçacığında yapar ve sonucunu getirir (C#'taki `Dispatcher.Invoke`).
fn on_main<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce(&mut Speaker) -> T + Send + 'static,
) -> Option<T> {
    let (send, receive) = mpsc::channel();
    app.run_on_main_thread(move || {
        let done = SPEAKER.with_borrow_mut(|speaker| work(speaker.get_or_insert_default()));
        let _ = send.send(done);
    })
    .ok()?;
    receive.recv().ok()
}
