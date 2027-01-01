//! Programın giriş noktası.

// Windows'ta yayın sürümü açılırken arkada konsol penceresi belirmesin.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod background;
mod commands;
mod voice;
mod work;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use coach_core::Coach;
use coach_core::model::Lang;
use coach_core::store::Store;
use coach_core::usage::MentorRequest;
use coach_mentor::cli::{self, Cli};
use coach_mentor::connect::Session;

/// Bütün komutların paylaştığı durum. ASP.NET Core'daki singleton servis gibidir.
pub struct AppState {
    /// `Arc`: mentorun sayacı da aynı çekirdeğe yazar.
    coach: Arc<Mutex<Coach>>,
    /// Açılamayan veritabanının yeri. Doluyken `coach` boş ve geçicidir, arayüz yalnızca hatayı gösterir.
    unopened: Mutex<Option<PathBuf>>,
    /// Aynı anda iki soru üretimi çalışmasın.
    writing: AtomicBool,
    works: work::Works,
    /// Bu açılışta bozulmamış olduğu görülen konuşma tanıma dosyası; her cevapta yeniden okunmasın.
    voice_checked: Mutex<Option<coach_voice::model::Size>>,
    /// Süren giriş; kod yapıştırmak ve sayfayı yeniden açmak için.
    connecting: Mutex<Option<Arc<Session>>>,
}

impl AppState {
    /// Çekirdeği tek kişilik kullanıma açar. Kilit, dönen değer kapsamdan çıkınca bırakılır.
    fn coach(&self) -> MutexGuard<'_, Coach> {
        self.coach.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Veritabanı açılışta açılamadıysa yeniden dener. Dosya hiçbir durumda silinmez, sıfırlanmaz.
    fn open_again(&self) -> coach_core::error::Result<()> {
        let mut unopened = self.unopened.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(path) = unopened.as_ref() {
            *self.coach() = open(path)?;
            *unopened = None;
        }
        Ok(())
    }

    /// Seçili mentoru bulur; her isteği `work` adıyla sayıma yazılır.
    fn mentor(&self, preference: &str, work: &'static str) -> coach_mentor::Result<Cli> {
        let cli = cli::choose(preference)?;
        let provider = cli.provider().id();
        let coach = Arc::clone(&self.coach);
        Ok(cli.with_meter(Arc::new(move |tokens, failed| {
            let request =
                MentorRequest { at: now(), provider: provider.into(), work: work.into(), tokens, failed };
            // Sayım yazılamadı diye mentorun hazır yanıtı çöpe gitmesin.
            let _ = coach.lock().unwrap_or_else(PoisonError::into_inner).count_request(&request);
        })))
    }

    fn connecting(&self) -> MutexGuard<'_, Option<Arc<Session>>> {
        self.connecting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

/// Uygulamanın dosyaları. Mac: ~/Library/Application Support, Windows: %APPDATA%.
fn data_folder() -> std::io::Result<PathBuf> {
    let folder = dirs::data_dir()
        .ok_or_else(|| std::io::Error::other("kullanıcı veri klasörü bulunamadı"))?
        .join(coach_core::APP_ID);
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// Kayıtların durduğu dosya.
fn database() -> std::io::Result<PathBuf> {
    Ok(data_folder()?.join("coach.db"))
}

fn open(database: &Path) -> coach_core::error::Result<Coach> {
    let mut coach = Coach::open(database)?;
    let turkish = sys_locale::get_locale().is_some_and(|locale| locale.starts_with("tr"));
    coach.use_system_lang(if turkish { Lang::Tr } else { Lang::En })?;
    Ok(coach)
}

/// `Box<dyn Error>`: hangi türden olursa olsun hata. `main` hata dönerse program 1 koduyla kapanır.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let database = database()?;

    // Claude ya da Codex programı `mcp` argümanıyla başlatırsa pencere açılmaz.
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        return coach_mcp::serve(&database);
    }

    // Hata olursa pencere yine açılır; yoksa kullanıcı uygulamanın neden açılmadığını öğrenemezdi.
    let (coach, unopened) = match open(&database) {
        Ok(coach) => (coach, None),
        Err(_) => (Coach::new(Store::in_memory()?)?, Some(database)),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            coach: Arc::new(Mutex::new(coach)),
            unopened: Mutex::new(unopened),
            writing: AtomicBool::new(false),
            works: work::Works::default(),
            voice_checked: Mutex::new(None),
            connecting: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            commands::overview,
            commands::start_session,
            commands::question_shown,
            commands::answer,
            commands::settings,
            commands::save_settings,
            commands::courses,
            commands::lesson,
            commands::answer_course,
            commands::finish_lesson,
            commands::course_place,
            commands::save_course_place,
            commands::mark_lab,
            commands::career,
            commands::print_certificate,
            commands::mark_project,
            commands::course_exam,
            commands::grade_course_exam,
            commands::read_jobs,
            commands::add_job,
            commands::update_job,
            commands::remove_job,
            commands::attach_document,
            commands::open_document,
            commands::remove_document,
            commands::read_requirements,
            commands::update_requirement,
            commands::remove_requirement,
            commands::company,
            commands::research_company,
            commands::readiness,
            commands::score_board,
            commands::create_exercise,
            commands::remove_topic,
            commands::cases,
            commands::create_case,
            commands::set_topic_level,
            commands::follow_up,
            commands::grade_case,
            commands::save_case_result,
            commands::case_results,
            commands::start_rehearsal,
            commands::answer_rehearsal,
            commands::replace_rehearsal_question,
            commands::follow_up_rehearsal,
            commands::end_rehearsal,
            commands::grade_rehearsal,
            commands::rehearsals,
            commands::remove_rehearsal,
            commands::repeat_rehearsal_question,
            voice::voice_files,
            voice::download_voice,
            voice::remove_voice,
            voice::transcribe,
            voice::natural_voice,
            voice::download_natural,
            voice::remove_natural,
            voice::voices,
            voice::speak,
            voice::hush,
            voice::keep_recording,
            voice::show_recordings,
            commands::cancel,
            commands::install_info,
            commands::connect,
            commands::send_connect_code,
            commands::open_connect_page,
            commands::mentor_account,
            commands::mentor_usage,
            commands::mentor_busy,
            commands::sign_out,
            commands::open_usage_page,
            commands::remove_question,
            commands::mentor_status,
            commands::ask_mentor,
            commands::write_questions,
            commands::refill,
        ])
        .setup(|app| {
            background::start_refill(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_database_is_reported_and_never_replaced() {
        let folder = std::env::temp_dir().join(format!("tutod-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("coach.db");
        let broken = "bu bir veritabanı değil ".repeat(100);
        std::fs::write(&file, &broken).unwrap();
        let state = AppState {
            coach: Arc::new(Mutex::new(Coach::new(Store::in_memory().unwrap()).unwrap())),
            unopened: Mutex::new(Some(file.clone())),
            writing: AtomicBool::new(false),
            voice_checked: Mutex::new(None),
            works: work::Works::default(),
            connecting: Mutex::new(None),
        };
        assert_eq!(state.open_again().unwrap_err().code(), "db_broken");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);

        // Sorun giderilince aynı düğme uygulamayı açar.
        std::fs::remove_file(&file).unwrap();
        state.open_again().unwrap();
        assert!(state.unopened.lock().unwrap().is_none() && file.exists());
        drop(state);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn app_id_matches_the_tauri_config() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], coach_core::APP_ID);
    }
}
