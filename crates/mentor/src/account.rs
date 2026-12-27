//! Bağlı hesap ve kalan kullanım.
//!
//! İkisi de programın kendi resmî çıktısından okunur; oturum dosyasına ya da anahtara bakılmaz.
//! E-posta yalnızca ekranda gösterilmek üzere döner: kaydedilmez, hata metnine girmez.
//!
//! Buradaki hiçbir soru modele gitmez, yani kullanım hakkından düşmez.

use std::io::Write;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};

use crate::cli::{Cli, Provider, Running, TICK, own_group, run, search_path};
use crate::{Cancel, Error, Result};

const TIMEOUT: Duration = Duration::from_secs(20);
/// `/usage` sorusunun modele gitmeden yanıtlandığı bu sürümde denendi. Daha eskisi onu
/// sıradan bir istem sanabilir; hak harcamamak için sorulmaz.
const CLAUDE_TELLS_USAGE: [u32; 3] = [2, 1, 319];
const FIVE_HOURS: i64 = 300;
const WEEK: i64 = 7 * 24 * 60;

/// `Debug` bilerek yok: e-posta yanlışlıkla bir kayda yazılmasın.
#[derive(Serialize)]
pub struct Account {
    pub signed_in: bool,
    /// Program bildirmediyse boş.
    pub email: Option<String>,
    pub plan: Option<String>,
    /// Kullanım sınırları. Boşsa program kalan miktarı bildirmemiştir.
    pub limits: Vec<Limit>,
}

/// Bir kullanım sınırının ne kadarı doldu?
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Limit {
    /// Sınırın kapsadığı süre: 300 ise beş saatlik, 10080 ise haftalık.
    pub minutes: Option<i64>,
    /// Sınır yalnızca bir modele aitse onun adı.
    pub model: Option<String>,
    pub used_percent: f64,
    /// Yenilenme zamanı (Unix saniyesi). Codex böyle verir.
    pub resets_at: Option<i64>,
    /// Claude ise yazıyla verir: "Jan 1, 2027 at 7am".
    pub resets_text: Option<String>,
}

pub fn account(provider: Provider) -> Result<Account> {
    Cli::find(provider, &search_path()).ok_or(Error::NotInstalled)?.account()
}

impl Cli {
    #[doc(hidden)]
    pub fn account(&self) -> Result<Account> {
        match self.provider() {
            Provider::Claude => self.claude_account(),
            Provider::Chatgpt => self.codex_account(),
        }
    }

    fn claude_account(&self) -> Result<Account> {
        let mut command = self.command();
        command.args(["auth", "status", "--json"]);
        let output = run(command, "", TIMEOUT, &Cancel::default())?;
        let status: Value = serde_json::from_str(&output.stdout).unwrap_or_default();
        let signed_in = status["loggedIn"] == true;
        Ok(Account {
            signed_in,
            email: text(&status["email"]),
            plan: text(&status["subscriptionType"]),
            // Kalan bilgisi alınamadı diye hesap da gizlenmesin.
            limits: if signed_in { self.claude_limits().unwrap_or_default() } else { Vec::new() },
        })
    }

    fn claude_limits(&self) -> Result<Vec<Limit>> {
        let mut command = self.command();
        command.arg("--version");
        let version = run(command, "", TIMEOUT, &Cancel::default())?.stdout;
        if version_of(&version).is_none_or(|version| version < CLAUDE_TELLS_USAGE) {
            return Ok(Vec::new());
        }
        let folder = tempfile::tempdir()?;
        let mut command = self.command();
        command
            .current_dir(folder.path())
            .args(["-p", "--safe-mode", "--no-session-persistence", "--output-format", "json"])
            .args(["--tools", ""]);
        let output = run(command, "/usage", TIMEOUT, &Cancel::default())?;
        let reply: Value = serde_json::from_str(&output.stdout).unwrap_or_default();
        // Yanıtı komut değil de model verdiyse içindeki sayılara güvenilmez.
        if reply["local_command"] != "usage" {
            return Ok(Vec::new());
        }
        Ok(reply["result"].as_str().unwrap_or_default().lines().filter_map(claude_limit).collect())
    }

