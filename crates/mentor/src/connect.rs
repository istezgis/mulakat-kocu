//! Uygulama içinden kurulum ve giriş.
//!
//! Kullanıcı terminal açmaz. Claude Code'un ya da Codex'in kendi giriş komutu arka planda çalışır,
//! tarayıcı açılır, kullanıcı orada onaylar. Oturumu o program saklar; uygulama parola ya da
//! anahtar görmez, yalnızca sonunda "giriş yapıldı mı" diye sorar.
//!
//! Programın çıktısı oturuma özgü adres ve kod taşır. Bu yüzden hiçbir yere kaydedilmez;
//! hata metnine de yalnızca [`explain`] süzgecinden geçen son satır girer.

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::cli::{Cli, Provider, Running, Status, TICK, own_group, run, search_path};
use crate::{Cancel, Error, Result};

/// Kullanıcının tarayıcıda hesap açması ya da parola bulması gerekebilir.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const INSTALL_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const LOGOUT_TIMEOUT: Duration = Duration::from_secs(30);
/// Program hiçbir şey yazmasa da bu süreden sonra ekran "bekleniyor"a geçer.
const QUIET_START: Duration = Duration::from_secs(2);
/// İptal edilen bağlantının süreçleri kapanırken yenisinin bekleyeceği süre.
const PREVIOUS_ENDS: Duration = Duration::from_secs(5);
/// Bundan uzun "kelimeler" hata metnine konmaz; kod ya da anahtar olabilir.
const LONGEST_WORD: usize = 40;

/// Ekranda gösterilen aşama.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "step", rename_all = "lowercase")]
pub enum Step {
    Installing,
    Opening,
    /// `page`: adres biliniyor, tarayıcı açılmadıysa düğmeyle açılabilir.
    /// `code`: program, sayfanın verdiği kodu bekliyor.
    Waiting {
        page: bool,
        code: bool,
    },
}

/// Kurulum onayı ekranında gösterilenler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstallInfo {
    pub program: &'static str,
    pub publisher: &'static str,
    /// Kurulumun indirildiği resmî adres.
    pub source: &'static str,
}

pub fn install_info(provider: Provider) -> InstallInfo {
    let (program, publisher, unix, windows) = match provider {
        Provider::Claude => {
            ("Claude Code", "Anthropic", "https://claude.ai/install.sh", "https://claude.ai/install.ps1")
        }
        Provider::Chatgpt => (
            "Codex",
            "OpenAI",
            "https://chatgpt.com/codex/install.sh",
            "https://chatgpt.com/codex/install.ps1",
        ),
    };
    InstallInfo { program, publisher, source: if cfg!(windows) { windows } else { unix } }
}

/// Süren bir bağlantının dışarıdan tutulan ucu: iptal, sayfa adresi, kod.
///
/// Klonlar aynı oturumu gösterir; biri `connect`e verilir, öteki düğmelerin elinde kalır.
/// Her bağlantı için yenisi açılır, çünkü iptal işareti geri alınmaz. `Debug` bilerek yok:
/// adres yanlışlıkla bir kayda yazılmasın.
#[derive(Clone, Default)]
pub struct Session {
    cancel: Cancel,
    shared: Arc<Mutex<Shared>>,
}

#[derive(Default)]
struct Shared {
    page: Option<String>,
    code: Option<String>,
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel_token(&self) -> Cancel {
        self.cancel.clone()
    }

    /// Kullanıcının sayfadan kopyaladığı kodu programa iletir.
    pub fn send_code(&self, code: String) {
        // Araya kaçan satır sonu, programa iki ayrı yanıt gibi görünürdü.
        let code: String = code.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect();
        if !code.is_empty() {
            self.lock().code = Some(code);
        }
    }

