//! Arayüzün çağırabildiği komutlar.
//!
//! `#[tauri::command]` olan her fonksiyon JavaScript'ten çağrılabilir; ASP.NET Core'daki
//! controller action'ları gibi düşün. İş kuralı içermezler, yalnızca iletirler.
//! `(async)`: komut arayüz iş parçacığında değil arka planda koşar, pencere donmaz.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use coach_core::asking::Why;
use coach_core::career::CareerView;
use coach_core::cases;
use coach_core::companies::CompanyView;
use coach_core::courses::{AskView, ExamResult, LessonView, PathView, Verdict};
use coach_core::documents;
use coach_core::error::Error as CoreError;
use coach_core::level::LevelChoice;
use coach_core::model::{Answer, Case, CaseResult, Job, Requirement};
use coach_core::readiness::JobReadiness;
use coach_core::rehearsal::{RehearsalView, Setup};
use coach_core::score::ScoreBoard;
use coach_core::session::Scope;
use coach_core::speech;
use coach_core::usage::Usage;
use coach_core::view::{Feedback, Overview, QuestionView, Refill, Settings};
use coach_mentor::account::{self, Account};
use coach_mentor::cases::{self as mentor_cases, Turn};
use coach_mentor::cli::{self, Cli, Provider};
use coach_mentor::companies as mentor_companies;
use coach_mentor::connect::{self, How, InstallInfo, Session};
use coach_mentor::links::Online;
use coach_mentor::questions::{self, Wish};
use coach_mentor::rehearsal as mentor_rehearsal;
use coach_mentor::talk::{self, Reply};
use coach_mentor::{Error as MentorError, Model, postings};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::work::{Work, Working};
use crate::{AppState, background, now};

/// Arayüze giden hata: çeviriyi seçmek için kod, ayrıntı için metin.
#[derive(Debug, Serialize)]
pub struct Failure {
    pub code: &'static str,
    pub message: String,
}

// `From` uygulaması sayesinde `?`, çekirdeğin hatasını kendiliğinden Failure'a çevirir.
impl From<CoreError> for Failure {
    fn from(error: CoreError) -> Self {
        Self { code: error.code(), message: error.to_string() }
    }
}

impl From<MentorError> for Failure {
    fn from(error: MentorError) -> Self {
        Self { code: error.code(), message: error.detail() }
    }
}

pub type CommandResult<T> = Result<T, Failure>;

/// Beklenmeyen bir `panic!` olursa arayüze hata döndürür.
///
/// Bu olmasaydı uygulama kapanmazdı ama komutun yanıtı da hiç gelmez, ekran sonsuza kadar
/// "yükleniyor"da kalırdı. ASP.NET Core'daki exception middleware'in işini görür.
pub fn safely<T>(work: impl FnOnce() -> CommandResult<T>) -> CommandResult<T> {
    catch_unwind(AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err(Failure { code: "crashed", message: String::new() }))
}

#[tauri::command(async)]
pub fn overview(state: State<AppState>) -> CommandResult<Overview> {
    safely(|| Ok(state.coach().overview(now())?))
}

#[tauri::command(async)]
pub fn start_session(state: State<AppState>, scope: Scope) -> CommandResult<Vec<QuestionView>> {
    safely(|| Ok(state.coach().start(&scope, now(), &mut rand::rng())?))
}

