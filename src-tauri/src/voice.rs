//! Sesli ve görüntülü provanın komutları: dil dosyası, yazıya çevirme, kaydı saklama.
//!
//! Mikrofonu ve kamerayı arayüz açar, iznini işletim sistemi sorar. Buraya biten kaydın
//! baytları gelir; internete yalnızca dosya indiren komutlar çıkar.

use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant};

use coach_core::model::Lang;
use coach_core::view::Pace;
use coach_voice::model::{self, Online, SPECS, Shelf, Shown, Size, Spec};
use coach_voice::speak::{self, Ending, Speaker, Voice};
use coach_voice::{Error, hear, natural, script};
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

/// Doğal sesin durumu ve indirmeden önce gösterilen lisansı.
#[derive(Serialize)]
pub struct NaturalVoice {
    /// Bu işlemcide çalışır mı?
    supported: bool,
    #[serde(flatten)]
    files: natural::Shown,
    license: &'static str,
}

/// Bellekteki model; bir süre okunmayınca bırakılır.
static NATURAL: Mutex<Option<natural::Engine>> = Mutex::new(None);
/// Dosyaların özeti bu açılışta denetlendi mi?
static NATURAL_CHECKED: AtomicBool = AtomicBool::new(false);
/// Model bellekte yüzlerce MB tutar; prova bitince boşuna durmasın.
const REST: Duration = Duration::from_secs(5 * 60);

fn natural_shelf() -> CommandResult<natural::Shelf> {
    Ok(natural::Shelf::new(data_folder().map_err(Error::from)?.join("models")))
}

fn natural_now() -> CommandResult<NaturalVoice> {
    let files = natural_shelf()?.shown();
    Ok(NaturalVoice { supported: natural::SUPPORTED, files, license: natural::LICENSE })
}

#[tauri::command(async)]
pub fn natural_voice() -> CommandResult<NaturalVoice> {
    safely(natural_now)
}

#[tauri::command(async)]
pub fn download_natural(app: AppHandle, state: State<AppState>) -> CommandResult<NaturalVoice> {
    safely(|| {
        let shelf = natural_shelf()?;
        let total = shelf.shown().bytes;
        let working = state.works.start(Work::Natural);
        let mut told = u64::MAX;
        let done = shelf.download(&Online::at(natural::HOME), &working.cancel(), &mut |have| {
            let percent = have * 100 / total;
            if percent != told {
                told = percent;
                let _ = app.emit("natural", have);
            }
        });
        match done {
            Err(Error::Broken) => Err(Failure { code: "natural_broken", message: Error::Broken.to_string() }),
            Err(error) => Err(error.into()),
            Ok(()) => natural_now(),
        }
    })
}

#[tauri::command(async)]
pub fn remove_natural() -> CommandResult<NaturalVoice> {
    safely(|| {
        // Okuyorsa sussun, dosyalar serbest kalsın.
        READING.fetch_add(1, Ordering::SeqCst);
        *engine() = None;
        NATURAL_CHECKED.store(false, Ordering::SeqCst);
        natural_shelf()?.remove()?;
        natural_now()
    })
}

fn engine() -> MutexGuard<'static, Option<natural::Engine>> {
    NATURAL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Bir dilin sesleri: indirildiyse doğal ses, sonra sistemin sesleri. Boşsa arayüz tarayıcının sesini kullanır.
#[tauri::command(async)]
pub fn voices(lang: Lang) -> Vec<Voice> {
    let ready = natural::SUPPORTED && natural_shelf().is_ok_and(|shelf| shelf.shown().ready);
    let mut all = if ready { natural::voices(lang) } else { Vec::new() };
    all.extend(speak::of(speak::voices(), lang));
    all
}

/// Metni okur ve okuma bitince döner. `voice` boşsa ya da silinmişse en doğal ses okur.
///
/// Doğal ses çalışmazsa soru sessiz kalmaz, sistemin sesi okur; dönen kod nedenini söyler.
#[tauri::command(async)]
pub fn speak(
    app: AppHandle,
    text: String,
    lang: Lang,
    voice: String,
    pace: Pace,
) -> CommandResult<Option<&'static str>> {
    safely(|| {
        let voices = voices(lang);
        let Some(voice) = speak::pick(&voices, &voice).map(|voice| voice.id.clone()) else {
            return Ok(None);
        };
        let mine = READING.fetch_add(1, Ordering::SeqCst) + 1;
        let go = move || READING.load(Ordering::SeqCst) == mine;
        let Some(style) = natural::style_of(&voice) else {
            read_with_system(&app, text, voice, pace, go);
            return Ok(None);
        };
        on_main(&app, |speaker| speaker.stop());
        let Err(error) = read_naturally(&text, lang, style, pace, &go) else { return Ok(None) };
        eprintln!("doğal ses okuyamadı: {error}");
        let system = speak::of(speak::voices(), lang);
        if let Some(voice) = system.first().filter(|_| go()) {
            read_with_system(&app, text, voice.id.clone(), pace, go);
        }
        Ok(Some(error.code()))
    })
}

fn read_naturally(
    text: &str,
    lang: Lang,
    style: &str,
    pace: Pace,
    go: &dyn Fn() -> bool,
) -> coach_voice::Result<()> {
    // Kilit okuma boyunca tutulur; durdurulan okuma onu hemen bırakır.
    let mut loaded = engine();
    if !go() {
        return Ok(());
    }
    let mut output = natural::Speakers::open(1.0)?;
    if loaded.is_none() {
        let shelf = natural::Shelf::new(data_folder()?.join("models"));
        let never = AtomicBool::new(false);
        if !NATURAL_CHECKED.load(Ordering::SeqCst) {
            shelf.check(&never)?;
            NATURAL_CHECKED.store(true, Ordering::SeqCst);
        }
        *loaded = Some(shelf.engine(&never)?);
    }
    let model = loaded.as_mut().ok_or(Error::Missing)?;
    let mut reader = model.voice(lang, style, pace.factor())?;
    let start = Instant::now();
    let in_time = || go() && start.elapsed() < MAX_READING;
    let result = natural::read(&script::pieces(text, lang), &mut reader, &mut output, &in_time);
    drop(reader);
    drop(loaded);
    let last = READING.load(Ordering::SeqCst);
    std::thread::spawn(move || {
        std::thread::sleep(REST);
        if READING.load(Ordering::SeqCst) == last {
            *engine() = None;
        }
    });
    result
}

fn read_with_system(
    app: &AppHandle,
    text: String,
    voice: String,
    pace: Pace,
    go: impl Fn() -> bool + Copy + Send + 'static,
) {
    on_main(app, move |speaker| {
        // Sıraya girerken yerine yenisi istendiyse ya da durdurulduysa hiç başlama.
        if go() {
            speaker.say(&text, &voice, pace.factor(), 1.0);
        }
    });
    let start = Instant::now();
    let mut ending = Ending::new(start);
    while go() && start.elapsed() < MAX_READING {
        std::thread::sleep(Duration::from_millis(100));
        let Some(speaking) = on_main(app, |speaker| speaker.speaking()) else { break };
        if ending.reached(speaking, Instant::now()) {
            break;
        }
    }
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
