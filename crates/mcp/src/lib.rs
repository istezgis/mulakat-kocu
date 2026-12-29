//! MCP sunucusu.
//!
//! MCP, yapay zekâ uygulamalarının dış araçları çağırmak için kullandığı ortak dildir.
//! Bu sunucu üç araç sunar: durumu oku, çalışma özetini al, soru ekle.
//!
//! Ayrı bir program değildir: uygulama `mcp` argümanıyla açılınca pencere yerine bu çalışır.
//! Claude ya da Codex onu başlatır ve stdin/stdout üzerinden konuşur; ağ bağlantısı açılmaz.
//! Bu yüzden burada `println!` yasaktır: ekrana yazılan her satır protokolü bozar.

use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use coach_core::Coach;
use coach_core::level::Level;
use coach_core::model::{Body, Origin, Question, WrongOption};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{ServerCapabilities, ServerConfig};
use rmcp::schemars::{self, JsonSchema};
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use serde::{Deserialize, Serialize};

pub struct CoachServer {
    /// Araçlar aynı anda çağrılabilir; `Mutex` sıraya sokar (C#'taki `lock`).
    coach: Mutex<Coach>,
}

/// `///` açıklamaları JSON şemasına geçer; model alanı nasıl dolduracağını buradan öğrenir.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct NewQuestion {
    /// Topic id, exactly as returned by get_overview.
    topic: String,
    /// The single idea it tests: two to four lowercase English words joined by hyphens, such as
    /// "cache-stampede". Reuse the label from get_brief when the idea is already there.
    #[serde(default)]
    concept: Option<String>,
    /// The question, about a decision or situation at work.
    q: String,
    /// Optional short code snippet shown under the question.
    #[serde(default)]
    code: Option<String>,
    /// The single correct option.
    answer: String,
    /// Two to four plausible wrong options.
    wrong: Vec<NewWrongOption>,
    /// The reasoning, in two or three short sentences.
    explain: String,
    /// A mentor's remark: what an interviewer listens for, or a memory hook.
    mentor: String,
    /// "easy" (one clear idea), "medium" (a realistic trade-off) or "hard" (interacting constraints or a
    /// subtle failure). Use the topic's `level` from get_overview unless the learner asks otherwise.
    #[serde(default)]
    level: Option<String>,
    /// Your product name, for example "Claude" or "ChatGPT".
    author: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NewWrongOption {
    /// The option text.
    text: String,
    /// One sentence on why it is wrong.
    why: String,
}

#[tool_router]
impl CoachServer {
    pub fn new(coach: Coach) -> Self {
        Self { coach: Mutex::new(coach) }
    }

    #[tool(
        description = "Read the learner's interview preparation status: topics with their score (weakest first, null means not measured yet), questions they were sure about but got wrong, reviews due today, and how ready they are for each job they applied to."
    )]
    fn get_overview(&self) -> Result<String, String> {
        self.with_coach(|coach| to_json(&coach.overview(now()).map_err(text)?))
    }

    #[tool(
        description = "Get what you need to write new quiz questions: the three riskiest topics, the questions that already exist in them, the roles applied for, the learner's profile and the language to write in. Call this before add_question."
    )]
    fn get_brief(&self) -> Result<String, String> {
        self.with_coach(|coach| to_json(&coach.brief(3, now()).map_err(text)?))
    }

    #[tool(
        description = "Add one multiple-choice question to the learner's quiz app. It appears in their next session. Only add a question whose correct answer you have verified and that does not repeat an existing one."
    )]
    fn add_question(&self, Parameters(new): Parameters<NewQuestion>) -> Result<String, String> {
        self.with_coach(|coach| {
            let lang = coach.settings().map_err(text)?.lang;
            // Nanosaniye: art arda eklenen iki soru aynı kimliği almasın.
            let id = format!("mcp-{}", since_epoch().as_nanos());
            let wrong = new.wrong.into_iter().map(|option| WrongOption { t: option.text, why: option.why });
            let question = Question {
                    id: id.clone(),
                    topic: new.topic,
                    q: new.q,
                    code: new.code.filter(|code| !code.trim().is_empty()),
                    body: Body::Choice { answer: new.answer, wrong: wrong.collect() },
                    explain: new.explain,
                    mentor: new.mentor,
                    level: new.level.as_deref().and_then(Level::parse),
                    concept: new.concept.filter(|concept| !concept.trim().is_empty()),
                    successor: None,
                    origin: Some(Origin { author: new.author, lang, source: None, video: None }),
                };
            if coach.has_copy_of(&question) {
                return Err("The learner already has a question almost identical to this one. Write one about a different situation.".into());
            }
            coach.add_question(question).map_err(text)?;
            Ok(format!("Added question {id}."))
        })
    }

    fn with_coach<T>(&self, work: impl FnOnce(&mut Coach) -> T) -> T {
        work(&mut self.coach.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[tool_handler]
impl ServerHandler for CoachServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(
            "Interview preparation coach. Read the overview to see what the learner is weak at, discuss it with them, and add questions when they ask for more practice.",
        )
    }
}

/// Sunucuyu stdin/stdout üzerinde, karşı taraf kapanana kadar çalıştırır.
pub fn serve(database: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let server = CoachServer::new(Coach::open(database)?);
    // Tek iş parçacıklı async çalışma ortamı: aynı anda tek istemci var, fazlası gereksiz.
    tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(async {
        server.serve(rmcp::transport::stdio()).await?.waiting().await?;
        Ok(())
    })
}

fn to_json(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(text)
}

/// Hata, modele metin olarak döner; model böylece girdisini düzeltip yeniden deneyebilir.
fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn since_epoch() -> std::time::Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

fn now() -> i64 {
    since_epoch().as_secs() as i64
}
