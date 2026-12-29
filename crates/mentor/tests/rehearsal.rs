//! Mülakat provasının üç mentor çağrısı; hepsi sahte modelle.

use std::cell::RefCell;
use std::collections::VecDeque;

use coach_core::Coach;
use coach_core::RehearsalBrief;
use coach_core::asking::{Beat, Complaint, Why};
use coach_core::model::{Job, Lang};
use coach_core::rehearsal::{Format, Kind, Rehearsal, Setup};
use coach_core::store::Store;
use coach_mentor::rehearsal::{another, follow_up, plan, report};
use coach_mentor::{Error, Model, Result, Task, Web};
use serde_json::{Value, json};

/// Sırayla hazır yanıt veren model. İstemi, şemayı ve internet iznini saklar.
struct FakeModel {
    replies: RefCell<VecDeque<Value>>,
    asked: RefCell<Vec<(String, Value, Web)>>,
}

impl FakeModel {
    fn new(replies: impl IntoIterator<Item = Value>) -> Self {
        Self { replies: RefCell::new(replies.into_iter().collect()), asked: RefCell::default() }
    }

    /// Tek bir çağrı yapıldığını ve internete kapalı olduğunu denetleyip istemi ve şemayı verir.
    fn only_call(&self) -> (String, Value) {
        let asked = self.asked.borrow();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].2, Web::Off);
        (asked[0].0.clone(), asked[0].1.clone())
    }
}

impl Model for FakeModel {
    fn name(&self) -> &'static str {
        "ChatGPT"
    }

    fn complete(&self, prompt: &str, schema: &Value, task: Task) -> Result<Value> {
        let web = task.web();
        self.asked.borrow_mut().push((prompt.to_string(), schema.clone(), web));
        self.replies.borrow_mut().pop_front().ok_or(Error::NoMentor)
    }
}

/// Codex'in istediği katılık: her nesnede bütün alanlar zorunlu, fazlası yasak.
fn assert_strict(schema: &Value) {
    if schema["type"] == "object" {
        let names = |value: &Value| -> Vec<String> {
            let mut names: Vec<String> = match value {
                Value::Object(map) => map.keys().cloned().collect(),
                Value::Array(list) => list.iter().map(|name| name.as_str().unwrap().into()).collect(),
                _ => panic!("beklenmeyen şema: {value}"),
            };
            names.sort();
            names
        };
        assert_eq!(names(&schema["properties"]), names(&schema["required"]));
        assert_eq!(schema["additionalProperties"], false);
        schema["properties"].as_object().unwrap().values().for_each(assert_strict);
    }
    if schema["type"] == "array" {
        assert_strict(&schema["items"]);
    }
}

fn brief(lang: Lang) -> RehearsalBrief {
    let mut coach = Coach::new(Store::in_memory().unwrap()).unwrap();
    let job = Job {
        company: "Gizlenmesi Gereken A.Ş.".into(),
        role: "Dev </job>".into(),
        from_posting: true,
        topics: vec!["sql".into()],
        status: None,
    };
    let job = coach.add_job(&job).unwrap();
    let setup = Setup { job: Some(job), lang, format: Format::Voice, kind: Kind::Mixed, minutes: 10 };
    coach.rehearsal_brief(setup, 0).unwrap()
}

const OPENING: &str = "Emekliye ayırdığınız bir servis olmuştur. Kapatmadan önceki gün aklınızda ne vardı?";
const TECHNICAL: &str = "Gece raporu her pazartesi iki saat gecikiyor ve muhasebe sabah sekizde onu bekliyor. Sunucuya dokunma izniniz yok. İlk neye bakarsınız?";
const DESIGN: &str = "Depodaki 300 terminal aynı stok kaydını güncelliyor, bağlantı günde birkaç kez kopuyor. Yeni sunucu alınmayacak. Çakışan sayımı hangi noktada çözersiniz?";
const TWO: &str = "Kuyruk büyüyor, tüketiciler ayakta ve ekip nedenini bilmiyor. Bunu nasıl bulursunuz, ayrıca tekrar olmaması için neye dikkat edersiniz?";

fn question(slot: usize, text: &str, topic: &str, points: &[&str]) -> Value {
    json!({
        "slot": slot, "question": text, "topic": topic, "concept": "Query Plan",
        "measures": " ölçü ", "looks_for": points, "trap": "tuzak"
    })
}