/// Soru ekrana geldi; yanıtlanmadan bırakılırsa sonraki turda öne geçmez.
#[tauri::command(async)]
pub fn question_shown(state: State<AppState>, id: String) -> CommandResult<()> {
    safely(|| {
        state.coach().mark_shown(&id);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn answer(
    state: State<AppState>,
    id: String,
    answer: Answer,
    confident: bool,
    exercise: Option<i64>,
) -> CommandResult<Feedback> {
    safely(|| Ok(state.coach().answer(&id, &answer, confident, exercise, now())?))
}

#[tauri::command(async)]
pub fn settings(state: State<AppState>) -> CommandResult<Settings> {
    safely(|| {
        // Arayüzün ilk çağrısı budur; veritabanı açılışta açılamadıysa burada yeniden denenir.
        state.open_again().map_err(|error| {
            let mut failure = Failure::from(error);
            // Yedeği geri koyabilmek için dosyanın nerede olduğu bilinmeli.
            if let Some(folder) = dirs::data_dir() {
                failure.message =
                    format!("{} ({}/coach.db)", failure.message, folder.join(coach_core::APP_ID).display());
            }
            failure
        })?;
        Ok(state.coach().settings()?)
    })
}

#[tauri::command(async)]
pub fn save_settings(state: State<AppState>, settings: Settings) -> CommandResult<()> {
    safely(|| Ok(state.coach().save_settings(&settings)?))
}

// ---- Eğitimler ----

#[tauri::command(async)]
pub fn courses(state: State<AppState>) -> CommandResult<Vec<PathView>> {
    safely(|| Ok(state.coach().courses()?))
}

#[tauri::command(async)]
pub fn lesson(state: State<AppState>, id: String) -> CommandResult<LessonView> {
    safely(|| Ok(state.coach().lesson(&id, now(), &mut rand::rng())?))
}

#[tauri::command(async)]
pub fn answer_course(state: State<AppState>, id: String, picked: String) -> CommandResult<Verdict> {
    safely(|| Ok(state.coach().answer_course(&id, &picked, now())?))
}

#[tauri::command(async)]
pub fn finish_lesson(state: State<AppState>, id: String) -> CommandResult<()> {
    safely(|| Ok(state.coach().finish_lesson(&id, now())?))
}

#[tauri::command(async)]
pub fn course_place(state: State<AppState>, id: String) -> CommandResult<Option<String>> {
    safely(|| Ok(state.coach().course_place(&id)?))
}

#[tauri::command(async)]
pub fn save_course_place(state: State<AppState>, id: String, place: String) -> CommandResult<()> {
    safely(|| Ok(state.coach().save_course_place(&id, &place)?))
}

#[tauri::command(async)]
pub fn mark_lab(state: State<AppState>, module: String, done: bool) -> CommandResult<()> {
    safely(|| Ok(state.coach().mark_lab(&module, done, now())?))
}

#[tauri::command(async)]
pub fn career(state: State<AppState>) -> CommandResult<CareerView> {
    safely(|| Ok(state.coach().career()?))
}

/// Sertifikanın yazdırma penceresini açar. Mac sayfa yönünü belgeden okumaz, önce yatay yapılır.
#[tauri::command]
pub fn print_certificate(window: tauri::WebviewWindow) -> CommandResult<()> {
    #[cfg(target_os = "macos")]
    objc2_app_kit::NSPrintInfo::sharedPrintInfo()
        .setOrientation(objc2_app_kit::NSPaperOrientation::Landscape);
    window.print().map_err(|error| Failure { code: "core", message: error.to_string() })
}

#[tauri::command(async)]
pub fn mark_project(state: State<AppState>, id: String, done: bool) -> CommandResult<()> {
    safely(|| Ok(state.coach().mark_project(&id, done, now())?))
}

#[tauri::command(async)]
pub fn course_exam(state: State<AppState>, id: String) -> CommandResult<Vec<AskView>> {
    safely(|| Ok(state.coach().course_exam(&id, &mut rand::rng())?))
}

/// `answers`: soru kimliği ve seçilen şık.
#[tauri::command(async)]
pub fn grade_course_exam(
    state: State<AppState>,
    id: String,
    answers: Vec<(String, String)>,
) -> CommandResult<ExamResult> {
    safely(|| Ok(state.coach().grade_course_exam(&id, &answers, now())?))
}

// ---- İşler ve belgeler ----

/// Arayüzün gönderdiği dosya. Baytlar gövdede, adı ve ek bilgiler başlıklarda gelir.
struct Upload<'a> {
    name: String,
    bytes: &'a [u8],
}

fn header(request: &Request, name: &str) -> CommandResult<String> {
    let value = request.headers().get(name).and_then(|value| value.to_str().ok());
    let value = value.ok_or_else(|| Failure { code: "core", message: format!("eksik başlık: {name}") })?;
    Ok(percent_decode_str(value).decode_utf8_lossy().into_owned())
}

fn upload<'a>(request: &'a Request) -> CommandResult<Upload<'a>> {
    match request.body() {
        InvokeBody::Raw(bytes) => Ok(Upload { name: header(request, "name")?, bytes }),
        InvokeBody::Json(_) => Err(Failure { code: "core", message: "dosya bekleniyordu".into() }),
    }
}

