//! Hesap, kalan kullanım, çıkış ve token sayımı: tamamen sahte programlarla.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use coach_core::usage::Tokens;
use coach_mentor::cli::{Cli, Provider};
use coach_mentor::connect::{Setup, sign_out_with};
use coach_mentor::{Model, Web};
use serde_json::json;
use tempfile::TempDir;

/// Nedeni `mentor.rs`te: Linux yazılmakta olan dosyayı çalıştırmaz.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct Computer {
    folder: TempDir,
    _turn: MutexGuard<'static, ()>,
}

impl Computer {
    /// Betik içinde `$HERE` programın klasörüdür.
    fn with(name: &str, script: &str) -> Self {
        let turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(name);
        fs::write(&file, format!("#!/bin/sh\nHERE='{}'\n{script}", folder.path().display())).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        Self { folder, _turn: turn }
    }

    fn path(&self) -> std::ffi::OsString {
        format!("{}:/usr/bin:/bin", self.folder.path().display()).into()
    }

    fn cli(&self, provider: Provider) -> Cli {
        Cli::find(provider, &self.path()).unwrap()
    }

    fn setup(&self) -> Setup {
        let long = Duration::from_secs(20);
        Setup { path: Some(self.path()), login_timeout: long, install_timeout: long }
    }
}

const STATUS: &str =
    r#"{"loggedIn":true,"authMethod":"claude.ai","email":"biri@example.com","subscriptionType":"max"}"#;

fn claude(version: &str, usage: &str) -> String {
    format!(
        r#"
case "$1" in
  auth) echo '{STATUS}';;
  --version) echo '{version} (Claude Code)';;
  -p) echo asked >> "$HERE/asked"; [ "$(cat)" = /usage ] || exit 3; printf '%s' '{usage}';;
esac"#
    )
}

const USAGE: &str = r#"{"local_command":"usage","result":"You are using your subscription\n\nCurrent session: 4% used · resets 7pm (Europe/Istanbul)\nCurrent week (all models): 10% used · resets Jan 1, 2027 at 7am (Europe/Istanbul)\nCurrent week (Opus): 0% used\n\nWhat is contributing: a lot"}"#;

#[test]
fn claude_tells_the_account_and_every_limit() {
    let computer = Computer::with("claude", &claude("2.1.319", USAGE));
    let account = computer.cli(Provider::Claude).account().unwrap();
    assert!(account.signed_in);
    assert_eq!((account.email.as_deref(), account.plan.as_deref()), (Some("biri@example.com"), Some("max")));
    let limits: Vec<_> = account
        .limits
        .iter()
        .map(|l| (l.minutes.unwrap(), l.model.as_deref(), l.used_percent, l.resets_text.as_deref()))
        .collect();
    let week = Some("Jan 1, 2027 at 7am");
    assert_eq!(
        limits,
        [(300, None, 4.0, Some("7pm")), (10080, None, 10.0, week), (10080, Some("Opus"), 0.0, None)]
    );
}

#[test]
fn an_older_claude_is_never_asked_for_its_usage() {
    let computer = Computer::with("claude", &claude("2.1.318", USAGE));
    let account = computer.cli(Provider::Claude).account().unwrap();
    assert!(account.email.is_some() && account.limits.is_empty());
    assert!(!computer.folder.path().join("asked").exists(), "soru modele gidip hak harcayabilirdi");
}

#[test]
fn numbers_written_by_the_model_are_not_taken_for_limits() {
    let reply = r#"{"result":"Current session: 99% used"}"#;
    let computer = Computer::with("claude", &claude("2.1.319", reply));
    assert!(computer.cli(Provider::Claude).account().unwrap().limits.is_empty());
}

#[test]
fn missing_fields_and_a_closed_session_are_not_errors() {
    let computer = Computer::with("claude", r#"echo '{"loggedIn":true}'"#);
    let account = computer.cli(Provider::Claude).account().unwrap();
    assert!(account.signed_in && account.email.is_none() && account.plan.is_none());
    drop(computer);
    let computer = Computer::with("claude", r#"echo '{"loggedIn":false}'; exit 1"#);
    assert!(!computer.cli(Provider::Claude).account().unwrap().signed_in);
}

/// Gerçek sunucu gibi açık kalır; soruları sırayla okur, araya bildirim yazar.
fn codex_server(account: &str, limits: &str) -> String {
    format!(
        r#"
[ "$1" = app-server ] || exit 9
while read -r line; do
  case "$line" in
    *'"initialize"'*) echo '{{"id":1,"result":{{}}}}'; echo '{{"method":"configWarning"}}';;
    *account/read*) echo '{account}';;
    *rateLimits*) echo '{limits}';;
  esac
done"#
    )
}

