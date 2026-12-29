//! Claude Code ve Codex programlarını bulur, oturumlarını sorar ve çalıştırır.
//!
//! Uygulama hiçbir parola, anahtar ya da oturum bilgisi görmez. Programı, kullanıcının terminalde
//! yazacağı gibi çağırır; hangi hesabın kullanılacağına o programın kendisi karar verir.

use std::env;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use coach_core::usage::Tokens;

use crate::task::Size;
use crate::{Cancel, Error, Model, Result, Task, Web, trouble};

const STATUS_TIMEOUT: Duration = Duration::from_secs(20);
/// Program kapandıktan sonra borusunda kalan son çıktıyı bekleme süresi.
const LAST_OUTPUT: Duration = Duration::from_secs(2);
/// Bağlantı hatasında bir kez daha denenir; öncesinde bu kadar beklenir.
const RETRY_AFTER: Duration = Duration::from_secs(2);
/// Programların kendi yönergesinin yerine geçer. Onlarınki kod yazmak içindir ve her adımda yeniden
/// gider: Codex'in sabit metni 30 bin harften 5 bine iner.
const INSTRUCTIONS: &str = "You do one job for an interview preparation app. Follow the request and \
reply with only the JSON it asks for. Use only the tools the request needs, and stop as soon as you can answer.";
/// Codex'in bu işte kullanılmayan bölümleri. Bilinmeyen `-c` anahtarını eski sürümler yok sayar.
const CODEX_OFF: [&str; 12] = [
    "features.shell_tool=false",
    "features.apps=false",
    "features.plugins=false",
    "features.goals=false",
    "features.multi_agent=false",
    "features.image_generation=false",
    "features.tool_suggest=false",
    "features.view_image=false",
    "features.model_catalog_in_context=false",
    "agents.enabled=false",
    "skills.include_instructions=false",
    "project_doc_max_bytes=0",
];
/// Codex'in son yanıtını yazdığı dosya; geçici klasördedir.
const CODEX_REPLY: &str = "reply.json";
/// Kullanıcının config.toml'u okunmaz: orada kalmış eski bir model adı her isteği düşürüyordu.
/// Modeli Codex kendisi seçer; giriş bundan etkilenmez.
const OWN_DEFAULTS: &str = "--ignore-user-config";
/// Codex'te takma ad yok. Ad bu hesapta geçmezse istek adsız yinelenir, Codex kendisi seçer.
const CODEX_USUAL: &str = r#"model="gpt-6.2-sol""#;
const CODEX_SMALL: &str = r#"model="gpt-6-luna""#;
/// Codex olup biteni satır satır JSON yazar; token sayısı da oradadır.
const EVENTS: &str = "--json";
/// Süreç bekleyen döngülerin iki bakış arasındaki molası.
pub(crate) const TICK: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Claude,
    Chatgpt,
}

impl Provider {
    /// Kullanıcı seçmediyse denenecek sıra.
    pub const ALL: [Provider; 2] = [Provider::Claude, Provider::Chatgpt];

    fn program(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Chatgpt => "codex",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Chatgpt => "chatgpt",
        }
    }
}

/// Ayarlar ekranında gösterilen durum.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status {
    pub provider: Provider,
    pub installed: bool,
    pub signed_in: bool,
    /// Programın bildirdiği oturum türü. Abonelik mi, ücretli API anahtarı mı olduğu
    /// buradan görülür; faturası farklı olduğu için kullanıcıdan saklanmaz.
    pub method: Option<String>,
}

/// Biten her istekten sonra çağrılır: programın bildirdiği token sayısı ve istek başarısız mı?
/// C#'taki `Action<Tokens?, bool>`; `Arc` olduğu için `Cli` kopyalanınca o da paylaşılır.
pub type Meter = Arc<dyn Fn(Option<Tokens>, bool) + Send + Sync>;

/// Bulunmuş ve çalıştırılabilir bir program.
#[derive(Clone)]
pub struct Cli {
    provider: Provider,
    program: PathBuf,
    /// Programa verilecek PATH. npm ile kurulan sürümler `node`u buradan bulur.
    path: OsString,
    cancel: Cancel,
    meter: Option<Meter>,
    /// Bu işin bütün istekleri birlikte en çok bu kadar token işleyebilir.
    budget: i64,
    spent: Arc<AtomicI64>,
}