/// Bir belgeden çıkan taslaklar ve konuları kimin bulduğu.
#[derive(Serialize)]
pub struct ReadJobs {
    jobs: Vec<Job>,
    found_by: &'static str,
}

/// Dosyayı okuyup iş taslaklarını döndürür. Hiçbir şey kaydetmez; kullanıcı önce önizler.
#[tauri::command(async)]
pub fn read_jobs(state: State<AppState>, request: Request) -> CommandResult<ReadJobs> {
    safely(|| {
        let Upload { name, bytes } = upload(&request)?;
        if documents::extension(&name) == "json" {
            let jobs = state.coach().parse_jobs(&String::from_utf8_lossy(bytes))?;
            return Ok(ReadJobs { jobs, found_by: "list" });
        }
        let text = documents::text_of(&name, bytes).map_err(CoreError::from)?;
        // Mentor çalışırken kilit tutulmasın diye gereken bilgiler önceden kopyalanır.
        let (preference, bank, draft) = {
            let coach = state.coach();
            (coach.settings()?.mentor, coach.bank().clone(), coach.draft_job(&name, &text))
        };
        let by_words = |job| ReadJobs { jobs: vec![job], found_by: "words" };
        let Ok(mentor) = state.mentor(&preference, Work::Posting.name()) else {
            return Ok(by_words(draft));
        };
        let working = state.works.start(Work::Posting);
        let jobs = postings::read_jobs(&mentor.with_cancel(working.cancel()), &bank, &text)?;
        // Mentor belgede ilan bulamadıysa (örneğin yalnızca notlar varsa) kullanıcı elle doldurabilsin.
        Ok(if jobs.is_empty() { by_words(draft) } else { ReadJobs { jobs, found_by: "mentor" } })
    })
}

#[tauri::command(async)]
pub fn add_job(state: State<AppState>, job: Job) -> CommandResult<i64> {
    safely(|| Ok(state.coach().add_job(&job)?))
}

#[tauri::command(async)]
pub fn update_job(state: State<AppState>, id: i64, job: Job) -> CommandResult<()> {
    safely(|| Ok(state.coach().update_job(id, &job)?))
}

#[tauri::command(async)]
pub fn remove_job(state: State<AppState>, id: i64) -> CommandResult<()> {
    safely(|| Ok(state.coach().remove_job(id)?))
}

#[tauri::command(async)]
pub fn attach_document(state: State<AppState>, request: Request) -> CommandResult<usize> {
    safely(|| {
        let Upload { name, bytes } = upload(&request)?;
        let job = header(&request, "job")?
            .parse()
            .map_err(|_| Failure { code: "core", message: "iş kimliği okunamadı".into() })?;
        Ok(state.coach().attach(job, &name, bytes)?)
    })
}

/// Belgenin bir kopyasını geçici klasöre yazıp bilgisayarın kendi programıyla açar.
#[tauri::command(async)]
pub fn open_document(app: AppHandle, state: State<AppState>, id: i64) -> CommandResult<()> {
    safely(|| {
        let Some(file) = state.coach().file(id)? else {
            return Err(Failure { code: "io", message: "belge bulunamadı".into() });
        };
        // Ad kayıttan gelir; "../" gibi bir parçayla klasörün dışına çıkamasın.
        let name = std::path::Path::new(&file.name).file_name().unwrap_or("belge".as_ref());
        let folder = std::env::temp_dir().join(coach_core::APP_ID).join(id.to_string());
        std::fs::create_dir_all(&folder).map_err(MentorError::from)?;
        let path = folder.join(name);
        std::fs::write(&path, &file.content).map_err(MentorError::from)?;
        app.opener()
            .open_path(path.to_string_lossy(), None::<&str>)
            .map_err(|error| Failure { code: "io", message: error.to_string() })
    })
}

#[tauri::command(async)]
pub fn remove_document(state: State<AppState>, id: i64) -> CommandResult<()> {
    safely(|| Ok(state.coach().remove_document(id)?))
}