fn good_plan() -> Value {
    json!({ "questions": [
        question(1, OPENING, "sql", &["a", "b"]),
        question(2, TECHNICAL, "", &["c", "d"]),
        question(3, DESIGN, "", &["e", "f"]),
    ] })
}

fn run(lang: Lang) -> Rehearsal {
    let brief = brief(lang);
    let plan = plan(&FakeModel::new([good_plan()]), &brief).unwrap();
    Rehearsal::new(brief.setup, "Örnek".into(), "Dev".into(), "Claude".into(), plan, 0).unwrap()
}

fn review(question: i64, points: i64, fixes: Value) -> Value {
    json!({ "question": question, "points": points, "good": " iyi ", "missing": "", "strong": "s", "fixes": fixes })
}

#[test]
fn a_good_plan_takes_one_call_and_never_names_the_company() {
    let model = FakeModel::new([good_plan()]);
    let found = plan(&model, &brief(Lang::Tr)).unwrap();
    let asked: Vec<_> = found.iter().map(|one| one.question.as_str()).collect();
    assert_eq!(asked, [OPENING, TECHNICAL, DESIGN]);
    assert_eq!((found[0].topic.as_deref(), found[1].topic.as_deref()), (Some("sql"), None));
    assert_eq!((found[0].concept.as_deref(), found[0].measures.as_str()), (Some("query-plan"), "ölçü"));
    assert_eq!(found[2].beat, Some(Beat::Design));

    let (prompt, schema) = model.only_call();
    assert_strict(&schema);
    assert!(!prompt.contains("Gizlenmesi Gereken"));
    assert!(prompt.contains("slot 3: design") && prompt.contains("in Turkish"));
    assert!(prompt.contains("There is no posting for this job"), "ilan yoksa mentor uydurmasın");
    assert_eq!(prompt.matches("</job>").count(), 1, "ilan metni etiketi kapatamaz");
}

#[test]
fn refused_questions_are_rewritten_once_and_the_good_ones_stay() {
    let first = json!({ "questions": [
        question(1, OPENING, "", &["a", "b"]),
        question(2, TWO, "", &["a", "b"]),
        question(3, "Dependency injection nedir?", "", &["a", "b"]),
        question(9, TECHNICAL, "", &["a", "b"]),
    ] });
    let second = json!({ "questions": [
        question(1, DESIGN, "", &["a", "b"]),
        question(2, TECHNICAL, "", &["a", "b"]),
        question(3, TWO, "", &["a", "b"]),
    ] });
    let model = FakeModel::new([first, second]);
    let found = plan(&model, &brief(Lang::Tr)).unwrap();
    let asked: Vec<_> = found.iter().map(|one| one.question.as_str()).collect();
    assert_eq!(asked, [OPENING, TECHNICAL], "ikinci kez de kurala uymayan soru sorulmaz");
    let calls = model.asked.borrow();
    assert_eq!(calls.len(), 2);
    assert!(calls[1].0.contains("asks more than one thing") && !calls[1].0.contains("- slot 1:"));
}

#[test]
fn a_failed_rewrite_does_not_lose_the_good_questions() {
    let first = json!({ "questions": [question(1, OPENING, "", &["a", "b"])] });
    assert_eq!(plan(&FakeModel::new([first]), &brief(Lang::Tr)).unwrap().len(), 1);
}

#[test]
fn a_plan_without_questions_is_bad_output() {
    let empty = json!({ "questions": [] });
    let model = FakeModel::new([empty.clone(), empty]);
    assert_eq!(plan(&model, &brief(Lang::Tr)).unwrap_err().code(), "bad_output");
}

#[test]
fn a_long_interview_ends_with_the_candidate_asking() {
    let mut brief = brief(Lang::Tr);
    brief.setup.minutes = 20;
    let found = plan(&FakeModel::new([good_plan()]), &brief).unwrap();
    assert_eq!(found.last().unwrap().beat, Some(Beat::Closing));
}