#[test]
fn codex_tells_the_account_and_both_windows() {
    let script = codex_server(
        r#"{"id":2,"result":{"account":{"type":"chatgpt","email":"biri@example.com","planType":"plus"}}}"#,
        r#"{"id":3,"result":{"rateLimits":{"primary":{"usedPercent":2,"windowDurationMins":300,"resetsAt":1798404946},"secondary":{"usedPercent":0,"windowDurationMins":10080,"resetsAt":null}}}}"#,
    );
    let computer = Computer::with("codex", &script);
    let account = computer.cli(Provider::Chatgpt).account().unwrap();
    assert_eq!((account.email.as_deref(), account.plan.as_deref()), (Some("biri@example.com"), Some("plus")));
    let limits: Vec<_> =
        account.limits.iter().map(|l| (l.minutes.unwrap(), l.used_percent, l.resets_at)).collect();
    assert_eq!(limits, [(300, 2.0, Some(1_798_404_946)), (10080, 0.0, None)]);
}

#[test]
fn codex_without_an_account_or_limits_says_so() {
    let error = r#"{"id":3,"error":{"code":1,"message":"no"}}"#;
    let computer = Computer::with("codex", &codex_server(r#"{"id":2,"result":{"account":null}}"#, error));
    let account = computer.cli(Provider::Chatgpt).account().unwrap();
    assert!(!account.signed_in && account.limits.is_empty());
}

#[test]
fn an_old_codex_without_the_server_still_reports_its_session() {
    let script =
        r#"[ "$1" = login ] && { echo "Logged in using ChatGPT"; exit 0; }; echo "unrecognized" >&2; exit 2"#;
    let computer = Computer::with("codex", script);
    let account = computer.cli(Provider::Chatgpt).account().unwrap();
    assert!(account.signed_in && account.email.is_none() && account.limits.is_empty());
}

#[test]
fn signing_out_runs_the_programs_own_command() {
    let script = r#"
case "$*" in
  logout) : > "$HERE/out";;
  "login status") [ ! -f "$HERE/out" ];;
  *) exit 9;;
esac"#;
    let computer = Computer::with("codex", script);
    assert!(computer.cli(Provider::Chatgpt).status().signed_in);
    let status = sign_out_with(&computer.setup(), Provider::Chatgpt).unwrap();
    assert!(status.installed && !status.signed_in);
}

#[test]
fn a_failed_sign_out_is_reported_with_the_programs_words() {
    let script = format!(
        r#"[ "$2" = status ] && {{ echo '{STATUS}'; exit 0; }}; echo "keychain is locked" >&2; exit 1"#
    );
    let computer = Computer::with("claude", &script);
    let error = sign_out_with(&computer.setup(), Provider::Claude).unwrap_err();
    assert_eq!((error.code(), error.detail().as_str()), ("sign_out_failed", "keychain is locked"));
    assert_eq!(sign_out_with(&computer.setup(), Provider::Chatgpt).unwrap_err().code(), "not_installed");
}

type Seen = Arc<Mutex<Vec<(Option<Tokens>, bool)>>>;

fn counted(cli: Cli) -> (Cli, Seen) {
    let seen = Seen::default();
    let sink = Arc::clone(&seen);
    (cli.with_meter(Arc::new(move |tokens, failed| sink.lock().unwrap().push((tokens, failed)))), seen)
}

#[test]
fn every_try_is_counted_even_the_failed_ones() {
    let script = r#"
cat >/dev/null
if [ ! -f "$HERE/tried" ]; then
  : > "$HERE/tried"
  echo "WARNING: something else" >&2
  echo '{"type":"error","message":"Reconnecting"}'
  echo '{"type":"turn.failed","error":{"message":"stream disconnected before completion"}}'
  exit 1
fi
while [ $# -gt 0 ]; do case "$1" in --output-last-message) echo '{"ok":true}' > "$2";; esac; shift; done
echo '{"type":"turn.completed","usage":{"input_tokens":100,"cached_input_tokens":40,"output_tokens":9}}'"#;
    let computer = Computer::with("codex", script);
    let (cli, seen) = counted(computer.cli(Provider::Chatgpt));
    assert_eq!(cli.complete("x", &json!({}), Web::Off).unwrap()["ok"], true);
    let tokens = Tokens { input: 60, cached: 40, output: 9 };
    assert_eq!(*seen.lock().unwrap(), [(None, true), (Some(tokens), false)]);
}

#[test]
fn a_failed_claude_reply_keeps_its_token_count() {
    let script = r#"cat >/dev/null; echo '{"is_error":true,"result":"odd","usage":{"input_tokens":5,"output_tokens":1}}'; exit 1"#;
    let computer = Computer::with("claude", script);
    let (cli, seen) = counted(computer.cli(Provider::Claude));
    cli.complete("x", &json!({}), Web::Off).unwrap_err();
    assert_eq!(*seen.lock().unwrap(), [(Some(Tokens { input: 5, cached: 0, output: 1 }), true)]);
}

#[test]
fn an_old_codex_that_knows_neither_option_still_works() {
    let script = r#"
cat >/dev/null
for option in --json --ignore-user-config; do
  case " $* " in *" $option "*) echo "error: unexpected argument '$option' found" >&2; exit 2;; esac
done
while [ $# -gt 0 ]; do case "$1" in --output-last-message) echo '{"ok":true}' > "$2";; esac; shift; done"#;
    let computer = Computer::with("codex", script);
    let (cli, seen) = counted(computer.cli(Provider::Chatgpt));
    assert_eq!(cli.complete("x", &json!({}), Web::Off).unwrap()["ok"], true);
    assert_eq!(*seen.lock().unwrap(), [(None, false)]);
}