    /// Tarayıcı kendiliğinden açılmadıysa açılacak adres.
    pub fn page(&self) -> Option<String> {
        self.lock().page.clone()
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn check(&self) -> Result<()> {
        if self.cancel.load(Ordering::Relaxed) { Err(Error::Cancelled) } else { Ok(()) }
    }
}

/// Bağlantının dış koşulları. Testler sahte programların klasörünü ve kısa süreleri buradan verir.
#[doc(hidden)]
pub struct Setup {
    /// `None`: bilgisayarın gerçek arama yolu.
    pub path: Option<OsString>,
    pub login_timeout: Duration,
    pub install_timeout: Duration,
}

impl Default for Setup {
    fn default() -> Self {
        Self { path: None, login_timeout: LOGIN_TIMEOUT, install_timeout: INSTALL_TIMEOUT }
    }
}

impl Setup {
    fn path(&self) -> OsString {
        self.path.clone().unwrap_or_else(search_path)
    }

    fn find(&self, provider: Provider, session: &Session) -> Option<Cli> {
        Cli::find(provider, &self.path()).map(|cli| cli.with_cancel(session.cancel_token()))
    }
}

/// Gerekirse kurar, giriş yaptırır ve programın bildirdiği son durumu döndürür.
///
/// Bağlanmanın nasıl yapılacağı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// Program kurulu değilse dur ve bildir.
    Installed,
    /// Kullanıcı kurulumu ekranda onayladı: gerekirse kur.
    Install,
    /// Oturum düşmüş: girişli görünse de yeniden giriş yaptır.
    Again,
}

/// Giriş bitene kadar sürer; arayüz iş parçacığında çağrılmaz. [`How::Install`] yalnızca kullanıcı
/// ekranda onayladıysa verilir.
pub fn connect(provider: Provider, how: How, session: &Session, on_step: &dyn Fn(Step)) -> Result<Status> {
    connect_with(&Setup::default(), provider, how, session, on_step)
}

#[doc(hidden)]
pub fn connect_with(
    setup: &Setup,
    provider: Provider,
    how: How,
    session: &Session,
    on_step: &dyn Fn(Step),
) -> Result<Status> {
    let _turn = take_turn(session)?;
    let cli = match setup.find(provider, session) {
        Some(cli) => cli,
        None if how != How::Install => return Err(Error::NotInstalled),
        None => {
            on_step(Step::Installing);
            run_installer(setup, provider, session)?;
            setup
                .find(provider, session)
                .ok_or_else(|| Error::InstallFailed("kurulan program bulunamadı".into()))?
        }
    };
    let status = cli.status();
    session.check()?;
    // Oturum düştüğünde program hâlâ "girişli" diyebilir; o zaman söze bakılmadan giriş açılır.
    if status.signed_in && how != How::Again {
        return Ok(status);
    }
    on_step(Step::Opening);
    let result = log_in(setup, provider, &cli, how, session, on_step);
    // Giriş bitti; adres ve kod bellekte gereğinden uzun kalmasın.
    *session.lock() = Shared::default();
    result
}

/// Programın kendi çıkış komutunu çalıştırır ve son durumu döndürür. Oturum programındır: aynı
/// programı terminalde kullanan da çıkmış olur.
pub fn sign_out(provider: Provider) -> Result<Status> {
    sign_out_with(&Setup::default(), provider)
}

#[doc(hidden)]
pub fn sign_out_with(setup: &Setup, provider: Provider) -> Result<Status> {
    let session = Session::new();
    // Giriş sürerken çıkılmasın; ikisi aynı kaydı yazar.
    let _turn = take_turn(&session)?;
    let cli = setup.find(provider, &session).ok_or(Error::NotInstalled)?;
    let output = run(cli.logout(), "", LOGOUT_TIMEOUT, &session.cancel).map_err(|error| match error {
        Error::Timeout(_) => Error::SignOutFailed("program zamanında yanıt vermedi".into()),
        other => other,
    })?;
    // Çıkış koduna değil duruma bakılır: "zaten çıkılmış" da hata koduyla dönebilir.
    let status = cli.status();
    if status.signed_in {
        return Err(Error::SignOutFailed(explain(&output.stderr, &output.stdout, &[])));
    }
    Ok(status)
}

