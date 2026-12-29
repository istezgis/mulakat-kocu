//! Mentorun davranışı: önce sahte bir modelle, sonra sahte bir komut satırı programıyla.

use std::cell::RefCell;
use std::collections::VecDeque;

use coach_core::Coach;
use coach_core::content::Bank;
use coach_core::level::Level;
use coach_core::model::{Body, Lang, Video};
use coach_core::store::Store;
use coach_core::view::Known;
use coach_mentor::links::Links;
use coach_mentor::{Error, Model, Result, Task, Web, questions, talk};
use rand::SeedableRng;
use rand::rngs::StdRng;
use serde_json::{Value, json};

/// Sırayla hazır yanıt veren model. Kendisine ne sorulduğunu da saklar.
///
/// `RefCell`: `complete` yalnızca `&self` alır ama listeyi değiştirmemiz gerekir. RefCell,
/// "tek seferde tek değiştiren" kuralını derlemede değil çalışırken denetler.
struct FakeModel {
    replies: RefCell<VecDeque<Reply>>,
    asked: RefCell<Vec<(String, Web, Value)>>,
}

type Reply = Box<dyn Fn(&str) -> Value>;

impl FakeModel {
    fn new(replies: Vec<Reply>) -> Self {
        Self { replies: RefCell::new(replies.into()), asked: RefCell::default() }
    }
}

impl Model for FakeModel {
    fn name(&self) -> &'static str {
        "Claude"
    }

    fn complete(&self, prompt: &str, schema: &Value, task: Task) -> Result<Value> {
        let web = task.web();
        self.asked.borrow_mut().push((prompt.to_string(), web, schema.clone()));
        let reply = self.replies.borrow_mut().pop_front().ok_or(Error::NoMentor)?;
        Ok(reply(prompt))
    }
}

/// Yalnızca adresinde "good" geçen bağlantılar var sayılır.
struct FakeLinks;

impl Links for FakeLinks {
    fn video(&self, url: &str) -> Option<Video> {
        self.page_exists(url).then(|| Video { url: url.into(), title: "T".into(), channel: "C".into() })
    }
    fn page_exists(&self, url: &str) -> bool {
        url.contains("good")
    }
    fn page_text(&self, _: &str) -> Option<String> {
        None
    }
}

fn draft(q: &str, link: &str) -> Value {
    json!({
        "topic": "sql", "concept": "Join Order", "q": q, "code": "", "answer": "RIGHT",
        "wrong": [{"t": "w1", "why": "y"}, {"t": "w2", "why": "y"}, {"t": "w3", "why": "y"}],
        "explain": "e", "mentor": "m", "source_url": link, "video_url": link
    })
}

/// İstemdeki `question` numaralı sorunun içinde RIGHT şıkkının numarası.
fn right_option(prompt: &str, question: usize) -> usize {
    let block = prompt.split(&format!("Question {question}:")).nth(1).unwrap();
    let line = block.lines().find(|line| line.ends_with(") RIGHT")).unwrap();
    line.split(')').next().unwrap().parse().unwrap()
}

fn brief() -> coach_core::view::Brief {
    Coach::new(Store::in_memory().unwrap()).unwrap().brief(18, 0).unwrap()
}

