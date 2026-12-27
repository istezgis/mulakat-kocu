//! Arayüzün çağırabildiği komutlar.
//!
//! `#[tauri::command]` olan her fonksiyon JavaScript'ten çağrılabilir; ASP.NET Core'daki
//! controller action'ları gibi düşün. İş kuralı içermezler, yalnızca iletirler.
//! `(async)`: komut arayüz iş parçacığında değil arka planda koşar, pencere donmaz.

use coach_core::model::Answer;
use coach_core::session::Scope;
use coach_core::view::{Feedback, Overview, QuestionView, Settings};
use coach_mentor::cli;
use coach_mentor::links::Online;
use coach_mentor::talk::{self, Reply};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::{AppState, background, now};

/// Arayüze giden hata: çeviriyi seçmek için kod, ayrıntı için metin.
#[derive(Debug, Serialize)]
pub struct Failure {
    code: &'static str,
    message: String,
}

// `From` uygulaması sayesinde `?`, çekirdeğin hatasını kendiliğinden Failure'a çevirir.
impl From<coach_core::error::Error> for Failure {
    fn from(error: coach_core::error::Error) -> Self {
        Self { code: "core", message: error.to_string() }
    }
}

impl From<coach_mentor::Error> for Failure {
    fn from(error: coach_mentor::Error) -> Self {
        Self { code: error.code(), message: error.to_string() }
    }
}

type CommandResult<T> = Result<T, Failure>;

#[tauri::command(async)]
pub fn overview(state: State<AppState>) -> CommandResult<Overview> {
    Ok(state.coach().overview(now())?)
}

#[tauri::command(async)]
pub fn start_session(state: State<AppState>, scope: Scope) -> CommandResult<Vec<QuestionView>> {
    Ok(state.coach().start(&scope, now(), &mut rand::rng())?)
}

#[tauri::command(async)]
pub fn answer(
    state: State<AppState>,
    id: String,
    answer: Answer,
    confident: bool,
) -> CommandResult<Feedback> {
    Ok(state.coach().answer(&id, &answer, confident, now())?)
}

#[tauri::command(async)]
pub fn settings(state: State<AppState>) -> CommandResult<Settings> {
    Ok(state.coach().settings()?)
}

#[tauri::command(async)]
pub fn save_settings(state: State<AppState>, settings: Settings) -> CommandResult<()> {
    Ok(state.coach().save_settings(&settings)?)
}

#[tauri::command(async)]
pub fn import_jobs(state: State<AppState>, json: String) -> CommandResult<usize> {
    Ok(state.coach().import_jobs(&json)?)
}

/// İlan metnini mentora okutur ve işi listeye ekler.
#[tauri::command(async)]
pub fn add_job_from_posting(state: State<AppState>, posting: String) -> CommandResult<()> {
    // Mentor çalışırken kilit tutulmasın diye gereken bilgiler önceden kopyalanır.
    let (preference, bank) = {
        let coach = state.coach();
        (coach.settings()?.mentor, coach.bank().clone())
    };
    let job = talk::read_posting(&cli::choose(&preference)?, &bank, &posting)?;
    Ok(state.coach().add_job(&job)?)
}

#[tauri::command(async)]
pub fn remove_job(state: State<AppState>, company: String, role: String) -> CommandResult<()> {
    Ok(state.coach().remove_job(&company, &role)?)
}

#[tauri::command(async)]
pub fn remove_question(state: State<AppState>, id: String) -> CommandResult<bool> {
    Ok(state.coach().remove_question(&id)?)
}

#[tauri::command(async)]
pub fn mentor_status() -> Vec<cli::Status> {
    cli::statuses()
}

#[tauri::command(async)]
pub fn ask_mentor(state: State<AppState>, id: String, text: String) -> CommandResult<Reply> {
    let (settings, question) = {
        let coach = state.coach();
        let question = coach.bank().question(&id).cloned();
        (coach.settings()?, question.ok_or(coach_core::error::Error::UnknownQuestion(id))?)
    };
    let mentor = cli::choose(&settings.mentor)?;
    Ok(talk::ask(&mentor, &Online::default(), &question, &text, settings.lang)?)
}

/// Üretimi başlatır ve hemen döner; sonuç "writing" olayıyla gelir.
#[tauri::command]
pub fn write_questions(app: AppHandle) {
    std::thread::spawn(move || background::write(&app));
}

/// Claude ya da Codex'e MCP sunucusu olarak tanıtılacak programın yolu.
#[tauri::command]
pub fn mcp_program() -> Option<String> {
    Some(std::env::current_exe().ok()?.to_string_lossy().into_owned())
}