/// Aynı anda tek bağlantı: iki giriş aynı yerel geri dönüş kapısını (Codex'te 1455) ister.
///
/// Kilit hemen vazgeçmez, çünkü "iptal et, ötekini dene" sırasında eski süreç hâlâ kapanıyor olabilir.
fn take_turn(session: &Session) -> Result<MutexGuard<'static, ()>> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let started = Instant::now();
    loop {
        session.check()?;
        match ONE_AT_A_TIME.try_lock() {
            Ok(turn) => return Ok(turn),
            Err(TryLockError::Poisoned(turn)) => return Ok(turn.into_inner()),
            Err(TryLockError::WouldBlock) if started.elapsed() > PREVIOUS_ENDS => {
                return Err(Error::ConnectFailed("başka bir bağlantı sürüyor".into()));
            }
            Err(TryLockError::WouldBlock) => thread::sleep(TICK),
        }
    }
}

/// Resmî kurulum betiğini önce dosyaya indirir, tam indiyse çalıştırır. Doğrudan boruya
/// verilseydi, bağlantı koptuğunda betiğin yarısı çalışmış olabilirdi.
fn run_installer(setup: &Setup, provider: Provider, session: &Session) -> Result<()> {
    let failed = |why: &str| Error::InstallFailed(why.to_string());
    let started = Instant::now();
    let folder = tempfile::tempdir()?;
    let script = folder.path().join(if cfg!(windows) { "install.ps1" } else { "install.sh" });
    let path = setup.path();

    let source = install_info(provider).source;
    let (download, mut execute) = if cfg!(windows) {
        let mut download = powershell();
        // Adres ve dosya yolu komut metnine katılmaz, ortam değişkeniyle gider: kullanıcı adındaki
        // kesme işareti komutu bozmasın.
        download
            .args(["-Command", "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; [Net.ServicePointManager]::SecurityProtocol = 'Tls12'; Invoke-WebRequest -UseBasicParsing -Uri $env:TUTOD_FROM -OutFile $env:TUTOD_TO"])
            .env("TUTOD_FROM", source)
            .env("TUTOD_TO", &script);
        let mut execute = powershell();
        execute.arg("-File").arg(&script);
        (download, execute)
    } else {
        let mut download = Command::new(program_in(&path, "curl"));
        // Yönlendirme olsa da yalnızca https.
        download
            .args(["--proto", "=https", "--proto-redir", "=https", "-fsSL", "-o"])
            .arg(&script)
            .arg(source);
        let shell = if provider == Provider::Claude { "bash" } else { "sh" };
        let mut execute = Command::new(program_in(&path, shell));
        execute.arg(&script);
        (download, execute)
    };
    // Codex'in betiği sonda "şimdi başlatayım mı" diye sorar; bu değişken soruları kapatır.
    execute.env("CODEX_NON_INTERACTIVE", "1");

    let step = |mut command: Command| {
        command.env("PATH", &path).current_dir(folder.path());
        let left = setup.install_timeout.saturating_sub(started.elapsed());
        run(command, "", left, &session.cancel).map_err(|error| match error {
            Error::Timeout(_) => failed("zamanında bitmedi"),
            other => other,
        })
    };
    if !step(download)?.success {
        return Err(failed("indirilemedi, internet bağlantısını denetle"));
    }
    // Otel ağı gibi yerler her adrese bir web sayfasıyla yanıt verir; onu betik sanmayalım.
    let text = std::fs::read_to_string(&script).map_err(|_| failed("indirilen dosya okunamadı"))?;
    let text = text.trim_start_matches('\u{feff}').trim_start();
    if text.is_empty() || text.starts_with('<') {
        return Err(failed("indirilen dosya beklenen kurulum değil"));
    }
    let output = step(execute)?;
    if output.success { Ok(()) } else { Err(failed(&explain(&output.stderr, &output.stdout, &[]))) }
}