#[test]
fn only_questions_that_survive_the_blind_review_are_kept() {
    let model = FakeModel::new(vec![
        Box::new(
            |_| json!({"questions": [draft("ok", "good"), draft("mismatch", "good"), draft("unsound", "x"), draft("skipped", "x")]}),
        ),
        Box::new(|prompt| {
            let wrong = right_option(prompt, 2) % 4 + 1;
            json!({"answers": [
                {"question": 1, "option": right_option(prompt, 1), "sound": true, "copy": false, "level": "medium"},
                {"question": 2, "option": wrong, "sound": true, "copy": false, "level": "medium"},
                {"question": 3, "option": right_option(prompt, 3), "sound": false, "copy": false, "level": "medium"},
                {"question": 9, "option": 0, "sound": true, "copy": false, "level": "medium"}
            ]})
        }),
    ]);
    let kept = questions::write(&model, &FakeLinks, &brief(), 42, &mut StdRng::seed_from_u64(1)).unwrap();

    assert_eq!(kept.iter().map(|q| q.q.as_str()).collect::<Vec<_>>(), ["ok"]);
    assert_eq!((kept[0].id.as_str(), kept[0].concept()), ("gen-42-1", "join-order"));
    let origin = kept[0].origin.as_ref().unwrap();
    assert!(origin.author == "Claude" && origin.video.is_some() && origin.source.is_some());

    // İkinci istem yanıtı ele vermemeli.
    let asked = model.asked.borrow();
    assert!(!asked[1].0.contains("explain") && !asked[1].0.to_lowercase().contains("answer:"));
    // Üretilen soru çekirdeğin denetiminden de geçmeli.
    let mut coach = Coach::new(Store::in_memory().unwrap()).unwrap();
    coach.add_question(kept[0].clone()).unwrap();
}