    /// Codex'in uygulamalar için sunduğu yerel sunucuya iki soru sorar ve onu kapatır.
    fn codex_account(&self) -> Result<Account> {
        let mut command = self.command();
        command.arg("app-server");
        own_group(&mut command);
        let mut running = Running::start(command)?;
        let hello = json!({"clientInfo": {"name": "desktop-app", "version": "1"}});
        ask(&mut running, &json!({"id": 1, "method": "initialize", "params": hello}));
        let mut greeted = false;
        let started = Instant::now();
        let (account, limits) = loop {
            let ended = running.exited()?.is_some();
            let text = running.stdout.text();
            if !greeted && answer(&text, 1).is_some() {
                greeted = true;
                ask(&mut running, &json!({"method": "initialized"}));
                ask(&mut running, &json!({"id": 2, "method": "account/read", "params": {}}));
                // Yalnızca okur; ek hak kullanmaz.
                let params = json!({"excludeResetCreditDetails": true});
                ask(&mut running, &json!({"id": 3, "method": "account/rateLimits/read", "params": params}));
            }
            let (account, limits) = (answer(&text, 2), answer(&text, 3));
            // Eski sürüm sunucuyu tanımaz ve kapanır; o zaman gelen kadarıyla yetinilir.
            if (account.is_some() && limits.is_some()) || ended || started.elapsed() > TIMEOUT {
                break (account, limits);
            }
            std::thread::sleep(TICK);
        };
        // Sunucu kendiliğinden kapanmaz; `running` düşünce durdurulur.
        drop(running);
        let Some(account) = account.filter(|answer| answer["result"].is_object()) else {
            // Hesap adı alınamadı, ama girişli olup olmadığını eski komut söyler.
            return Ok(Account {
                signed_in: self.status().signed_in,
                email: None,
                plan: None,
                limits: Vec::new(),
            });
        };
        let account = &account["result"]["account"];
        Ok(Account {
            signed_in: account.is_object(),
            email: text(&account["email"]),
            plan: text(&account["planType"]).filter(|plan| plan != "unknown"),
            limits: limits.map(|answer| codex_limits(&answer["result"])).unwrap_or_default(),
        })
    }
}

/// Satır sonu iletinin bittiğini söyler. Program kapandıysa sonucu döngü anlar.
fn ask(running: &mut Running, message: &Value) {
    if let Some(stdin) = running.stdin.as_mut() {
        let _ = writeln!(stdin, "{message}").and_then(|()| stdin.flush());
    }
}

/// `id` numaralı sorunun yanıtı; sunucu araya bildirim de yazar.
fn answer(text: &str, id: i64) -> Option<Value> {
    text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()).find(|line| line["id"] == id)
}

fn text(value: &Value) -> Option<String> {
    value.as_str().filter(|text| !text.is_empty()).map(String::from)
}

/// "2.1.319 (Claude Code)" → [2, 1, 319]. Diziler soldan sağa karşılaştırılır.
fn version_of(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split_whitespace().next()?.split('.').map(|part| part.parse().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}

/// "Current week (Opus): 12% used · resets Jan 1, 2027 at 7am (Europe/Istanbul)"
fn claude_limit(line: &str) -> Option<Limit> {
    let (name, rest) = line.trim().split_once(": ")?;
    let (percent, rest) = rest.split_once("% used")?;
    let (minutes, model) = if name.starts_with("Current session") {
        (FIVE_HOURS, None)
    } else {
        let model = name.strip_prefix("Current week")?.trim().trim_matches(['(', ')']);
        (WEEK, (!model.is_empty() && model != "all models").then(|| model.to_string()))
    };
    // Sondaki saat dilimi bilgisayarınkidir, yazmaya gerek yok.
    let resets = rest.split_once("resets ").map(|(_, when)| when.split(" (").next().unwrap_or(when));
    Some(Limit {
        minutes: Some(minutes),
        model,
        used_percent: percent.trim().parse().ok()?,
        resets_at: None,
        resets_text: resets.map(|when| when.trim().to_string()),
    })
}

fn codex_limits(result: &Value) -> Vec<Limit> {
    // Yeni sürümler sınırları adıyla verir, eskiler tek bir sınır.
    let groups: Vec<&Value> = match result["rateLimitsByLimitId"].as_object() {
        Some(groups) if !groups.is_empty() => groups.values().collect(),
        _ => vec![&result["rateLimits"]],
    };
    groups
        .into_iter()
        .flat_map(|group| [(group, &group["primary"]), (group, &group["secondary"])])
        .filter_map(|(group, window)| {
            Some(Limit {
                minutes: window["windowDurationMins"].as_i64(),
                model: text(&group["limitName"]),
                used_percent: window["usedPercent"].as_f64()?,
                resets_at: window["resetsAt"].as_i64(),
                resets_text: None,
            })
        })
        .collect()
}