fn powershell() -> Command {
    let mut command = Command::new("powershell.exe");
    command.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass"]);
    command
}

/// Bulunamazsa yalın ad kalır; hatayı işletim sistemi verir.
fn program_in(path: &OsString, name: &str) -> PathBuf {
    std::env::split_paths(path).map(|f| f.join(name)).find(|f| f.is_file()).unwrap_or_else(|| name.into())
}

fn log_in(
    setup: &Setup,
    provider: Provider,
    cli: &Cli,
    how: How,
    session: &Session,
    on_step: &dyn Fn(Step),
) -> Result<Status> {
    let mut command = cli.login();
    own_group(&mut command);
    let mut running = Running::start(command)?;
    let started = Instant::now();
    let mut shown = None;
    let mut codes: Vec<String> = Vec::new();

    let success = loop {
        // Erken `return`de `running` düşer ve süreci alt süreçleriyle kapatır.
        session.check()?;
        if let Some(status) = running.exited()? {
            break status.success();
        }
        if started.elapsed() > setup.login_timeout {
            return Err(Error::ConnectTimeout);
        }

        let text = format!("{}\n{}", running.stdout.text(), running.stderr.text());
        let page = sign_in_page(provider, &text);
        let step = Step::Waiting { page: page.is_some(), code: asks_code(provider, &text) };
        let known = page.is_some() || step == Step::Waiting { page: false, code: true };
        if shown != Some(step) && (known || started.elapsed() > QUIET_START) {
            // Önce adres, sonra olay: düğme göründüğünde adres hazır olsun.
            session.lock().page = page;
            on_step(step);
            shown = Some(step);
        }

        let code = session.lock().code.take();
        if let (Some(code), Some(stdin)) = (code, running.stdin.as_mut()) {
            // Program tam bu sırada kapandıysa sonucu çıkış kodu söyler.
            let _ = writeln!(stdin, "{code}").and_then(|()| stdin.flush());
            codes.push(code);
        }
        thread::sleep(TICK);
    };

    // Çıkış kodu tek başına yetmez: gerçekten girişli mi, programın kendisine sorulur.
    let status = cli.status();
    session.check()?;
    // Yeniden girişte eski oturum hâlâ "girişli" görünür; o zaman giriş komutu da başarılı olmalı.
    if status.signed_in && (success || how != How::Again) {
        return Ok(status);
    }
    if success {
        return Err(Error::ConnectFailed("program girişi doğrulamadı".into()));
    }
    running.wait_for_output();
    Err(Error::ConnectFailed(explain(&running.stderr.text(), &running.stdout.text(), &codes)))
}

/// Claude, kod isterken satırı bitirmeden bekler. Codex'in tarayıcı akışında kod yoktur.
fn asks_code(provider: Provider, text: &str) -> bool {
    provider == Provider::Claude && text.to_lowercase().contains("paste code")
}

/// Çıktıdaki ilk uygun giriş adresi.
///
/// Bu adres kullanıcının tarayıcısında açılacağı için yalnızca https ve sağlayıcının kendi alan
/// adları kabul edilir; başka bir şey yazılmışsa yok sayılır.
fn sign_in_page(provider: Provider, text: &str) -> Option<String> {
    let owners: &[&str] = match provider {
        Provider::Claude => &["claude.com", "claude.ai", "anthropic.com"],
        Provider::Chatgpt => &["openai.com", "chatgpt.com"],
    };
    text.match_indices("https://").find_map(|(start, scheme)| {
        let rest = &text[start..];
        // Bitiş işareti yoksa adresin yarısı gelmiş olabilir; sonraki bakış beklenir.
        let end = rest.find(|c: char| c.is_whitespace() || c.is_control() || "\"'<>`".contains(c))?;
        let url = &rest[..end];
        let after = &url[scheme.len()..];
        // `@`, `:` ve `\` burada kalır ve hiçbir sahibe uymaz: `https://claude.ai@kotu.com` geçemez.
        let host = after.split(['/', '?', '#']).next()?.to_ascii_lowercase();
        let clean = host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        let owned = owners
            .iter()
            .any(|owner| host.strip_suffix(owner).is_some_and(|sub| sub.is_empty() || sub.ends_with('.')));
        (clean && owned).then(|| url.to_string())
    })
}