/// İstenen seviye özetteki konudan gelir ve denetçiye söylenmez; iki adımlık fark elenir.
#[test]
fn a_question_far_from_its_level_is_dropped() {
    let mut brief = brief();
    brief.topics.iter_mut().for_each(|topic| topic.level = Level::Easy);
    let model = FakeModel::new(vec![
        Box::new(|_| json!({"questions": [draft("same", ""), draft("near", ""), draft("far", "")]})),
        Box::new(|prompt| {
            let answers: Vec<Value> = ["easy", "medium", "hard"]
                .iter()
                .enumerate()
                .map(|(index, level)| {
                    let option = right_option(prompt, index + 1);
                    json!({"question": index + 1, "option": option, "sound": true, "copy": false, "level": level})
                })
                .collect();
            json!({ "answers": answers })
        }),
    ]);
    let kept = questions::write(&model, &FakeLinks, &brief, 1, &mut StdRng::seed_from_u64(1)).unwrap();
    let kept: Vec<_> = kept.iter().map(|question| (question.q.as_str(), question.level)).collect();
    assert_eq!(kept, [("same", Some(Level::Easy)), ("near", Some(Level::Easy))]);
    let asked = model.asked.borrow();
    assert!(asked[0].0.contains(r#""level":"easy""#) && !asked[1].0.contains(r#""level":"easy""#));
}

/// Denetçi var olan soruları görür; onların aynısı olan soru, doğru çözülse de elenir.
#[test]
fn a_copy_of_an_existing_question_is_dropped() {
    let mut brief = brief();
    brief.topics.retain(|topic| topic.id == "sql" || topic.id == "rust");
    brief.topics.iter_mut().find(|topic| topic.id == "sql").unwrap().vary = vec!["lock-ordering".into()];
    let model = FakeModel::new(vec![
        Box::new(
            |_| json!({"review": {"lock-ordering": draft("new", "")}, "questions": [draft("same again", "")]}),
        ),
        Box::new(|prompt| {
            let answers: Vec<Value> = [false, true]
                .iter()
                .enumerate()
                .map(|(index, copy)| {
                    let option = right_option(prompt, index + 1);
                    json!({"question": index + 1, "option": option, "sound": true, "copy": copy, "level": "medium"})
                })
                .collect();
            json!({ "answers": answers })
        }),
    ]);
    let kept = questions::write(&model, &FakeLinks, &brief, 1, &mut StdRng::seed_from_u64(1)).unwrap();
    // Model "Join Order" yazdı; tekrarı istenen kavramın etiketi yine de bizimkidir.
    assert_eq!(
        kept.iter().map(|q| (q.q.as_str(), q.concept())).collect::<Vec<_>>(),
        [("new", "lock-ordering")]
    );

    let asked = model.asked.borrow();
    assert!(
        asked[0].0.contains(r#""vary":["lock-ordering"]"#)
            && asked[0].0.contains(r#""composite-index-order""#)
    );
    let required = &asked[0].2["properties"]["review"]["required"];
    assert_eq!(required, &json!(["lock-ordering"]));
    let of = |id: &str| &brief.topics.iter().find(|topic| topic.id == id).unwrap().existing[0].q;
    // Yalnızca yazılan soruların konusu gönderilir.
    assert!(
        asked[1].0.contains(&serde_json::to_string(of("sql")).unwrap()) && !asked[1].0.contains(of("rust"))
    );
}

#[test]
fn the_checker_sees_every_question_of_the_same_concept_and_only_the_closest_others() {
    let mut brief = brief();
    brief.topics.retain(|topic| topic.id == "sql");
    let known = |concept: &str, q: String| Known { concept: Some(concept.into()), q };
    brief.topics[0].existing = (0..30)
        .map(|number| known("other", format!("Unrelated matter {number}")))
        .chain((0..9).map(|number| known("join-order", format!("Bambaşka sözler {number}"))))
        .collect();
    let model = FakeModel::new(vec![
        Box::new(|_| json!({"questions": [draft("new", "")]})),
        Box::new(|_| json!({"answers": []})),
    ]);
    questions::write(&model, &FakeLinks, &brief, 1, &mut StdRng::seed_from_u64(1)).unwrap();
    let asked = model.asked.borrow();
    assert_eq!(asked[1].0.matches("Bambaşka sözler").count(), 9);
    assert_eq!(asked[1].0.matches("Unrelated matter").count(), 0);
    // Yazana giden özette aynı kavram bir kez, soru metni hiç geçmez.
    assert_eq!(asked[0].0.matches("join-order").count(), 1);
    assert!(!asked[0].0.contains("Bambaşka"));
}

#[test]
fn unverified_links_are_dropped() {
    let model = FakeModel::new(vec![
        Box::new(|_| json!({"questions": [draft("ok", "invented")]})),
        Box::new(
            |p| json!({"answers": [{"question": 1, "option": right_option(p, 1), "sound": true, "copy": false, "level": "medium"}]}),
        ),
    ]);
    let kept = questions::write(&model, &FakeLinks, &brief(), 1, &mut StdRng::seed_from_u64(1)).unwrap();
    let origin = kept[0].origin.as_ref().unwrap();
    assert_eq!((&origin.source, &origin.video), (&None, &None));
}

#[test]
fn a_reply_that_stays_malformed_is_an_error_after_one_more_try() {
    let bad = || -> Reply { Box::new(|_| json!({"questions": "?"})) };
    let model = FakeModel::new(vec![bad(), bad(), bad()]);
    let result = questions::write(&model, &FakeLinks, &brief(), 1, &mut StdRng::seed_from_u64(1));
    assert_eq!(result.unwrap_err().code(), "bad_output");
    assert_eq!(model.asked.borrow().len(), 2);
}

#[test]
fn one_malformed_reply_is_asked_again() {
    let bank = Bank::embedded(Lang::En).unwrap();
    let good: Reply = Box::new(|_| json!({"answer": "because", "video_url": ""}));
    let model = FakeModel::new(vec![Box::new(|_| json!({"nothing": 1})), good]);
    assert_eq!(
        talk::ask(&model, &FakeLinks, &bank.questions[0], "why?", Lang::En).unwrap().answer,
        "because"
    );
}

#[test]
fn asking_the_mentor_gives_context_and_returns_the_reply() {
    let bank = Bank::embedded(Lang::En).unwrap();
    let question = bank.questions.iter().find(|q| matches!(q.body, Body::Choice { .. })).unwrap();
    let model = FakeModel::new(vec![Box::new(|_| json!({"answer": "because", "video_url": "good"}))]);
    let reply = talk::ask(&model, &FakeLinks, question, "why?", Lang::En).unwrap();
    assert!(reply.answer == "because" && reply.video.is_some());
    let prompt = &model.asked.borrow()[0].0;
    assert!(prompt.contains(&question.q) && prompt.contains("why?"));
}

/// Gerçek Claude ve Codex yerine, onların biçiminde yanıt veren küçük kabuk betikleri.
#[cfg(unix)]
mod fake_programs {
    use super::*;
    use coach_mentor::cli::{Cli, Provider};
    use std::ffi::OsString;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Mutex, MutexGuard, PoisonError};
    use tempfile::TempDir;

    /// Linux, o an yazılmakta olan bir dosyayı çalıştırmaz ("Text file busy"). Testler paralel
    /// koştuğu için bir testin yeni açtığı süreç, diğerinin yazdığı dosyayı açık tutabiliyor.
    /// Bu kilit, sahte programlı testleri sıraya sokar.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    fn take_turn() -> MutexGuard<'static, ()> {
        // Kilidi tutan test çökmüşse bile sıradaki devam etsin.
        ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn install(name: &str, script: &str) -> (TempDir, OsString) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(name);
        std::fs::write(&file, format!("#!/bin/sh\n{script}")).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = format!("{}:/usr/bin:/bin", folder.path().display()).into();
        (folder, path)
    }

    #[test]
    fn claude_is_called_safely_and_its_structured_reply_is_read() {
        let _turn = take_turn();
        let (_folder, path) = install(
            "claude",
            r#"
if [ "$1" = auth ]; then echo '{"loggedIn":true,"authMethod":"claude.ai"}'; exit 0; fi
case "$*" in *--safe-mode*"--tools WebSearch"*--json-schema*) ;; *) echo "bad args" >&2; exit 2;; esac
printf '{"is_error":false,"result":"","structured_output":{"heard":"%s"}}' "$(cat)"
"#,
        );
        let cli = Cli::find(Provider::Claude, &path).unwrap();
        assert!(cli.status().signed_in);
        assert_eq!(cli.status().method.as_deref(), Some("claude.ai"));
        assert_eq!(cli.complete("merhaba", &json!({}), Task::Write).unwrap()["heard"], "merhaba");
    }

    #[test]
    fn claude_error_text_reaches_the_user() {
        let _turn = take_turn();
        let (_folder, path) = install(
            "claude",
            r#"cat >/dev/null; echo '{"is_error":true,"result":"Usage limit reached"}'; exit 1"#,
        );
        let cli = Cli::find(Provider::Claude, &path).unwrap();
        let error = cli.complete("x", &json!({}), Task::Grade).unwrap_err();
        assert!(error.to_string().contains("Usage limit reached"));
    }

    #[test]
    fn codex_reads_the_schema_file_and_writes_the_reply_file() {
        let _turn = take_turn();
        let (_folder, path) = install(
            "codex",
            r#"
if [ "$1" = login ]; then echo "Logged in using ChatGPT" >&2; exit 0; fi
while [ $# -gt 0 ]; do
  case "$1" in --output-schema) schema=$2;; --output-last-message) reply=$2;; esac
  shift
done
printf '{"heard":"%s","schema":%s}' "$(cat)" "$(cat "$schema")" > "$reply"
"#,
        );
        let cli = Cli::find(Provider::Chatgpt, &path).unwrap();
        assert_eq!(cli.status().method.as_deref(), Some("Logged in using ChatGPT"));
        let reply = cli.complete("selam", &json!({"type": "object"}), Task::Write).unwrap();
        assert_eq!((&reply["heard"], &reply["schema"]["type"]), (&json!("selam"), &json!("object")));
    }

    /// Kullanıcının config.toml'undaki eski model adını taklit eder: dosya okunursa istek düşer.
    #[test]
    fn an_old_model_name_in_the_codex_settings_is_not_used() {
        let _turn = take_turn();
        let (_folder, path) = install(
            "codex",
            r#"
cat >/dev/null
case " $* " in *" --ignore-user-config "*) ;; *) echo "ERROR: The 'old' model is not supported" >&2; exit 1;; esac
while [ $# -gt 0 ]; do case "$1" in --output-last-message) echo '{"ok":true}' > "$2";; esac; shift; done
"#,
        );
        let cli = Cli::find(Provider::Chatgpt, &path).unwrap();
        assert_eq!(cli.complete("x", &json!({}), Task::Grade).unwrap()["ok"], true);
    }

    #[test]
    fn a_codex_that_does_not_know_the_option_still_works() {
        let _turn = take_turn();
        let (_folder, path) = install(
            "codex",
            r#"
cat >/dev/null
case " $* " in *" --ignore-user-config "*) echo "error: unexpected argument '--ignore-user-config' found" >&2; exit 2;; esac
while [ $# -gt 0 ]; do case "$1" in --output-last-message) echo '{"ok":true}' > "$2";; esac; shift; done
"#,
        );
        let cli = Cli::find(Provider::Chatgpt, &path).unwrap();
        assert_eq!(cli.complete("x", &json!({}), Task::Grade).unwrap()["ok"], true);
    }

    /// Her hata türü için programın gerçek sözü. Sınır ve oturum hatası yinelenmez; bağlantı
    /// hatası bir kez, model hatası bir kez de adsız denenir.
    #[test]
    fn every_failure_has_its_kind_and_only_connection_errors_are_retried() {
        let _turn = take_turn();
        for (line, code, calls) in [
            ("ERROR: You've hit your usage limit. Try again later.", "limit", 1),
            ("ERROR: unexpected status 401 Unauthorized", "signed_out", 1),
            ("ERROR: The 'x' model is not supported when using Codex", "model", 2),
            ("ERROR: stream disconnected before completion", "offline", 2),
            ("ERROR: brand new trouble", "failed", 1),
        ] {
            let (folder, path) = install(
                "codex",
                &format!(
                    "cat >/dev/null; echo x >> \"$(dirname \"$0\")/calls\"; echo \"{line}\" >&2; exit 1"
                ),
            );
            let error = Cli::find(Provider::Chatgpt, &path)
                .unwrap()
                .complete("x", &json!({}), Task::Grade)
                .unwrap_err();
            assert_eq!(error.code(), code);
            assert_eq!(error.detail(), line.trim_start_matches("ERROR: "));
            let made = std::fs::read_to_string(folder.path().join("calls")).unwrap().lines().count();
            assert_eq!(made, calls, "{line}");
        }
    }

    #[test]
    fn a_short_connection_loss_is_not_noticed() {
        let _turn = take_turn();
        let (_folder, path) = install(
            "codex",
            r#"
cat >/dev/null
tried="$(dirname "$0")/tried"
if [ ! -f "$tried" ]; then : > "$tried"; echo "ERROR: error sending request" >&2; exit 1; fi
while [ $# -gt 0 ]; do case "$1" in --output-last-message) echo '{"ok":true}' > "$2";; esac; shift; done
"#,
        );
        let cli = Cli::find(Provider::Chatgpt, &path).unwrap();
        assert_eq!(cli.complete("x", &json!({}), Task::Grade).unwrap()["ok"], true);
    }

    #[test]
    fn a_half_written_reply_is_not_shown_as_a_detail() {
        let _turn = take_turn();
        let (_folder, path) = install("codex", "cat >/dev/null; echo 'gizli belge metni'; exit 1");
        let error =
            Cli::find(Provider::Chatgpt, &path).unwrap().complete("x", &json!({}), Task::Grade).unwrap_err();
        assert_eq!((error.code(), error.detail().as_str()), ("failed", ""));
    }

    #[test]
    fn signed_out_or_missing_programs_are_reported() {
        let _turn = take_turn();
        let (_folder, path) = install("codex", "echo 'Not logged in' >&2; exit 1");
        assert!(!Cli::find(Provider::Chatgpt, &path).unwrap().status().signed_in);
        assert!(Cli::find(Provider::Claude, &"/yok".into()).is_none());
    }
}