/// Bütün mentorların durumunu sorar.
pub fn statuses() -> Vec<Status> {
    Provider::ALL
        .into_iter()
        .map(|provider| match Cli::find(provider, &search_path()) {
            Some(cli) => cli.status(),
            None => Status { provider, installed: false, signed_in: false, method: None },
        })
        .collect()
}

/// Tercihe uyan, oturumu açık ilk mentoru seçer. "auto" ikisini de dener.
pub fn choose(preference: &str) -> Result<Cli> {
    Provider::ALL
        .into_iter()
        .filter(|provider| preference == "auto" || preference == provider.id())
        .filter_map(|provider| Cli::find(provider, &search_path()))
        .find(|cli| cli.status().signed_in)
        .ok_or(Error::NoMentor)
}

impl Cli {
    /// Programı verilen PATH içinde arar.
    pub fn find(provider: Provider, path: &OsString) -> Option<Self> {
        // Windows'ta npm `claude.cmd`, resmî kurulum ise `claude.exe` bırakır.
        let endings: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
        env::split_paths(path)
            .flat_map(|folder| {
                endings.iter().map(move |end| folder.join(format!("{}{end}", provider.program())))
            })
            .find(|file| file.is_file())
            .map(|program| {
                // Programın kendi klasörü öne alınır: nvm ile kurulan sürüm, yanındaki `node`u bulsun.
                let own = program.parent().map(Path::to_path_buf);
                let folders = own.into_iter().chain(env::split_paths(path));
                let path = env::join_paths(folders).unwrap_or_else(|_| path.clone());
                Self {
                    provider,
                    program,
                    path,
                    cancel: Cancel::default(),
                    meter: None,
                    budget: i64::MAX,
                    spent: Arc::default(),
                }
            })
    }

    /// İşaret `true` olunca çalışan süreç durdurulur ve [`Error::Cancelled`] döner.
    pub fn with_cancel(self, cancel: Cancel) -> Self {
        Self { cancel, ..self }
    }

    /// Bundan sonraki istekleri sayar.
    pub fn with_meter(self, meter: Meter) -> Self {
        Self { meter: Some(meter), ..self }
    }

    /// Token sınırı koyar. Sınır aşılınca yeni istek gönderilmez, [`Error::Budget`] döner; o ana kadar
    /// hazırlananlar çağıranda kalır. Süren istek kesilmez: harcanmış olurdu, sonucu da kaybolurdu.
    pub fn with_budget(self, budget: i64) -> Self {
        Self { budget, spent: Arc::default(), ..self }
    }

    pub fn provider(&self) -> Provider {
        self.provider
    }

    pub fn status(&self) -> Status {
        let args: &[&str] = match self.provider {
            Provider::Claude => &["auth", "status", "--json"],
            Provider::Chatgpt => &["login", "status"],
        };
        let mut command = self.command();
        command.args(args);
        let (signed_in, method) = match run(command, "", STATUS_TIMEOUT, &self.cancel) {
            Ok(output) => match self.provider {
                Provider::Claude => claude_status(&output.stdout),
                Provider::Chatgpt => {
                    // Codex durumu sürüme göre stdout'a ya da stderr'e yazar.
                    let text = format!("{}{}", output.stdout, output.stderr);
                    (output.success, output.success.then(|| last_line(&text)))
                }
            },
            Err(_) => (false, None),
        };
        Status { provider: self.provider, installed: true, signed_in, method }
    }

    /// Programın kendi giriş komutu. Tarayıcıyı da o açar, oturumu da o saklar.
    pub(crate) fn login(&self) -> Command {
        let args: &[&str] = match self.provider {
            Provider::Claude => &["auth", "login"],
            Provider::Chatgpt => &["login"],
        };
        let mut command = self.command();
        command.args(args);
        command
    }