// ---- Şartlar ve hazırlık ----

#[tauri::command(async)]
pub fn read_requirements(state: State<AppState>, job: i64) -> CommandResult<()> {
    safely(|| {
        let (settings, bank, texts) = {
            let coach = state.coach();
            (coach.settings()?, coach.bank().clone(), coach.document_texts(job)?)
        };
        if texts.is_empty() {
            return Err(CoreError::Document(documents::Problem::NoText).into());
        }
        let (mentor, _working) = mentor_for(&state, &settings, Work::Requirements)?;
        let found = postings::read_requirements(&mentor, &bank, &texts, settings.lang)?;
        Ok(state.coach().save_requirements(job, &found)?)
    })
}

#[tauri::command(async)]
pub fn update_requirement(state: State<AppState>, requirement: Requirement) -> CommandResult<()> {
    safely(|| Ok(state.coach().update_requirement(&requirement)?))
}

#[tauri::command(async)]
pub fn remove_requirement(state: State<AppState>, id: i64) -> CommandResult<()> {
    safely(|| Ok(state.coach().remove_requirement(id)?))
}

/// İşin şirketi hakkında kayıtlı bilgi. İnternete çıkmaz.
#[tauri::command(async)]
pub fn company(state: State<AppState>, job: i64) -> CommandResult<CompanyView> {
    safely(|| Ok(state.coach().company(job, now())?))
}

/// Şirketi mentora araştırtır ve bulunanı eskisinin yerine kaydeder.
#[tauri::command(async)]
pub fn research_company(state: State<AppState>, job: i64) -> CommandResult<CompanyView> {
    safely(|| {
        let (settings, (name, role)) = {
            let coach = state.coach();
            (coach.settings()?, coach.company_to_find(job)?)
        };
        let (mentor, _working) = mentor_for(&state, &settings, Work::Company)?;
        let found =
            mentor_companies::research(&mentor, &Online::default(), &name, &role, settings.lang, now())?;
        let coach = state.coach();
        coach.save_company(&found)?;
        Ok(coach.company(job, now())?)
    })
}

#[tauri::command(async)]
pub fn readiness(state: State<AppState>) -> CommandResult<Vec<JobReadiness>> {
    safely(|| Ok(state.coach().readiness()?))
}

#[tauri::command(async)]
pub fn score_board(state: State<AppState>) -> CommandResult<ScoreBoard> {
    safely(|| Ok(state.coach().score_board(now())?))
}

// ---- Egzersiz ----

#[derive(Serialize)]
pub struct NewExercise {
    id: i64,
    title: String,
    asked: usize,
    passed: usize,
    source: &'static str,
    /// Hazır sorulardan kurulduysa: istenen seviyede olmayan soru sayısı.
    other_level: usize,
}

