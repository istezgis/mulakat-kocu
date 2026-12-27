//! Programın giriş noktası.

// Windows'ta yayın sürümü açılırken arkada konsol penceresi belirmesin.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod background;
mod commands;
mod work;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use coach_core::Coach;
use coach_core::model::Lang;
use coach_mentor::connect::Session;

/// Bütün komutların paylaştığı durum. ASP.NET Core'daki singleton servis gibidir.
pub struct AppState {
    coach: Mutex<Coach>,
    /// Aynı anda iki soru üretimi çalışmasın.
    writing: AtomicBool,
    works: work::Works,
    /// Süren giriş; kod yapıştırmak ve sayfayı yeniden açmak için.
    connecting: Mutex<Option<Arc<Session>>>,
}

impl AppState {
    /// Çekirdeği tek kişilik kullanıma açar. Kilit, dönen değer kapsamdan çıkınca bırakılır.
    fn coach(&self) -> MutexGuard<'_, Coach> {
        self.coach.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn connecting(&self) -> MutexGuard<'_, Option<Arc<Session>>> {
        self.connecting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

/// Kayıtların durduğu dosya. Mac: ~/Library/Application Support, Windows: %APPDATA%.
fn database() -> std::io::Result<PathBuf> {
    let folder = dirs::data_dir()
        .ok_or_else(|| std::io::Error::other("kullanıcı veri klasörü bulunamadı"))?
        .join(coach_core::APP_ID);
    std::fs::create_dir_all(&folder)?;
    Ok(folder.join("coach.db"))
}

/// `Box<dyn Error>`: hangi türden olursa olsun hata. `main` hata dönerse program 1 koduyla kapanır.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let database = database()?;

    // Claude ya da Codex programı `mcp` argümanıyla başlatırsa pencere açılmaz.
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        return coach_mcp::serve(&database);
    }

    let mut coach = Coach::open(&database)?;
    let turkish = sys_locale::get_locale().is_some_and(|locale| locale.starts_with("tr"));
    coach.use_system_lang(if turkish { Lang::Tr } else { Lang::En })?;

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            coach: Mutex::new(coach),
            writing: AtomicBool::new(false),
            works: work::Works::default(),
            connecting: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            commands::overview,
            commands::start_session,
            commands::answer,
            commands::settings,
            commands::save_settings,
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
            commands::readiness,
            commands::score_board,
            commands::create_exercise,
            commands::remove_topic,
            commands::cases,
            commands::create_case,
            commands::follow_up,
            commands::grade_case,
            commands::save_case_result,
            commands::case_results,
            commands::cancel,
            commands::install_info,
            commands::connect,
            commands::send_connect_code,
            commands::open_connect_page,
            commands::remove_question,
            commands::mentor_status,
            commands::ask_mentor,
            commands::write_questions,
            commands::mcp_program,
        ])
        .setup(|app| {
            background::start_daily(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn app_id_matches_the_tauri_config() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], coach_core::APP_ID);
    }
}
