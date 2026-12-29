//! Uygulama içi kurulum ve giriş: tamamen sahte kabuk programlarıyla.
//! Gerçek claude, codex, curl, ağ ya da tarayıcı kullanılmaz.
#![cfg(unix)]

use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use coach_mentor::cli::{Cli, Provider, Status};
use coach_mentor::connect::{How, Session, Setup, Step, connect_with, install_info};
use coach_mentor::{Error, Model, Result, Task};
use serde_json::json;
use tempfile::TempDir;

/// Nedeni `mentor.rs`te: Linux yazılmakta olan dosyayı çalıştırmaz.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Sahte bilgisayar: programlar `bin` içinde, "oturum" ise `signed-in` adlı boş bir dosya.
struct Computer {
    folder: TempDir,
    setup: Setup,
    _turn: MutexGuard<'static, ()>,
}

/// Durum sorusunu yanıtlar, `login` için verilen betiği çalıştırır.
fn claude(login: &str) -> String {
    format!(
        r#"
if [ "$2" = status ]; then
  if [ -f "$HERE/signed-in" ]; then echo '{{"loggedIn":true,"authMethod":"claude.ai"}}'; exit 0; fi
  echo '{{"loggedIn":false}}'; exit 1
fi
[ "$*" = "auth login" ] || exit 9
{login}
"#
    )
}

const PAGE: &str = "https://claude.com/cai/oauth/authorize?state=secret";