/// Yazılan konuya göre egzersiz kurar. Mentor yoksa eşleşen hazır sorular kullanılır.
#[tauri::command(async)]
pub fn create_exercise(
    app: AppHandle,
    state: State<AppState>,
    text: String,
    count: usize,
    level: LevelChoice,
) -> CommandResult<NewExercise> {
    safely(|| {
        // Arayüz 5 ya da 10 gönderir; başka bir sayı gelirse saatlerce soru yazdırmasın.
        let count = count.clamp(1, 10);
        let title: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
        if title.is_empty() {
            return Err(Failure { code: "core", message: "konu boş olamaz".into() });
        }
        let (settings, known) = {
            let coach = state.coach();
            (coach.settings()?, coach.topics_in(&title))
        };
        let (mentor, _working) = match mentor_for(&state, &settings, Work::Exercise) {
            Ok(mentor) => mentor,
            // Eşleşen hazır konu varsa bağlanmak şart değil.
            Err(_) if !known.is_empty() => {
                let mut coach = state.coach();
                let (picked, other_level) =
                    coach.pick_ready(&known, count, level, now(), &mut rand::rng())?;
                let passed = picked.len();
                // Hepsi bugün çözülmüşse boş egzersiz kaydedilmez.
                let id = if passed == 0 { 0 } else { coach.add_exercise(&title, &picked, now())? };
                return Ok(NewExercise { id, title, asked: count, passed, source: "ready", other_level });
            }
            Err(failure) => return Err(failure),
        };

        let (topics, brief) = {
            let mut coach = state.coach();
            let bank = coach.bank();
            let mut topics: Vec<_> = bank.topics.iter().filter(|t| known.contains(&t.id)).cloned().collect();
            if topics.is_empty() {
                topics.push(coach.draft_topic(&title));
            }
            let brief = coach.exercise_brief(&topics, level, now())?;
            (topics, brief)
        };
        let wish = Wish { text: &title, count };
        let on_phase = |phase| {
            let _ = app.emit("exercise", phase);
        };
        let written = questions::write_exercise(
            &mentor,
            &Online::default(),
            &brief,
            &wish,
            now(),
            &mut rand::rng(),
            &on_phase,
        )?;

        let mut coach = state.coach();
        // Yeni konu ancak en az bir sorusu denetimden geçince açılır; haritada boş konu kalmasın.
        let new_topic = topics.iter().find(|topic| written.iter().any(|question| question.topic == topic.id));
        if let Some(topic) = new_topic {
            coach.add_topic(topic)?;
        }
        let mut ids = Vec::new();
        for question in written {
            let id = question.id.clone();
            if !coach.has_copy_of(&question) && coach.add_question(question).is_ok() {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            return Ok(NewExercise {
                id: 0,
                title,
                asked: count,
                passed: 0,
                source: "mentor",
                other_level: 0,
            });
        }
        let id = coach.add_exercise(&title, &ids, now())?;
        Ok(NewExercise { id, title, asked: count, passed: ids.len(), source: "mentor", other_level: 0 })
    })
}

/// Konuya özel seviye; `None` konuyu genel seviyeye döndürür.
#[tauri::command(async)]
pub fn set_topic_level(
    state: State<AppState>,
    topic: String,
    level: Option<LevelChoice>,
) -> CommandResult<()> {
    safely(|| Ok(state.coach().set_topic_level(&topic, level)?))
}

#[tauri::command(async)]
pub fn remove_topic(state: State<AppState>, id: String) -> CommandResult<bool> {
    safely(|| Ok(state.coach().remove_topic(&id)?))
}

// ---- Vakalar ----

#[tauri::command(async)]
pub fn cases(state: State<AppState>, job: Option<i64>) -> CommandResult<Vec<Case>> {
    safely(|| Ok(state.coach().cases(job)?))
}

#[tauri::command(async)]
pub fn create_case(state: State<AppState>, job: i64, level: LevelChoice) -> CommandResult<Case> {
    safely(|| {
        let settings = state.coach().settings()?;
        let (mentor, _working) = mentor_for(&state, &settings, Work::Case)?;
        let brief = state.coach().case_brief(job, level, now())?;
        let case = mentor_cases::write_case(&mentor, &brief, format!("case-{}", now()))?;
        state.coach().add_case(job, &case)?;
        Ok(case)
    })
}

#[tauri::command(async)]
pub fn follow_up(
    state: State<AppState>,
    id: String,
    job: Option<i64>,
    turns: Vec<Turn>,
) -> CommandResult<Option<String>> {
    safely(|| {
        let (settings, case) = {
            let coach = state.coach();
            (coach.settings()?, coach.case(&id, job)?)
        };
        let (mentor, _working) = mentor_for(&state, &settings, Work::Case)?;
        Ok(mentor_cases::follow_up(&mentor, &case, &turns, settings.lang)?)
    })
}

#[tauri::command(async)]
pub fn grade_case(
    state: State<AppState>,
    id: String,
    job: Option<i64>,
    turns: Vec<Turn>,
) -> CommandResult<CaseResult> {
    safely(|| {
        let (settings, case) = {
            let coach = state.coach();
            (coach.settings()?, coach.case(&id, job)?)
        };
        let (mentor, _working) = mentor_for(&state, &settings, Work::Case)?;
        let result = mentor_cases::grade(&mentor, &case, &turns, job, now(), settings.lang)?;
        state.coach().add_case_result(&result)?;
        Ok(result)
    })
}

#[tauri::command(async)]
pub fn save_case_result(
    state: State<AppState>,
    id: String,
    job: Option<i64>,
    points: Vec<u8>,
) -> CommandResult<CaseResult> {
    safely(|| {
        let coach = state.coach();
        let result = cases::self_graded(&coach.case(&id, job)?, job, &points, now())?;
        coach.add_case_result(&result)?;
        Ok(result)
    })
}

#[tauri::command(async)]
pub fn case_results(state: State<AppState>) -> CommandResult<Vec<CaseResult>> {
    safely(|| Ok(state.coach().case_results()?))
}

// ---- Mülakat provası ----

/// Sesli cevap: tanımanın yazdığı, düzeltilmemiş metin ve konuşma süresi.
#[derive(Deserialize)]
pub struct Heard {
    text: String,
    seconds: u32,
}

/// İlanı olan ama şartları hiç çıkarılmamış iş ilk kez çalışılıyorsa şartlar bir kez çıkarılır.
/// Olmazsa prova yine başlar: ilan metni zaten soruları yazan yönergede var.
fn read_missing_requirements(state: &AppState, settings: &Settings, mentor: &dyn Model, job: Option<i64>) {
    let Some(job) = job else { return };
    let (bank, texts) = {
        let coach = state.coach();
        if !coach.needs_requirements(job).unwrap_or(false) {
            return;
        }
        let Ok(texts) = coach.document_texts(job) else { return };
        (coach.bank().clone(), texts)
    };
    if let Ok(found) = postings::read_requirements(mentor, &bank, &texts, settings.lang) {
        let _ = state.coach().save_requirements(job, &found);
    }
}

/// Mentor soruları yazar, prova kaydedilir. Sonraki her adım kayıttan sürer.
#[tauri::command(async)]
pub fn start_rehearsal(state: State<AppState>, setup: Setup) -> CommandResult<RehearsalView> {
    safely(|| {
        let settings = state.coach().settings()?;
        let (mentor, _working) = mentor_for(&state, &settings, Work::Rehearsal)?;
        read_missing_requirements(&state, &settings, &mentor, setup.job);
        let brief = state.coach().rehearsal_brief(setup, now())?;
        let plan = mentor_rehearsal::plan(&mentor, &brief)?;
        Ok(state.coach().start_rehearsal(setup, mentor.name(), plan, now())?.into())
    })
}

/// Ekrandaki soru kötü. Ana sorunun yerine mentor yenisini yazar; takip sorusu yalnızca düşer.
/// Neden kaydedilir ve sonraki provaların yönergesine de girer.
#[tauri::command(async)]
pub fn replace_rehearsal_question(state: State<AppState>, id: i64, why: Why) -> CommandResult<RehearsalView> {
    safely(|| {
        let (settings, brief, old, beat) = {
            let mut coach = state.coach();
            let mut rehearsal = coach.rehearsal(id)?;
            let old = rehearsal.complain(why)?;
            // Mentora ulaşılamazsa da neden kaybolmasın.
            coach.save_rehearsal(&rehearsal)?;
            let Some(old) = old else { return Ok(rehearsal.into()) };
            let beat = rehearsal.beat();
            (coach.settings()?, coach.rehearsal_brief(rehearsal.setup, now())?, old, beat)
        };
        let (mentor, _working) = mentor_for(&state, &settings, Work::Rehearsal)?;
        let new = mentor_rehearsal::another(&mentor, &brief, beat)?;
        // Mentor yazarken kayıt değişmiş olabilir; eldeki kopya değil, güncel olan değiştirilir.
        let coach = state.coach();
        let mut rehearsal = coach.rehearsal(id)?;
        rehearsal.replace(&old, new)?;
        coach.save_rehearsal(&rehearsal)?;
        Ok(rehearsal.into())
    })
}

/// `text` boşsa soru geçilir. `seconds`: soruda geçen süre.
#[tauri::command(async)]
pub fn answer_rehearsal(
    state: State<AppState>,
    id: i64,
    text: String,
    seconds: u32,
    heard: Option<Heard>,
) -> CommandResult<RehearsalView> {
    safely(|| {
        let coach = state.coach();
        let mut rehearsal = coach.rehearsal(id)?;
        let measured = heard.map(|heard| speech::measure(&heard.text, heard.seconds, rehearsal.setup.lang));
        rehearsal.answer(&text, seconds, measured)?;
        coach.save_rehearsal(&rehearsal)?;
        Ok(rehearsal.into())
    })
}

/// Son cevaba takip sorusu gerekiyor mu? `skip`: mentora sorulmadan sürülür.
#[tauri::command(async)]
pub fn follow_up_rehearsal(state: State<AppState>, id: i64, skip: bool) -> CommandResult<RehearsalView> {
    safely(|| {
        let (settings, mut rehearsal) = {
            let coach = state.coach();
            (coach.settings()?, coach.rehearsal(id)?)
        };
        let asked = if skip {
            None
        } else {
            let (mentor, _working) = mentor_for(&state, &settings, Work::Rehearsal)?;
            mentor_rehearsal::follow_up(&mentor, &rehearsal)?
        };
        rehearsal.follow_up(asked)?;
        state.coach().save_rehearsal(&rehearsal)?;
        Ok(rehearsal.into())
    })
}

#[tauri::command(async)]
pub fn end_rehearsal(state: State<AppState>, id: i64) -> CommandResult<RehearsalView> {
    safely(|| {
        let coach = state.coach();
        let mut rehearsal = coach.rehearsal(id)?;
        rehearsal.end();
        coach.save_rehearsal(&rehearsal)?;
        Ok(rehearsal.into())
    })
}

#[tauri::command(async)]
pub fn grade_rehearsal(state: State<AppState>, id: i64) -> CommandResult<RehearsalView> {
    safely(|| {
        let (settings, mut rehearsal) = {
            let coach = state.coach();
            (coach.settings()?, coach.rehearsal(id)?)
        };
        let (mentor, _working) = mentor_for(&state, &settings, Work::Rehearsal)?;
        rehearsal.report = Some(mentor_rehearsal::report(&mentor, &rehearsal, now())?);
        state.coach().save_rehearsal(&rehearsal)?;
        Ok(rehearsal.into())
    })
}

#[tauri::command(async)]
pub fn rehearsals(state: State<AppState>) -> CommandResult<Vec<RehearsalView>> {
    safely(|| Ok(state.coach().rehearsals()?.into_iter().map(RehearsalView::from).collect()))
}

#[tauri::command(async)]
pub fn remove_rehearsal(state: State<AppState>, id: i64) -> CommandResult<()> {
    safely(|| Ok(state.coach().remove_rehearsal(id)?))
}

#[tauri::command(async)]
pub fn repeat_rehearsal_question(
    state: State<AppState>,
    id: i64,
    question: usize,
) -> CommandResult<RehearsalView> {
    safely(|| Ok(state.coach().repeat_later(id, question, now())?.into()))
}

#[tauri::command(async)]
pub fn remove_question(state: State<AppState>, id: String) -> CommandResult<bool> {
    safely(|| Ok(state.coach().remove_question(&id)?))
}

#[tauri::command(async)]
pub fn mentor_status() -> Vec<cli::Status> {
    cli::statuses()
}

#[tauri::command(async)]
pub fn ask_mentor(state: State<AppState>, id: String, text: String) -> CommandResult<Reply> {
    safely(|| {
        let (settings, question) = {
            let coach = state.coach();
            let question = coach.bank().question(&id).cloned();
            (coach.settings()?, question.ok_or(CoreError::UnknownQuestion(id))?)
        };
        let (mentor, _working) = mentor_for(&state, &settings, Work::Talk)?;
        Ok(talk::ask(&mentor, &Online::default(), &question, &text, settings.lang)?)
    })
}

/// Seçili mentoru bulur ve işi iptal edilebilir yapar. Dönen `Working` yaşadıkça iş kayıtlıdır.
fn mentor_for<'a>(state: &'a AppState, settings: &Settings, work: Work) -> CommandResult<(Cli, Working<'a>)> {
    let mentor = state.mentor(&settings.mentor, work.name())?.with_budget(work.budget());
    let working = state.works.start(work);
    Ok((mentor.with_cancel(working.cancel()), working))
}