/// Programın son sözünü ekranda gösterilebilir hâle getirir: adres, e-posta, kod ve uzun anahtarlar çıkar.
fn explain(stderr: &str, stdout: &str, codes: &[String]) -> String {
    let clean = |text: &str| {
        let text = without_colors(text);
        let line = text.lines().rev().map(str::trim).find(|line| !line.is_empty())?.to_string();
        // "Şu komutu çalıştır" diyen satır, terminal bilmeyen birine yardım etmez.
        if ["`", "claude auth", "codex login", "curl "].iter().any(|command| line.contains(command)) {
            return None;
        }
        let words: Vec<_> = line
            .split_whitespace()
            .filter(|word| {
                !word.contains("://") && !word.contains('@') && word.chars().count() <= LONGEST_WORD
            })
            .filter(|word| !codes.iter().any(|code| word.contains(code.as_str())))
            .collect();
        let short: String = words.join(" ").chars().take(200).collect();
        (!short.is_empty()).then_some(short)
    };
    clean(stderr).or_else(|| clean(stdout)).unwrap_or_else(|| "program bir açıklama vermedi".into())
}

/// Terminal renk ve bağlantı kodlarını atar (`ESC [ 31 m`, `ESC ] 8 ;; adres BEL`).
fn without_colors(text: &str) -> String {
    let mut clean = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            if c == '\n' || !c.is_control() {
                clean.push(c);
            }
            continue;
        }
        match chars.next() {
            Some('[') => while chars.next().is_some_and(|c| !('@'..='~').contains(&c)) {},
            Some(']') => while chars.next().is_some_and(|c| c != '\u{7}' && c != '\u{1b}') {},
            _ => {}
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_providers_own_https_pages_are_accepted() {
        let page = |text: &str| sign_in_page(Provider::Claude, text);
        let good = "visit: https://claude.com/cai/oauth/authorize?code=true&x=1\nPaste";
        assert_eq!(page(good).as_deref(), Some("https://claude.com/cai/oauth/authorize?code=true&x=1"));
        assert!(page("https://platform.claude.com/a ").is_some());
        for bad in [
            "https://evil.com/claude.com ",
            "https://notclaude.com/ ",
            "https://claude.com.evil.com/ ",
            "https://claude.com@evil.com/ ",
            "https://evil.com\\.claude.com/ ",
            "https://claude.com:8443/ ",
            "http://claude.com/ ",
            "https://auth.openai.com/ ",
        ] {
            assert_eq!(page(bad), None, "{bad}");
        }
        // Yabancı adres atlanır, arkasındaki uygun olan alınır.
        assert!(page("https://evil.com/ https://claude.ai/login\n").unwrap().ends_with("claude.ai/login"));
        // Sonu gelmemiş adres henüz verilmez.
        assert_eq!(page("https://claude.com/cai/oau"), None);
        let codex = "http://localhost:1455\nhttps://auth.openai.com/oauth/authorize?a=b\n";
        assert!(sign_in_page(Provider::Chatgpt, codex).unwrap().starts_with("https://auth.openai.com/"));
    }

    #[test]
    fn error_text_carries_no_address_code_or_key() {
        let key = "k".repeat(60);
        let line = format!(
            "\u{1b}[31mLogin failed\u{1b}[0m at https://claude.com/x?s=1 for ABC#1 biri@example.com {key}\n\n"
        );
        assert_eq!(explain(&line, "", &["ABC#1".into()]), "Login failed at for");
        assert_eq!(explain("", "Run `claude auth login`", &[]), "program bir açıklama vermedi");
    }
}