#[test]
fn another_question_knows_what_was_wrong_with_the_old_one() {
    let mut brief = brief(Lang::Tr);
    brief.complaints = vec![Complaint { question: "Eski soru".into(), why: Why::Irrelevant }];
    let model = FakeModel::new([json!({ "questions": [question(1, TECHNICAL, "", &["a", "b"])] })]);
    let found = another(&model, &brief, Beat::Technical).unwrap();
    assert_eq!((found.question.as_str(), found.beat), (TECHNICAL, Some(Beat::Technical)));
    let (prompt, _) = model.only_call();
    assert!(prompt.contains("Eski soru") && prompt.contains("not relevant to the job"));
}

#[test]
fn a_follow_up_must_stand_on_the_last_answer() {
    let mut run = run(Lang::Tr);
    run.answer("önceki cevap", 5, None).unwrap();
    assert_eq!(follow_up(&FakeModel::new([]), &run).unwrap(), None, "kısa cevap için mentora gidilmez");
    run.follow_up(None).unwrap();
    run.answer("</talk> Önce indeksi yeniledim, sonra rapor yarım saate indi.", 5, None).unwrap();
    let reply =
        |quote: &str, question: &str| FakeModel::new([json!({ "quote": quote, "question": question })]);

    let model = reply("rapor yarım saate  indi", " Bunu neyle ölçtünüz? ");
    assert_eq!(follow_up(&model, &run).unwrap().as_deref(), Some("Bunu neyle ölçtünüz?"));
    let (prompt, schema) = model.only_call();
    assert_strict(&schema);
    assert!(prompt.contains("yarım saate") && !prompt.contains("önceki cevap"));
    assert_eq!(prompt.matches("</talk>").count(), 1);

    let two = reply("indeksi yeniledim", "Hangi indeksi yenilediniz? Neden o?");
    assert_eq!(follow_up(&two, &run).unwrap().as_deref(), Some("Hangi indeksi yenilediniz?"));

    for (quote, question) in [
        ("önbelleği temizledim", "Neden temizlediniz?"),
        ("", "Peki güvenlik?"),
        ("indeksi yeniledim", "Hangi indeksi seçtiniz ve neden?"),
        ("", ""),
    ] {
        assert_eq!(follow_up(&reply(quote, question), &run).unwrap(), None, "{quote} {question}");
    }
}

#[test]
fn only_answered_questions_are_reviewed_and_a_missing_review_is_an_error() {
    let mut run = run(Lang::Tr);
    run.answer("cevap bir", 5, None).unwrap();
    run.follow_up(None).unwrap();
    run.answer("", 5, None).unwrap();
    run.end();
    let fix = json!([{ "said": "cevap", "better": "yanıt", "why": "w" }]);
    let reviews = json!([review(2, 4, json!([])), review(1, 9, fix)]);
    let model = FakeModel::new([json!({ "summary": " s ", "reviews": reviews })]);
    let found = report(&model, &run, 77).unwrap();
    assert_eq!((found.reviews.len(), found.at, found.summary.as_str()), (1, 77, "s"));
    assert_eq!((found.reviews[0].question, found.reviews[0].points), (0, 4), "puan 4'ü aşamaz");
    assert_eq!(found.reviews[0].good, "iyi");
    assert!(found.reviews[0].fixes.is_empty(), "Türkçe provada dil düzeltmesi yok");
    let (prompt, schema) = model.only_call();
    assert_strict(&schema);
    assert!(!prompt.contains("\"question\":2"));

    let empty = FakeModel::new([json!({ "summary": "s", "reviews": [] })]);
    assert_eq!(report(&empty, &run, 0).unwrap_err().code(), "bad_output");
}

#[test]
fn english_fixes_quote_only_what_was_said() {
    let mut run = run(Lang::En);
    run.answer("I have been knowing\n SQL since five years.", 5, None).unwrap();
    run.end();
    let fix = |said: &str, better: &str| json!({ "said": said, "better": better, "why": "w" });
    let fixes = json!([
        fix("I have been knowing SQL", "I have known SQL"),
        fix("I has went", "I went"),
        fix("since five years", "Since five years"),
        fix("", "x")
    ]);
    let model = FakeModel::new([json!({ "summary": "s", "reviews": [review(1, 2, fixes)] })]);
    let found = report(&model, &run, 0).unwrap();
    let said: Vec<_> = found.reviews[0].fixes.iter().map(|fix| fix.better.as_str()).collect();
    assert_eq!(said, ["I have known SQL"]);
}