#[tauri::command]
pub fn cancel(state: State<AppState>, work: Work) {
    state.works.cancel(work);
}

// ---- Bağlanma ----

#[tauri::command(async)]
pub fn install_info(provider: Provider) -> InstallInfo {
    connect::install_info(provider)
}

/// Resmî programın kendi girişini arka planda yürütür. Onay kullanıcının tarayıcısında verilir;
/// uygulama parola ya da oturum bilgisi görmez.
#[tauri::command(async)]
pub fn connect(
    app: AppHandle,
    state: State<AppState>,
    provider: Provider,
    how: How,
) -> CommandResult<cli::Status> {
    safely(|| {
        let session = Arc::new(Session::new());
        let _working = state.works.start_with(Work::Connect, session.cancel_token());
        *state.connecting() = Some(Arc::clone(&session));
        let result = connect::connect(provider, how, &session, &|step| {
            let _ = app.emit("connect", step);
        });
        *state.connecting() = None;
        Ok(result?)
    })
}

#[tauri::command]
pub fn send_connect_code(state: State<AppState>, code: String) {
    if let Some(session) = state.connecting().as_ref() {
        session.send_code(code);
    }
}

/// Tarayıcı kendiliğinden açılmadıysa giriş sayfasını açar.
#[tauri::command(async)]
pub fn open_connect_page(app: AppHandle, state: State<AppState>) -> CommandResult<()> {
    safely(|| {
        let page = state.connecting().as_ref().and_then(|session| session.page());
        let Some(page) = page else {
            return Err(Failure { code: "connect_failed", message: String::new() });
        };
        // Ayrıntı yazılmaz: adres oturuma özel bilgi taşır.
        app.opener()
            .open_url(page, None::<&str>)
            .map_err(|_| Failure { code: "connect_failed", message: String::new() })
    })
}