impl Computer {
    fn new() -> Self {
        let turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = tempfile::tempdir().unwrap();
        let bin = folder.path().join("bin");
        fs::create_dir(&bin).unwrap();
        let path = OsString::from(format!("{}:/usr/bin:/bin", bin.display()));
        let long = Duration::from_secs(20);
        let computer = Self {
            folder,
            setup: Setup { path: Some(path), login_timeout: long, install_timeout: long },
            _turn: turn,
        };
        // Bir test yanlışlıkla ağa çıkmasın: gerçek curl'ün önünde hep sahtesi durur.
        computer.program("curl", "exit 6");
        computer
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn program(&self, name: &str, script: &str) {
        write_program(&self.file("bin").join(name), self.folder.path(), script);
    }

    /// `curl` yerine geçer: adresi kaydeder, `installer` dosyasını indirilmiş gibi yazar.
    fn installer(&self, script: &str) {
        fs::write(self.file("installer"), script).unwrap();
        self.program(
            "curl",
            r#"
while [ $# -gt 1 ]; do [ "$1" = -o ] && to=$2; shift; done
echo "$1" > "$HERE/asked"
cp "$HERE/installer" "$to""#,
        );
    }

    fn connect(&self, provider: Provider, how: How, session: &Session) -> (Result<Status>, Vec<Step>) {
        let steps = RefCell::new(Vec::new());
        let result = connect_with(&self.setup, provider, how, session, &|step| steps.borrow_mut().push(step));
        (result, steps.into_inner())
    }
}

fn write_program(file: &Path, here: &Path, script: &str) {
    fs::write(file, format!("#!/bin/sh\nHERE='{}'\n{script}", here.display())).unwrap();
    fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Betiğin `pid` dosyasına yazdığı süreç hâlâ çalışıyor mu? Kapanması için kısa süre tanınır.
fn still_running(file: &Path) -> bool {
    let pid = fs::read_to_string(file).unwrap();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(3) {
        if !Command::new("/bin/kill").args(["-0", pid.trim()]).output().unwrap().status.success() {
            return false;
        }
        thread::sleep(Duration::from_millis(50));
    }
    true
}

#[test]
fn browser_approval_ends_in_a_verified_sign_in() {
    let computer = Computer::new();
    computer.program(
        "claude",
        &claude(&format!("echo 'visit: {PAGE}'; sleep 1; : > \"$HERE/signed-in\"; echo 'Login successful.'")),
    );
    let session = Session::new();
    let (status, steps) = computer.connect(Provider::Claude, How::Installed, &session);
    let status = status.unwrap();
    assert!(status.installed && status.signed_in);
    assert_eq!(status.method.as_deref(), Some("claude.ai"));
    assert_eq!(steps, [Step::Opening, Step::Waiting { page: true, code: false }]);
    assert_eq!(session.page(), None, "adres işi bitince silinir");
}

/// Oturum düşünce program kendini hâlâ girişli sanabilir; yeniden bağlanmak girişi yine de açar.
#[test]
fn connecting_again_signs_in_even_if_the_program_says_it_is() {
    let computer = Computer::new();
    fs::write(computer.file("signed-in"), "").unwrap();
    computer.program("claude", &claude(&format!("echo 'visit: {PAGE}'; : > \"$HERE/again\"")));
    let (status, steps) = computer.connect(Provider::Claude, How::Again, &Session::new());
    assert!(status.unwrap().signed_in && steps[0] == Step::Opening);
    assert!(computer.file("again").exists());

    computer.program("claude", &claude("echo 'Login failed' >&2; exit 1"));
    let (status, _) = computer.connect(Provider::Claude, How::Again, &Session::new());
    assert_eq!(status.unwrap_err().code(), "connect_failed");
}

#[test]
fn already_signed_in_returns_at_once() {
    let computer = Computer::new();
    computer.program("claude", &claude("exit 9"));
    fs::write(computer.file("signed-in"), "").unwrap();
    let (status, steps) = computer.connect(Provider::Claude, How::Install, &Session::new());
    assert!(status.unwrap().signed_in && steps.is_empty());
}

#[test]
fn codex_uses_its_own_commands_and_address() {
    let computer = Computer::new();
    computer.program(
        "codex",
        r#"
if [ "$*" = "login status" ]; then [ -f "$HERE/signed-in" ] && echo "Logged in using ChatGPT" && exit 0; exit 1; fi
[ "$*" = login ] || exit 9
echo "Starting local login server on http://localhost:1455." >&2
echo "https://auth.openai.com/oauth/authorize?state=x" >&2
sleep 1; : > "$HERE/signed-in""#,
    );
    let (status, steps) = computer.connect(Provider::Chatgpt, How::Installed, &Session::new());
    assert_eq!(status.unwrap().method.as_deref(), Some("Logged in using ChatGPT"));
    assert_eq!(steps, [Step::Opening, Step::Waiting { page: true, code: false }]);
}

#[test]
fn the_code_from_the_page_reaches_the_program() {
    let computer = Computer::new();
    // Gerçek programdaki gibi: soru satırı bitmeden stdin beklenir.
    computer.program(
        "claude",
        &claude(&format!(
            "echo 'visit: {PAGE}'; printf 'Paste code here if prompted > '; read code; \
             [ \"$code\" = 'abc#1' ] && : > \"$HERE/signed-in\""
        )),
    );
    let session = Session::new();
    let steps = RefCell::new(Vec::new());
    let page = RefCell::new(None);
    let status = connect_with(&computer.setup, Provider::Claude, How::Installed, &session, &|step| {
        steps.borrow_mut().push(step);
        if step == (Step::Waiting { page: true, code: true }) {
            *page.borrow_mut() = session.page();
            session.send_code("  abc#1\n".into());
        }
    });
    assert!(status.unwrap().signed_in);
    assert_eq!(page.into_inner().as_deref(), Some(PAGE));
    assert_eq!(steps.borrow().last(), Some(&Step::Waiting { page: true, code: true }));
}

#[test]
fn cancelling_closes_the_program_and_its_children() {
    let computer = Computer::new();
    computer.program(
        "claude",
        &claude(&format!("sleep 60 & echo $! > \"$HERE/pid\"; echo 'visit: {PAGE}'; wait")),
    );
    let session = Session::new();
    let started = Instant::now();
    let result = connect_with(&computer.setup, Provider::Claude, How::Installed, &session, &|step| {
        if matches!(step, Step::Waiting { .. }) {
            session.cancel_token().store(true, Ordering::Relaxed);
        }
    });
    assert_eq!(result.unwrap_err().code(), "cancelled");
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(!still_running(&computer.file("pid")));
}

#[test]
fn login_gives_up_when_time_is_over() {
    let mut computer = Computer::new();
    computer.setup.login_timeout = Duration::from_millis(800);
    computer.program("claude", &claude("sleep 60 & echo $! > \"$HERE/pid\"; wait"));
    let (result, _) = computer.connect(Provider::Claude, How::Installed, &Session::new());
    assert_eq!(result.unwrap_err().code(), "connect_timeout");
    assert!(!still_running(&computer.file("pid")));
}

#[test]
fn a_foreign_address_is_never_offered() {
    let computer = Computer::new();
    computer
        .program("claude", &claude("echo 'visit: https://claude.com.evil.example/login'; sleep 3; exit 1"));
    let session = Session::new();
    let pages = RefCell::new(Vec::new());
    let result = connect_with(&computer.setup, Provider::Claude, How::Installed, &session, &|step| {
        pages.borrow_mut().push((step, session.page()));
    });
    let error = result.unwrap_err();
    assert_eq!(error.code(), "connect_failed");
    assert!(!error.to_string().contains("evil"));
    let waiting = Step::Waiting { page: false, code: false };
    assert_eq!(pages.into_inner(), [(Step::Opening, None), (waiting, None)]);
}

#[test]
fn failures_explain_themselves_without_secrets() {
    let computer = Computer::new();
    computer.program("claude", &claude(&format!("echo 'Access denied, see {PAGE}' >&2; exit 1")));
    let error =
        computer.connect(Provider::Claude, How::Installed, &Session::new()).0.unwrap_err().to_string();
    assert!(error.contains("Access denied") && !error.contains("secret"), "{error}");

    // "Başarılı" diye kapanan ama oturum açmayan programa inanılmaz.
    computer.program("claude", &claude("echo 'Login successful.'"));
    let error = computer.connect(Provider::Claude, How::Installed, &Session::new()).0.unwrap_err();
    assert_eq!(error.code(), "connect_failed");
}

#[test]
fn nothing_is_installed_without_consent() {
    let computer = Computer::new();
    computer.installer("exit 0");
    let (result, steps) = computer.connect(Provider::Claude, How::Installed, &Session::new());
    assert_eq!(result.unwrap_err().code(), "not_installed");
    assert!(steps.is_empty() && !computer.file("asked").exists());
}

#[test]
fn installs_from_the_official_address_and_then_signs_in() {
    for (provider, name) in [(Provider::Claude, "claude"), (Provider::Chatgpt, "codex")] {
        let computer = Computer::new();
        // Kurulan program: durum sorusuna dosyaya bakarak, girişe dosyayı yazarak yanıt verir.
        let ready = computer.file("ready");
        write_program(
            &ready,
            computer.folder.path(),
            r#"
case "$*" in
  *status*) [ -f "$HERE/signed-in" ] && echo '{"loggedIn":true}' && exit 0; exit 1;;
  *) : > "$HERE/signed-in";;
esac"#,
        );
        let target = computer.file("bin").join(name);
        computer.installer(&format!(
            "[ \"$CODEX_NON_INTERACTIVE\" = 1 ] || exit 3\ncp '{}' '{}'\n",
            ready.display(),
            target.display()
        ));
        let (status, steps) = computer.connect(provider, How::Install, &Session::new());
        assert!(status.unwrap().signed_in);
        assert_eq!(steps[..2], [Step::Installing, Step::Opening]);
        assert_eq!(fs::read_to_string(computer.file("asked")).unwrap().trim(), install_info(provider).source);
    }
}

#[test]
fn a_broken_download_or_installer_is_reported() {
    let mut computer = Computer::new();
    let fails = |computer: &Computer| {
        let error = computer.connect(Provider::Claude, How::Install, &Session::new()).0.unwrap_err();
        assert_eq!(error.code(), "install_failed");
        error.to_string()
    };
    fails(&computer); // sahte curl hata verir
    computer.installer("<html>Otel ağına hoş geldiniz</html>");
    fails(&computer);
    computer.installer("echo 'No space left on device' >&2; exit 1");
    assert!(fails(&computer).contains("No space left"));
    computer.installer("exit 0"); // "bitti" der ama program ortada yok
    fails(&computer);
    computer.setup.install_timeout = Duration::from_millis(600);
    computer.installer("sleep 60");
    fails(&computer);
}

#[test]
fn a_second_connection_waits_for_the_first_to_end() {
    let computer = Computer::new();
    computer.program("claude", &claude(&format!("echo 'visit: {PAGE}'; sleep 60")));
    let first = Session::new();
    let (setup, session) = (&computer.setup, first.clone());
    thread::scope(|scope| {
        let (started, waiting) = std::sync::mpsc::channel();
        let running = scope.spawn(move || {
            connect_with(setup, Provider::Claude, How::Installed, &session, &|_| {
                let _ = started.send(());
            })
        });
        waiting.recv().unwrap();
        let error =
            connect_with(setup, Provider::Claude, How::Installed, &Session::new(), &|_| {}).unwrap_err();
        assert_eq!(error.code(), "connect_failed");

        // İlki iptal edilince sıradaki artık girebilir.
        first.cancel_token().store(true, Ordering::Relaxed);
        fs::write(computer.file("signed-in"), "").unwrap();
        assert!(
            connect_with(setup, Provider::Claude, How::Installed, &Session::new(), &|_| {})
                .unwrap()
                .signed_in
        );
        assert!(matches!(running.join().unwrap(), Err(Error::Cancelled)));
    });
}

#[test]
fn a_long_answer_can_be_cancelled() {
    let computer = Computer::new();
    computer.program("claude", "sleep 60 & echo $! > \"$HERE/pid\"; wait");
    let session = Session::new();
    let cancel = session.cancel_token();
    let cli = Cli::find(Provider::Claude, computer.setup.path.as_ref().unwrap()).unwrap();
    let cli = cli.with_cancel(cancel.clone());
    let pid = computer.file("pid");
    let written = pid.clone();
    thread::spawn(move || {
        while fs::read_to_string(&written).unwrap_or_default().is_empty() {
            thread::sleep(Duration::from_millis(20));
        }
        cancel.store(true, Ordering::Relaxed);
    });
    let error = cli.complete("x", &json!({}), Task::Grade).unwrap_err();
    assert_eq!(error.code(), "cancelled");
    assert!(!still_running(&pid));
}

#[test]
fn steps_have_the_shape_the_screen_expects() {
    let json = |step: Step| serde_json::to_value(step).unwrap();
    assert_eq!(json(Step::Installing), json!({"step": "installing"}));
    assert_eq!(
        json(Step::Waiting { page: true, code: false }),
        json!({"step": "waiting", "page": true, "code": false})
    );
}
