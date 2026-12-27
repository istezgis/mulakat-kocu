//! Claude Code ve Codex programlarını bulur, oturumlarını sorar ve çalıştırır.
//!
//! Uygulama hiçbir parola, anahtar ya da oturum bilgisi görmez. Programı, kullanıcının terminalde
//! yazacağı gibi çağırır; hangi hesabın kullanılacağına o programın kendisi karar verir.

use std::env;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::{Error, Model, Result, Web};

/// Soru üretmek dakikalar sürebilir: model arama yapıyor ve düşünüyor.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(6 * 60);
const STATUS_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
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

    fn id(self) -> &'static str {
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

/// Bulunmuş ve çalıştırılabilir bir program.
#[derive(Debug, Clone)]
pub struct Cli {
    provider: Provider,
    program: PathBuf,
    /// Programa verilecek PATH. npm ile kurulan sürümler `node`u buradan bulur.
    path: OsString,
}

/// Bütün mentorların durumunu sorar.
pub fn statuses() -> Vec<Status> {
    Provider::ALL
        .into_iter()
        .map(|provider| match Cli::find(provider, search_path()) {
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
        .filter_map(|provider| Cli::find(provider, search_path()))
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
            .map(|program| Self { provider, program, path: path.clone() })
    }

    pub fn status(&self) -> Status {
        let args: &[&str] = match self.provider {
            Provider::Claude => &["auth", "status", "--json"],
            Provider::Chatgpt => &["login", "status"],
        };
        let mut command = self.command();
        command.args(args);
        let (signed_in, method) = match run(command, "", STATUS_TIMEOUT) {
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

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.env("PATH", &self.path);
        command
    }

    /// `.cmd` dosyaları tırnaklı uzun argümanları bozar; oralarda şemayı istemin içine yazarız.
    fn is_batch_file(&self) -> bool {
        self.program.extension().is_some_and(|end| end.eq_ignore_ascii_case("cmd"))
    }

    fn ask_claude(&self, prompt: &str, schema: &Value, web: Web, folder: &Path) -> Result<Value> {
        let mut command = self.command();
        let tools = match web {
            Web::Search => "WebSearch",
            Web::Off => "",
        };
        command
            .current_dir(folder)
            // `-p`: soruyu al, yanıtla, çık. `--safe-mode`: kullanıcının eklentileri ve
            // kancaları karışmasın. `--tools`: dosya okuma ve komut çalıştırma kapalı.
            .args(["-p", "--safe-mode", "--no-session-persistence", "--output-format", "json"])
            .args(["--tools", tools, "--allowedTools", tools]);
        let mut prompt = prompt.to_string();
        if self.is_batch_file() {
            prompt
                .push_str(&format!("\n\nReply with only a JSON object that matches this schema:\n{schema}"));
        } else {
            command.arg("--json-schema").arg(schema.to_string());
        }

        let output = run(command, &prompt, ANSWER_TIMEOUT)?;
        let reply: Value = serde_json::from_str(&output.stdout).map_err(|_| output.failure())?;
        if reply["is_error"] == true || !output.success {
            return Err(Error::Failed(reply["result"].as_str().unwrap_or("bilinmeyen hata").to_string()));
        }
        match &reply["structured_output"] {
            Value::Null => json_inside(reply["result"].as_str().unwrap_or_default()),
            value => Ok(value.clone()),
        }
    }

    fn ask_codex(&self, prompt: &str, schema: &Value, folder: &Path) -> Result<Value> {
        let schema_file = folder.join("schema.json");
        let reply_file = folder.join("reply.json");
        std::fs::write(&schema_file, schema.to_string())?;

        let mut command = self.command();
        command
            .current_dir(folder)
            // `--ephemeral`: oturum kaydı bırakma. `read-only`: diske yazamasın.
            .args(["exec", "--ephemeral", "--skip-git-repo-check", "--sandbox", "read-only"])
            .arg("--output-schema")
            .arg(&schema_file)
            .arg("--output-last-message")
            .arg(&reply_file)
            // Tek başına tire: istemi stdin'den oku.
            .arg("-");
        let output = run(command, prompt, ANSWER_TIMEOUT)?;
        if !output.success {
            return Err(output.failure());
        }
        json_inside(&std::fs::read_to_string(&reply_file)?)
    }
}

impl Model for Cli {
    fn name(&self) -> &'static str {
        match self.provider {
            Provider::Claude => "Claude",
            Provider::Chatgpt => "ChatGPT",
        }
    }

    fn complete(&self, prompt: &str, schema: &Value, web: Web) -> Result<Value> {
        // Boş, geçici bir klasörde çalışır: mentor kullanıcının projelerini görmesin.
        // `folder` kapsam dışına çıkınca klasör kendiliğinden silinir (C#'taki `using`).
        let folder = tempfile::tempdir()?;
        match self.provider {
            Provider::Claude => self.ask_claude(prompt, schema, web, folder.path()),
            Provider::Chatgpt => self.ask_codex(prompt, schema, folder.path()),
        }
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

struct Output {
    success: bool,
    stdout: String,
    stderr: String,
}

impl Output {
    fn failure(&self) -> Error {
        let text = if self.stderr.trim().is_empty() { &self.stdout } else { &self.stderr };
        Error::Failed(last_line(text))
    }
}

/// Programı çalıştırır, `input`u stdin'e yazar ve süre dolarsa durdurur.
fn run(mut command: Command, input: &str, timeout: Duration) -> Result<Output> {
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    hide_console(&mut command);
    let mut child = command.spawn()?;

    // stdout ve stderr ayrı iş parçacıklarında okunur. Okumasaydık boru dolduğunda program
    // bizi, biz de programı bekler, ikisi de kilitlenirdi.
    let stdout = read_all(child.stdout.take());
    let stderr = read_all(child.stderr.take());
    if let Some(mut stdin) = child.stdin.take() {
        // Program girdiyi okumadan kapandıysa hata buradan değil, çıkış kodundan anlaşılır.
        let _ = stdin.write_all(input.as_bytes());
    }

    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > timeout {
            stop(&mut child);
            return Err(Error::Timeout(timeout.as_secs()));
        }
        thread::sleep(Duration::from_millis(50));
    };
    Ok(Output {
        success: status.success(),
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

fn read_all(source: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut source) = source {
            let _ = source.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

fn stop(child: &mut std::process::Child) {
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

/// Programların aranacağı klasörler. Bir kez hesaplanır, sonra hatırlanır (C#'taki `Lazy<T>`).
fn search_path() -> &'static OsString {
    static PATH: OnceLock<OsString> = OnceLock::new();
    PATH.get_or_init(|| {
        let own = env::var_os("PATH").unwrap_or_default();
        let mut folders: Vec<PathBuf> = env::split_paths(&own).collect();
        // Mac'te Finder'dan açılan uygulama terminaldeki PATH'i görmez; kabuğa sorarız.
        if let Some(shell_path) = login_shell_path() {
            folders.extend(env::split_paths(&shell_path));
        }
        if let Some(home) = env::home_dir() {
            folders
                .extend([".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin"].map(|f| home.join(f)));
        }
        if cfg!(unix) {
            folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
        }
        env::join_paths(folders).unwrap_or(own)
    })
}

#[cfg(unix)]
fn login_shell_path() -> Option<String> {
    let mut command = Command::new(env::var_os("SHELL")?);
    // İşaretler, kabuk açılırken ekrana yazılan başka metinleri ayıklamak için.
    command.args(["-ilc", r#"printf '<<<%s>>>' "$PATH""#]);
    let output = run(command, "", Duration::from_secs(8)).ok()?;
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
    #[cfg(unix)]
    fn a_stuck_program_is_stopped() {
        let mut command = Command::new("sleep");
        command.arg("30");
        let started = Instant::now();
        assert!(matches!(run(command, "", Duration::from_millis(200)), Err(Error::Timeout(_))));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