// ---- Hesap ve kullanım ----

/// Bağlı hesap ve kalan kullanım. E-posta yalnızca ekrana gider, hiçbir yere yazılmaz.
#[tauri::command(async)]
pub fn mentor_account(provider: Provider) -> CommandResult<Account> {
    safely(|| Ok(account::account(provider)?))
}

/// `today` ve `week`: dönemlerin başladığı an. Saat dilimini arayüz bilir.
#[tauri::command(async)]
pub fn mentor_usage(state: State<AppState>, today: i64, week: i64) -> CommandResult<Usage> {
    safely(|| Ok(state.coach().usage(today, week)?))
}

/// Çıkıştan önce sorulur: yarım kalacak bir iş var mı?
#[tauri::command]
pub fn mentor_busy(state: State<AppState>) -> bool {
    state.writing.load(Ordering::SeqCst) || state.works.any()
}

#[tauri::command(async)]
pub fn sign_out(state: State<AppState>, provider: Provider) -> CommandResult<cli::Status> {
    safely(|| {
        state.works.cancel_all();
        Ok(connect::sign_out(provider)?)
    })
}

/// Sağlayıcının kendi kullanım sayfası. Adresler sabittir, arayüzden adres alınmaz.
#[tauri::command(async)]
pub fn open_usage_page(app: AppHandle, provider: Provider) -> CommandResult<()> {
    safely(|| {
        let page = match provider {
            Provider::Claude => "https://claude.ai/settings/usage",
            Provider::Chatgpt => "https://chatgpt.com/codex/settings/usage",
        };
        app.opener()
            .open_url(page, None::<&str>)
            .map_err(|error| Failure { code: "io", message: error.to_string() })
    })
}

/// Üretimi başlatır ve hemen döner; sonuç "writing" olayıyla gelir. `topics` boşsa konuları çekirdek seçer.
#[tauri::command]
pub fn write_questions(app: AppHandle, topics: Vec<String>) {
    std::thread::spawn(move || background::write(&app, false, &topics));
}

/// Arka planda soru yazmanın bugünkü durumu.
#[tauri::command(async)]
pub fn refill(state: State<AppState>) -> CommandResult<Refill> {
    safely(|| Ok(state.coach().refill(now())?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_becomes_an_error_instead_of_silence() {
        let failure = safely::<()>(|| panic!("beklenmeyen")).unwrap_err();
        assert_eq!((failure.code, failure.message.as_str()), ("crashed", ""));
        assert_eq!(safely(|| Ok(1)).unwrap(), 1);
    }
}