    /// Programın kendi çıkış komutu.
    pub(crate) fn logout(&self) -> Command {
        let args: &[&str] = match self.provider {
            Provider::Claude => &["auth", "logout"],
            Provider::Chatgpt => &["logout"],
        };
        let mut command = self.command();
        command.args(args);
        command
    }

    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.env("PATH", &self.path);
        command
    }

    /// `.cmd` dosyaları tırnaklı uzun argümanları bozar; oralarda şemayı istemin içine yazarız.
    fn is_batch_file(&self) -> bool {
        self.program.extension().is_some_and(|end| end.eq_ignore_ascii_case("cmd"))
    }

    /// `named`: işe uygun modeli adıyla iste. `false` ise programın kendi seçimi kullanılır.
    fn ask_claude(
        &self,
        prompt: &str,
        schema: &Value,
        task: Task,
        named: bool,
        folder: &Path,
        spent: &mut Option<Tokens>,
    ) -> Result<Value> {
        let mut command = self.command();
        let tools = match task.web() {
            Web::Search => "WebSearch",
            Web::Read => "WebSearch,WebFetch",
            Web::Off => "",
        };
        command
            .current_dir(folder)
            // `-p`: soruyu al, yanıtla, çık. `--safe-mode`: kullanıcının eklentileri ve
            // kancaları karışmasın. `--tools`: dosya okuma ve komut çalıştırma kapalı.
            .args(["-p", "--safe-mode", "--no-session-persistence", "--output-format", "json"])
            .args(["--tools", tools, "--allowedTools", tools])
            .args(["--system-prompt", INSTRUCTIONS, "--max-turns", &task.steps().to_string()])
            // Sınıra gelince program modele "elindekiyle bitir" der; iş boşa gitmez.
            .env("CLAUDE_CODE_MAX_WEB_SEARCHES_PER_SESSION", task.searches().max(1).to_string());
        if named {
            // Takma ad hep son sürümü gösterir, eskimez.
            command.args(["--model", if task.size() == Size::Small { "haiku" } else { "sonnet" }]);
        }
        if task.size() == Size::Small {
            command.args(["--effort", "low"]);
        }
        let mut prompt = prompt.to_string();
        if self.is_batch_file() {
            prompt
                .push_str(&format!("\n\nReply with only a JSON object that matches this schema:\n{schema}"));
        } else {
            command.arg("--json-schema").arg(schema.to_string());
        }

        let output = run(command, &prompt, task.timeout(), &self.cancel)?;
        let reply: Value = serde_json::from_str(&output.stdout).map_err(|_| output.failure())?;
        *spent = claude_tokens(&reply);
        if reply["subtype"] == "error_max_turns" {
            return Err(Error::Budget);
        }
        if reply["is_error"] == true || !output.success {
            return Err(trouble::classify(reply["result"].as_str().unwrap_or_default()));
        }
        match &reply["structured_output"] {
            Value::Null => json_inside(reply["result"].as_str().unwrap_or_default()),
            value => Ok(value.clone()),
        }
    }

    fn ask_codex(
        &self,
        prompt: &str,
        schema: &Value,
        task: Task,
        named: bool,
        folder: &Path,
        spent: &mut Option<Tokens>,
    ) -> Result<Value> {
        // Eski Codex sürümleri bu seçenekleri tanımaz ve hiçbir şey yapmadan çıkar; onsuz denenir.
        let mut options = vec![OWN_DEFAULTS, EVENTS];
        let output = loop {
            let output = self.run_codex(prompt, schema, task, named, folder, &options)?;
            let unknown = |option: &&str| output.stderr.contains(&format!("unexpected argument '{option}'"));
            match options.iter().position(unknown) {
                Some(index) if !output.success => options.remove(index),
                _ => break output,
            };
        };
        let events = CodexEvents::read(&output.stdout);
        *spent = events.tokens;
        if !output.success {
            // Olaylar açıkken neden stderr'e değil olaya yazılır; stderr'de yalnızca uyarılar kalır.
            return Err(events.error.map_or_else(|| output.failure(), |text| trouble::classify(&text)));
        }
        json_inside(&std::fs::read_to_string(folder.join(CODEX_REPLY))?)
    }

    fn run_codex(
        &self,
        prompt: &str,
        schema: &Value,
        task: Task,
        named: bool,
        folder: &Path,
        options: &[&str],
    ) -> Result<Output> {
        let schema_file = folder.join("schema.json");
        std::fs::write(&schema_file, schema.to_string())?;
        let instructions = folder.join("instructions.md");
        std::fs::write(&instructions, INSTRUCTIONS)?;

        let mut command = self.command();
        command
            .current_dir(folder)
            // `--ephemeral`: oturum kaydı bırakma. `read-only`: diske yazamasın.
            .args(["exec", "--ephemeral", "--skip-git-repo-check", "--sandbox", "read-only"])
            // TOML dizgesi JSON dizgesiyle aynı kaçışları kullanır; Windows yolundaki `\` de böyle yazılır.
            .args(["-c", &format!("model_instructions_file={}", Value::from(instructions.to_string_lossy()))])
            .args(["-c", r#"model_verbosity="low""#]);
        for off in CODEX_OFF {
            command.args(["-c", off]);
        }
        if task.web() == Web::Off {
            command.args(["-c", r#"web_search="disabled""#]);
        } else {
            // Codex'in araması sayfa açmayı da kapsar; ayrı bir seçeneği yoktur.
            command.args(["-c", r#"web_search="live""#, "-c", r#"tools.web_search.context_size="low""#]);
        }
        if named {
            command.args(["-c", if task.size() == Size::Small { CODEX_SMALL } else { CODEX_USUAL }]);
        }
        if task.size() == Size::Small {
            command.args(["-c", r#"model_reasoning_effort="low""#]);
        }
        command
            .arg("--output-schema")
            .arg(&schema_file)
            .arg("--output-last-message")
            .arg(folder.join(CODEX_REPLY));
        // Tek başına tire: istemi stdin'den oku.
        command.args(options).arg("-");
        // Codex'te arama sınırı seçeneği yok; aramalar olay satırlarından sayılır.
        let too_many = |stdout: &Pipe| web_steps(&stdout.text()) > task.steps();
        run_watched(command, prompt, task.timeout(), &self.cancel, &too_many)
    }
}

/// Codex'in bitirdiği arama ve sayfa açma sayısı.
fn web_steps(stdout: &str) -> usize {
    let done = |line: &str| {
        serde_json::from_str::<Value>(line)
            .is_ok_and(|event| event["type"] == "item.completed" && event["item"]["type"] == "web_search")
    };
    stdout.lines().filter(|line| done(line)).count()
}

impl Model for Cli {
    fn name(&self) -> &'static str {
        match self.provider {
            Provider::Claude => "Claude",
            Provider::Chatgpt => "ChatGPT",
        }
    }

    fn complete(&self, prompt: &str, schema: &Value, task: Task) -> Result<Value> {
        let mut named = true;
        let mut retried = false;
        loop {
            // Yazılmış sorunun denetimi yarım bırakılmaz: denetlenmeyen soru atılır, harcanan boşa giderdi.
            if task != Task::Check && self.spent.load(Ordering::Relaxed) >= self.budget {
                return Err(Error::Budget);
            }
            match self.complete_once(prompt, schema, task, named) {
                // Yalnızca geçici olabilecek hata yinelenir, o da bir kez. Kullanım sınırı ya da düşmüş
                // oturum beklemekle düzelmez, yeniden denemek hakkı boşa harcar.
                Err(Error::Offline(_)) if !retried => {
                    retried = true;
                    self.pause(RETRY_AFTER)?;
                }
                // Bizim istediğimiz model bu hesapta yoksa programın kendi seçtiği denenir.
                Err(Error::Model(_)) if named => named = false,
                other => return other,
            }
        }
    }
}

impl Cli {
    /// Bekler, ama "İptal" düğmesini de dinler.
    fn pause(&self, wait: Duration) -> Result<()> {
        let started = Instant::now();
        while started.elapsed() < wait {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            thread::sleep(TICK);
        }
        Ok(())
    }

    fn complete_once(&self, prompt: &str, schema: &Value, task: Task, named: bool) -> Result<Value> {
        // Boş, geçici bir klasörde çalışır: mentor kullanıcının projelerini görmesin.
        // `folder` kapsam dışına çıkınca klasör kendiliğinden silinir (C#'taki `using`).
        let folder = tempfile::tempdir()?;
        let mut spent = None;
        let result = match self.provider {
            Provider::Claude => self.ask_claude(prompt, schema, task, named, folder.path(), &mut spent),
            Provider::Chatgpt => self.ask_codex(prompt, schema, task, named, folder.path(), &mut spent),
        };
        if let Some(tokens) = spent {
            self.spent.fetch_add(tokens.input + tokens.cached + tokens.output, Ordering::Relaxed);
        }
        // Program hiç başlayamadıysa istek de gitmemiştir.
        if let Some(meter) = &self.meter
            && !matches!(result, Err(Error::Io(_)))
        {
            meter(spent, result.is_err());
        }
        result
    }
}

/// Claude'un yanıtındaki token sayıları.
///
/// `modelUsage` bütün modelleri kapsar: arama gibi yan işleri başka bir model yapabilir. Yoksa
/// `usage` okunur. Önbelleğe yazılanlar da yeni okunmuş girdidir, `input`a eklenir.
fn claude_tokens(reply: &Value) -> Option<Tokens> {
    let read = |from: &Value, [input, written, cached, output]: [&str; 4]| {
        Some(Tokens {
            input: from[input].as_i64()? + from[written].as_i64().unwrap_or(0),
            cached: from[cached].as_i64().unwrap_or(0),
            output: from[output].as_i64()?,
        })
    };
    let names = ["inputTokens", "cacheCreationInputTokens", "cacheReadInputTokens", "outputTokens"];
    let by_model = reply["modelUsage"].as_object().filter(|models| !models.is_empty());
    if let Some(models) = by_model {
        // `Option` toplamı: bir modelin sayısı okunamazsa eksik toplam yerine `None` çıkar.
        return models.values().map(|model| read(model, names)).try_fold(Tokens::default(), add);
    }
    let names = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens"];
    read(&reply["usage"], names)
}

fn add(sum: Tokens, next: Option<Tokens>) -> Option<Tokens> {
    let next = next?;
    Some(Tokens {
        input: sum.input + next.input,
        cached: sum.cached + next.cached,
        output: sum.output + next.output,
    })
}

/// Codex'in olay satırlarından bize gerekenler.
#[derive(Default)]
struct CodexEvents {
    tokens: Option<Tokens>,
    error: Option<String>,
}

impl CodexEvents {
    fn read(stdout: &str) -> Self {
        let mut events = Self::default();
        for event in stdout.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
            match event["type"].as_str() {
                Some("turn.completed") => {
                    let usage = &event["usage"];
                    let read = |name: &str| usage[name].as_i64();
                    // Codex'te girdi sayısı önbellekten okunanları da içerir; ayrılır.
                    let cached = read("cached_input_tokens").unwrap_or(0);
                    let turn = read("input_tokens")
                        .zip(read("output_tokens"))
                        .map(|(input, output)| Tokens { input: (input - cached).max(0), cached, output });
                    events.tokens = add(events.tokens.unwrap_or_default(), turn);
                }
                Some("turn.failed") => events.error = event["error"]["message"].as_str().map(String::from),
                // Aradaki "yeniden bağlanılıyor" gibi satırlar; asıl neden arkadan gelirse onu ezer.
                Some("error") => events.error = event["message"].as_str().map(String::from),
                _ => {}
            }
        }
        events
    }
}

fn claude_status(json: &str) -> (bool, Option<String>) {
    let value: Value = serde_json::from_str(json).unwrap_or_default();
    let signed_in = value["loggedIn"] == true;
    (signed_in, value["authMethod"].as_str().filter(|_| signed_in).map(String::from))
}

/// Metnin içindeki JSON nesnesini ayıklar; modeller bazen çevresine açıklama ekler.
fn json_inside(text: &str) -> Result<Value> {
    let bad = || Error::BadOutput(text.chars().take(200).collect());
    let start = text.find('{').ok_or_else(bad)?;
    let end = text.rfind('}').ok_or_else(bad)?;
    text.get(start..=end).and_then(|json| serde_json::from_str(json).ok()).ok_or_else(bad)
}

fn last_line(text: &str) -> String {
    text.lines().rev().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default().to_string()
}

pub(crate) struct Output {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    fn failure(&self) -> Error {
        if !self.stderr.trim().is_empty() {
            return trouble::classify(&last_line(&self.stderr));
        }
        match trouble::classify(&last_line(&self.stdout)) {
            // Çıktı modelin yarım yanıtı olabilir, içinde kullanıcının belgesinden parça bulunur.
            Error::Failed(_) => Error::Failed(String::new()),
            known => known,
        }
    }
}

/// Programı çalıştırır, `input`u stdin'e yazar; süre dolarsa ya da iş iptal edilirse durdurur.
pub(crate) fn run(command: Command, input: &str, timeout: Duration, cancel: &Cancel) -> Result<Output> {
    run_watched(command, input, timeout, cancel, &|_| false)
}

/// `too_much` o ana kadarki çıktıya bakar; `true` derse program durdurulur, [`Error::Budget`] döner.
fn run_watched(
    mut command: Command,
    input: &str,
    timeout: Duration,
    cancel: &Cancel,
    too_much: &dyn Fn(&Pipe) -> bool,
) -> Result<Output> {
    own_group(&mut command);
    finish(Running::start(command)?, input, timeout, cancel, too_much)
}

fn finish(
    mut running: Running,
    input: &str,
    timeout: Duration,
    cancel: &Cancel,
    too_much: &dyn Fn(&Pipe) -> bool,
) -> Result<Output> {
    if let Some(mut stdin) = running.stdin.take() {
        // Ayrı iş parçacığında: program girdiyi okumazsa yazma işi takılır, iptal ve süre işlemezdi.
        // Program erken kapandıysa hata buradan değil, çıkış kodundan anlaşılır.
        let input = input.as_bytes().to_vec();
        thread::spawn(move || stdin.write_all(&input));
    }
    let started = Instant::now();
    let status = loop {
        if let Some(status) = running.exited()? {
            break status;
        }
        // `?` ile çıkınca `running` düşer ve süreci durdurur (C#'taki `using` + `Dispose`).
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        if too_much(&running.stdout) {
            return Err(Error::Budget);
        }
        if started.elapsed() > timeout {
            return Err(Error::Timeout(timeout.as_secs()));
        }
        thread::sleep(TICK);
    };
    running.wait_for_output();
    Ok(Output { success: status.success(), stdout: running.stdout.text(), stderr: running.stderr.text() })
}

/// Çalışan süreç. Bitmeden düşürülürse alt süreçleriyle birlikte durdurulur; hiçbir hata yolu
/// arkada açık bir program bırakmaz.
pub(crate) struct Running {
    child: Child,
    exited: bool,
    /// Açık tutulduğu sürece program girdinin bittiğini sanmaz.
    pub stdin: Option<ChildStdin>,
    pub stdout: Pipe,
    pub stderr: Pipe,
}

impl Running {
    pub fn start(mut command: Command) -> Result<Self> {
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        hide_console(&mut command);
        let mut child = command.spawn()?;
        // stdout ve stderr ayrı iş parçacıklarında okunur. Okumasaydık boru dolduğunda program
        // bizi, biz de programı bekler, ikisi de kilitlenirdi.
        let stdout = Pipe::read(child.stdout.take());
        let stderr = Pipe::read(child.stderr.take());
        Ok(Self { stdin: child.stdin.take(), child, exited: false, stdout, stderr })
    }

    pub fn exited(&mut self) -> Result<Option<ExitStatus>> {
        let status = self.child.try_wait()?;
        self.exited = status.is_some();
        Ok(status)
    }

    /// Borular kapanana kadar bekler, ama sınırlı: programın açtığı başka bir süreç boruyu
    /// devralıp açık tutabilir.
    pub fn wait_for_output(&self) {
        let started = Instant::now();
        while !(self.stdout.closed() && self.stderr.closed()) && started.elapsed() < LAST_OUTPUT {
            thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if !self.exited {
            stop(&mut self.child);
        }
    }
}

/// Bir borudan o ana kadar okunanlar. Satır sonu beklemez: giriş programı kod isterken satırı
/// bitirmeden durur.
pub(crate) struct Pipe {
    bytes: Arc<Mutex<Vec<u8>>>,
    reader: thread::JoinHandle<()>,
}

impl Pipe {
    fn read(source: Option<impl Read + Send + 'static>) -> Self {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let shared = bytes.clone();
        let reader = thread::spawn(move || {
            let Some(mut source) = source else { return };
            let mut chunk = [0; 4096];
            while let Ok(count @ 1..) = source.read(&mut chunk) {
                shared.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(&chunk[..count]);
            }
        });
        Self { bytes, reader }
    }

    pub fn text(&self) -> String {
        let bytes = self.bytes.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn closed(&self) -> bool {
        self.reader.is_finished()
    }
}

/// Süreci kendi grubuna koyar; `stop` böylece onun açtığı süreçleri de kapatabilir.
pub(crate) fn own_group(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(not(unix))]
    let _ = command;
}

fn stop(child: &mut Child) {
    // npm sürümü bir kabuk ya da node başlatır; yalnızca ilkini kapatmak ötekileri açık bırakır.
    // Eksi işareti "bu numaralı grubun tamamı" demektir. Grup yoksa komut zararsızca başarısız olur.
    #[cfg(unix)]
    {
        let mut kill = Command::new("/bin/kill");
        kill.args(["-KILL", "--", &format!("-{}", child.id())]).stdout(Stdio::null()).stderr(Stdio::null());
        let _ = kill.status();
    }
    // Windows'ta `.cmd` aslında cmd.exe'dir; yalnızca onu kapatmak altındaki node'u açık bırakır.
    #[cfg(windows)]
    {
        let mut kill = Command::new("taskkill");
        kill.args(["/T", "/F", "/PID", &child.id().to_string()]).stdout(Stdio::null()).stderr(Stdio::null());
        hide_console(&mut kill);
        let _ = kill.status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Windows'ta arka plan işi siyah bir konsol penceresi açmasın.
#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_: &mut Command) {}

/// Programların aranacağı klasörler.
///
/// Kabuğa sormak yavaştır, o yüzden yalnızca o kısım bir kez yapılıp hatırlanır (C#'taki `Lazy<T>`).
/// Geri kalanı her seferinde hesaplanır: uygulama açıkken kurulan program da bulunsun.
pub(crate) fn search_path() -> OsString {
    static SHELL_PATH: OnceLock<Option<String>> = OnceLock::new();
    let own = env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = env::split_paths(&own).collect();
    // Mac'te Finder'dan açılan uygulama terminaldeki PATH'i görmez; kabuğa sorarız.
    if let Some(shell_path) = SHELL_PATH.get_or_init(login_shell_path) {
        folders.extend(env::split_paths(shell_path));
    }
    if let Some(home) = env::home_dir() {
        // Resmî kurulumlar Mac'te ikisini de `.local/bin` içine bırakır.
        folders.extend([".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin"].map(|f| home.join(f)));
        if cfg!(unix) {
            folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
            folders.extend(nvm_folders(&home.join(".nvm/versions/node")));
        }
    }
    // Windows'ta Codex'in resmî kurulum yeri. Açık uygulama, kurulumun PATH'e eklediğini görmez.
    if cfg!(windows)
        && let Some(local) = env::var_os("LOCALAPPDATA")
    {
        folders.push(PathBuf::from(local).join(r"Programs\OpenAI\Codex\bin"));
    }
    env::join_paths(folders).unwrap_or(own)
}

/// nvm her Node sürümünü ayrı klasöre kurar (`v22.3.0/bin`). Yeni sürüm önce denenir.
fn nvm_folders(root: &Path) -> Vec<PathBuf> {
    // Sayı olarak karşılaştırılır; metin olarak "v9", "v22"den büyük çıkardı.
    let version = |name: &str| -> Option<Vec<u32>> {
        name.strip_prefix('v')?.split('.').map(|part| part.parse().ok()).collect()
    };
    let mut found: Vec<_> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some((version(entry.file_name().to_str()?)?, entry.path().join("bin"))))
        .collect();
    found.sort_by(|a, b| b.cmp(a));
    found.into_iter().map(|(_, folder)| folder).collect()
}

#[cfg(unix)]
fn login_shell_path() -> Option<String> {
    let mut command = Command::new(env::var_os("SHELL")?);
    // İşaretler, kabuk açılırken ekrana yazılan başka metinleri ayıklamak için.
    command.args(["-ilc", r#"printf '<<<%s>>>' "$PATH""#]);
    // Kendi grubuna konmaz: etkileşimli kabuk, arka plan grubunda terminali bekleyip durabilir.
    let running = Running::start(command).ok()?;
    let output = finish(running, "", Duration::from_secs(8), &Cancel::default(), &|_| false).ok()?;
    let (_, rest) = output.stdout.split_once("<<<")?;
    Some(rest.split_once(">>>")?.0.to_string())
}

#[cfg(not(unix))]
fn login_shell_path() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_is_found_inside_prose() {
        assert_eq!(json_inside("Here:\n```json\n{\"a\": 1}\n```").unwrap()["a"], 1);
        assert!(json_inside("no json").is_err());
        assert!(json_inside("} {").is_err());
    }

    #[test]
    fn claude_status_is_read_from_its_json() {
        let json = r#"{"loggedIn":true,"authMethod":"claude.ai"}"#;
        assert_eq!(claude_status(json), (true, Some("claude.ai".into())));
        assert_eq!(claude_status(r#"{"loggedIn":false,"authMethod":"none"}"#), (false, None));
        assert_eq!(claude_status("bozuk"), (false, None));
    }

    #[test]
    fn token_counts_are_read_and_never_guessed() {
        let reply = serde_json::json!({
            "usage": {"input_tokens": 1, "output_tokens": 1},
            "modelUsage": {
                "a": {"inputTokens": 2, "cacheCreationInputTokens": 100, "cacheReadInputTokens": 50, "outputTokens": 7},
                "b": {"inputTokens": 3, "outputTokens": 1}
            }
        });
        assert_eq!(claude_tokens(&reply), Some(Tokens { input: 105, cached: 50, output: 8 }));
        let old = serde_json::json!({"usage": {"input_tokens": 4, "cache_read_input_tokens": 6, "output_tokens": 2}});
        assert_eq!(claude_tokens(&old), Some(Tokens { input: 4, cached: 6, output: 2 }));
        assert_eq!(claude_tokens(&serde_json::json!({"result": "x"})), None);

        let events = CodexEvents::read(
            "{\"type\":\"turn.started\"}\nuyarı\n{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":10,\"cached_input_tokens\":4,\"output_tokens\":3}}",
        );
        assert_eq!(events.tokens, Some(Tokens { input: 6, cached: 4, output: 3 }));
        assert_eq!(CodexEvents::read("{\"type\":\"turn.completed\"}").tokens, None);
    }

    #[test]
    fn newer_node_versions_come_first() {
        let root = tempfile::tempdir().unwrap();
        for name in ["v9.11.2", "v22.3.0", "v22.12.1", "system"] {
            std::fs::create_dir(root.path().join(name)).unwrap();
        }
        let expected = ["v22.12.1", "v22.3.0", "v9.11.2"].map(|name| root.path().join(name).join("bin"));
        assert_eq!(nvm_folders(root.path()), expected);
        assert!(nvm_folders(&root.path().join("yok")).is_empty());
    }

    #[test]
    #[cfg(unix)]
    fn a_stuck_program_is_stopped() {
        let mut command = Command::new("sleep");
        command.arg("30");
        let started = Instant::now();
        let result = run(command, "", Duration::from_millis(200), &Cancel::default());
        assert!(matches!(result, Err(Error::Timeout(_))));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    #[cfg(unix)]
    fn cancelling_works_even_while_the_program_ignores_its_input() {
        let mut command = Command::new("sleep");
        command.arg("30");
        let cancel = Cancel::default();
        let other = cancel.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            other.store(true, Ordering::Relaxed);
        });
        // Borunun alabileceğinden uzun girdi: yazma işi takılır.
        let result = run(command, &"x".repeat(1_000_000), Duration::from_secs(20), &cancel);
        assert!(matches!(result, Err(Error::Cancelled)));
    }
}
