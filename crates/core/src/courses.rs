//! Eğitimler: uygulamayla gelen yollar, modüller, dersler ve sınavlar.
//!
//! İçerik `content/courses/` içindedir ve önceden yazılmıştır; hiçbir ders o an üretilmez.
//! Yol (AI Engineer) → modül (RAG) → ders → slayt. Aynı modül birden çok yolda durabilir, bir kez bitirilir.
//!
//! Soru kimlikleri içerikteki yerden türer (`exam:rag:2`). Bir soruyu silip sırayı kaydırma, yerine yenisini yaz;
//! yoksa eski yanıt başka soruya ait görünür.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use rand::Rng;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::mastery::State;
use crate::schedule::REST;

/// Sınavı geçmek için gereken doğru oranı, yüzde.
pub const PASS: usize = 80;
/// Okuma hızı, dakikada sözcük. Dersin süresi bundan hesaplanır.
const WORDS_A_MINUTE: usize = 120;
/// Dersin sonundaki soru ve şemaya bakmak için eklenen süre, dakika.
const THINKING: usize = 2;

macro_rules! module_files {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../content/courses/tr/", $name, ".json")))),*]
    };
}

/// Yeni modül: dosyasını koy, adını buraya ve `paths.json` içindeki yola yaz.
const MODULES: &[(&str, &str)] = module_files![
    "python-ai",
    "llm-core",
    "prompt",
    "search",
    "rag",
    "agents",
    "evals",
    "multimodal",
    "ai-security",
    "responsible",
    "finetune",
    "llmops",
    "fullstack",
    "data",
    "stats",
    "ml-core",
    "models",
    "metrics",
    "deep",
    "forecasting",
    "scale-ml",
    "mlops",
    "discovery",
    "integration",
    "pilot",
    "field",
    "model-arch",
    "system-arch",
    "agent-arch",
    "platform-arch",
];
const PATHS: &str = include_str!("../content/courses/tr/paths.json");

// ---- Dosyadaki biçim ----

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Path {
    pub id: String,
    pub title: String,
    /// Yol bitince çözebileceğin iş.
    pub goal: String,
    pub modules: Vec<String>,
    /// Yol sonu sınavı: birden çok modülü birleştiren saha olayları.
    pub exam: Vec<Ask>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub title: String,
    pub goal: String,
    pub lessons: Vec<Lesson>,
    pub lab: Lab,
    pub exam: Vec<Ask>,
    pub sources: Vec<Source>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub id: String,
    pub title: String,
    pub slides: Vec<Slide>,
    /// Ders biter bitmez sorulan tek soru.
    pub check: Ask,
}

/// Tek ekran: bir şema ve ona bakarak anlatılan birkaç cümle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slide {
    pub title: String,
    pub visual: Visual,
    pub say: Vec<Say>,
}

/// Anlatılan parça ve o sırada şemada işaretlenen yer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Say {
    pub t: String,
    #[serde(default)]
    pub on: Option<String>,
}

/// Şema türleri. Her parçanın bir kimliği vardır, anlatım onu işaretler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Visual {
    /// Soldan sağa, satır satır akış. `back`: sondan başa dönen adımın adı.
    Flow {
        rows: Vec<Vec<Part>>,
        #[serde(default)]
        back: Option<String>,
    },
    /// Üst üste katmanlar.
    Layers {
        items: Vec<Part>,
    },
    /// Yan yana seçenekler.
    Compare {
        columns: Vec<Column>,
    },
    Bars {
        unit: String,
        bars: Vec<Bar>,
    },
    /// `marks`: kimlik → ilk ve son satır (1'den başlar).
    Code {
        code: String,
        marks: HashMap<String, (usize, usize)>,
    },
    Table {
        head: Vec<String>,
        rows: Vec<Row>,
    },
    /// Kavramsal eğriler; noktalar 0 ile 100 arasında.
    Curve {
        x: String,
        y: String,
        lines: Vec<Line>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub id: String,
    pub t: String,
    #[serde(default)]
    pub s: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Column {
    pub id: String,
    pub t: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bar {
    pub id: String,
    pub t: String,
    pub v: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub id: String,
    pub cells: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub id: String,
    pub t: String,
    pub points: Vec<(f64, f64)>,
}

impl Visual {
    /// Anlatımın işaretleyebileceği kimlikler.
    fn ids(&self) -> Vec<&str> {
        match self {
            Visual::Flow { rows, .. } => rows.iter().flatten().map(|part| part.id.as_str()).collect(),
            Visual::Layers { items } => items.iter().map(|part| part.id.as_str()).collect(),
            Visual::Compare { columns } => columns.iter().map(|column| column.id.as_str()).collect(),
            Visual::Bars { bars, .. } => bars.iter().map(|bar| bar.id.as_str()).collect(),
            Visual::Code { marks, .. } => marks.keys().map(String::as_str).collect(),
            Visual::Table { rows, .. } => rows.iter().map(|row| row.id.as_str()).collect(),
            Visual::Curve { lines, .. } => lines.iter().map(|line| line.id.as_str()).collect(),
        }
    }
}

/// Tek doğru cevaplı soru. Her yanlış şıkkın gerekçesi vardır.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    pub q: String,
    #[serde(default)]
    pub code: Option<String>,
    pub answer: String,
    /// Şık ve neden yanlış olduğu.
    pub wrong: Vec<(String, String)>,
    pub explain: String,
}

/// Kendi bilgisayarında yapılacak iş. Deneyim izleyerek değil, bunu bozup düzelterek kazanılır.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lab {
    pub task: String,
    /// Bitti sayılması için görülmesi gerekenler.
    pub done: Vec<String>,
    /// Bilerek bozup nedenini bulacağın arıza.
    pub fault: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub title: String,
    pub url: String,
}

// ---- Arayüze giden biçim ----

#[derive(Debug, Serialize)]
pub struct PathView {
    pub id: String,
    pub title: String,
    pub goal: String,
    pub modules: Vec<ModuleView>,
    pub exam: ExamView,
}

#[derive(Debug, Serialize)]
pub struct ModuleView {
    pub id: String,
    pub title: String,
    pub goal: String,
    /// `Unmeasured`: henüz başlanmadı.
    pub state: State,
    pub lessons: Vec<LessonRow>,
    pub exam: ExamView,
    pub lab: Lab,
    pub lab_done: bool,
    pub sources: Vec<Source>,
}

#[derive(Debug, Serialize)]
pub struct LessonRow {
    pub id: String,
    pub title: String,
    pub minutes: usize,
    pub done: bool,
    /// Yarıda bırakıldı; kaldığı yerden sürer.
    pub started: bool,
}

#[derive(Debug, Serialize)]
pub struct ExamView {
    /// `exam:rag` ya da `final:ai-engineer`.
    pub id: String,
    pub questions: usize,
    /// Bir kez geçildiyse geçilmiş kalır.
    pub passed: bool,
    /// Yarıda bırakıldı; verilen yanıtlar duruyor.
    pub started: bool,
    pub last: Option<Grade>,
}

/// Bir sınavın son sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Grade {
    pub correct: usize,
    pub total: usize,
    pub at: i64,
}

#[derive(Debug, Serialize)]
pub struct LessonView {
    pub id: String,
    pub title: String,
    pub module: String,
    pub slides: Vec<Slide>,
    /// Ders başlamadan sorulan eski soru: önceki derslerden, en çok unutulmuş olabilecek olan.
    pub recall: Option<AskView>,
    pub check: AskView,
}

/// Doğru cevabı taşımaz; cevap ancak yanıttan sonra gider.
#[derive(Debug, Serialize)]
pub struct AskView {
    pub id: String,
    /// Sorunun geldiği modül.
    pub module: String,
    pub q: String,
    pub code: Option<String>,
    pub options: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Verdict {
    pub id: String,
    pub q: String,
    pub picked: String,
    pub correct: bool,
    pub answer: String,
    /// Seçilen şık yanlışsa neden yanlış olduğu.
    pub why: Option<String>,
    pub explain: String,
}

#[derive(Debug, Serialize)]
pub struct ExamResult {
    pub correct: usize,
    pub total: usize,
    pub passed: bool,
    pub items: Vec<Verdict>,
}

/// Kayıtlı ilerleme. `marks`: bitenler (`lesson:…`, `lab:…`, `project:…`, geçilen `exam:…`) ve zamanı.
#[derive(Debug, Default)]
pub struct Progress {
    pub marks: HashMap<String, i64>,
    pub grades: HashMap<String, Grade>,
    /// Soru → son yanıtın zamanı ve doğruluğu.
    pub answers: HashMap<String, (i64, bool)>,
    /// Yarıda bırakılan ders (`lesson:…`) ve sınavlar.
    pub places: HashSet<String>,
}

pub struct Catalog {
    pub paths: Vec<Path>,
    modules: HashMap<&'static str, Module>,
}

/// Dosyalar ilk istekte bir kez okunur.
pub fn catalog() -> Result<&'static Catalog> {
    static LOADED: OnceLock<Catalog> = OnceLock::new();
    if let Some(ready) = LOADED.get() {
        return Ok(ready);
    }
    let fresh = Catalog::read()?;
    Ok(LOADED.get_or_init(|| fresh))
}

fn unknown(id: &str) -> Error {
    Error::UnknownQuestion(id.to_string())
}

impl Catalog {
    fn read() -> Result<Self> {
        let bad = |id: &str, reason: String| Error::InvalidContent { id: id.to_string(), reason };
        let mut modules = HashMap::new();
        for (id, text) in MODULES {
            let module: Module = serde_json::from_str(text).map_err(|error| bad(id, error.to_string()))?;
            modules.insert(*id, module);
        }
        let catalog = Self { paths: serde_json::from_str(PATHS)?, modules };
        catalog.validate().map_err(|(id, reason)| bad(&id, reason))?;
        Ok(catalog)
    }

    fn validate(&self) -> std::result::Result<(), (String, String)> {
        let mut lessons = HashSet::new();
        for (id, module) in &self.modules {
            for lesson in &module.lessons {
                if !lessons.insert(&lesson.id) {
                    return Err((lesson.id.clone(), "aynı kimlikte başka ders var".into()));
                }
                for slide in &lesson.slides {
                    let ids = slide.visual.ids();
                    if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
                        return Err((lesson.id.clone(), format!("{}: şemada çift kimlik", slide.title)));
                    }
                    let lost =
                        slide.say.iter().filter_map(|say| say.on.as_deref()).find(|on| !ids.contains(on));
                    if let Some(on) = lost {
                        return Err((lesson.id.clone(), format!("{}: şemada {on} yok", slide.title)));
                    }
                    if slide.say.is_empty() {
                        return Err((lesson.id.clone(), format!("{}: anlatım boş", slide.title)));
                    }
                }
            }
            if module.lessons.is_empty() || module.exam.is_empty() {
                return Err((id.to_string(), "ders ve sınav dolu olmalı".into()));
            }
        }
        for path in &self.paths {
            if let Some(lost) = path.modules.iter().find(|id| !self.modules.contains_key(id.as_str())) {
                return Err((path.id.clone(), format!("{lost} modülü yok")));
            }
        }
        let asks = self
            .modules
            .values()
            .flat_map(|module| module.exam.iter().chain(module.lessons.iter().map(|l| &l.check)));
        for ask in asks.chain(self.paths.iter().flat_map(|path| &path.exam)) {
            let options: HashSet<_> = ask.wrong.iter().map(|(text, _)| text).chain([&ask.answer]).collect();
            if ask.wrong.len() < 2 || options.len() != ask.wrong.len() + 1 {
                return Err((ask.q.clone(), "en az 3 farklı şık olmalı".into()));
            }
            if ask.explain.trim().is_empty() || ask.wrong.iter().any(|(_, why)| why.trim().is_empty()) {
                return Err((ask.q.clone(), "açıklama ve gerekçeler dolu olmalı".into()));
            }
        }
        Ok(())
    }

    /// Yolun modülleri, sırasıyla.
    fn modules_of<'a>(&'a self, path: &'a Path) -> impl Iterator<Item = (&'a str, &'a Module)> {
        path.modules.iter().filter_map(|id| Some((id.as_str(), self.modules.get(id.as_str())?)))
    }

    pub fn has_lab(&self, module: &str) -> bool {
        self.modules.contains_key(module)
    }

    pub fn view(&self, progress: &Progress) -> Vec<PathView> {
        let exam = |id: String, questions: usize| ExamView {
            questions,
            passed: progress.marks.contains_key(&id),
            started: progress.places.contains(&id),
            last: progress.grades.get(&id).copied(),
            id,
        };
        let path_view = |path: &Path| PathView {
            id: path.id.clone(),
            title: path.title.clone(),
            goal: path.goal.clone(),
            modules: self
                .modules_of(path)
                .map(|(id, module)| {
                    let exam = exam(format!("exam:{id}"), module.exam.len());
                    let lessons: Vec<_> = module.lessons.iter().map(|lesson| lesson.row(progress)).collect();
                    let lab_done = progress.marks.contains_key(&format!("lab:{id}"));
                    ModuleView {
                        id: id.to_string(),
                        title: module.title.clone(),
                        goal: module.goal.clone(),
                        state: match (&exam, lessons.iter().any(|lesson| lesson.done) || lab_done) {
                            (exam, _) if exam.passed => State::Ready,
                            (ExamView { last: Some(_), .. }, _) => State::Weak,
                            (_, true) => State::Growing,
                            _ => State::Unmeasured,
                        },
                        lessons,
                        exam,
                        lab: module.lab.clone(),
                        lab_done,
                        sources: module.sources.clone(),
                    }
                })
                .collect(),
            exam: exam(format!("final:{}", path.id), path.exam.len()),
        };
        self.paths.iter().map(path_view).collect()
    }

    pub fn lesson(&self, id: &str, progress: &Progress, now: i64, rng: &mut impl Rng) -> Result<LessonView> {
        let (module, lesson) = self
            .modules
            .values()
            .find_map(|module| Some((module, module.lessons.iter().find(|lesson| lesson.id == id)?)))
            .ok_or_else(|| unknown(id))?;
        let check = format!("check:{id}");
        let recall = self.recall(&check, progress, now).map(|(id, title, ask)| ask.view(id, title, rng));
        Ok(LessonView {
            id: id.to_string(),
            title: lesson.title.clone(),
            module: module.title.clone(),
            slides: lesson.slides.clone(),
            recall,
            check: lesson.check.view(check, &module.title, rng),
        })
    }

    /// Önce yanlış bilinenler, sonra en eski yanıt. Yakında görülen soru gelmez.
    fn recall(&self, except: &str, progress: &Progress, now: i64) -> Option<(String, &str, &Ask)> {
        let (id, _) = progress
            .answers
            .iter()
            .filter(|(id, (at, _))| id.as_str() != except && now - at >= REST && self.ask(id).is_some())
            .min_by_key(|(id, (at, correct))| (*correct, *at, id.as_str()))?;
        let (title, ask) = self.ask(id)?;
        Some((id.clone(), title, ask))
    }

    /// Kimliğin sorusu ve geldiği yerin adı.
    fn ask(&self, id: &str) -> Option<(&str, &Ask)> {
        let (kind, rest) = id.split_once(':')?;
        if kind == "check" {
            return self.modules.values().find_map(|module| {
                let lesson = module.lessons.iter().find(|lesson| lesson.id == rest)?;
                Some((module.title.as_str(), &lesson.check))
            });
        }
        let (exam, place) = id.rsplit_once(':')?;
        let (title, asks) = self.exam_of(exam)?;
        Some((title, asks.get(place.parse::<usize>().ok()?)?))
    }

    fn exam_of(&self, id: &str) -> Option<(&str, &[Ask])> {
        match id.split_once(':')? {
            ("exam", module) => self.modules.get(module).map(|m| (m.title.as_str(), m.exam.as_slice())),
            ("final", path) => {
                self.paths.iter().find(|p| p.id == path).map(|p| (p.title.as_str(), p.exam.as_slice()))
            }
            _ => None,
        }
    }

    pub fn exam(&self, id: &str, rng: &mut impl Rng) -> Result<Vec<AskView>> {
        let (title, asks) = self.exam_of(id).ok_or_else(|| unknown(id))?;
        let mut views: Vec<_> = asks
            .iter()
            .enumerate()
            .map(|(place, ask)| ask.view(format!("{id}:{place}"), title, rng))
            .collect();
        views.shuffle(rng);
        Ok(views)
    }

    pub fn grade(&self, question: &str, picked: &str) -> Result<Verdict> {
        let (_, ask) = self.ask(question).ok_or_else(|| unknown(question))?;
        let why = ask.wrong.iter().find(|(text, _)| text == picked).map(|(_, why)| why.clone());
        let correct = ask.answer == picked;
        if !correct && why.is_none() {
            return Err(Error::AnswerMismatch);
        }
        Ok(Verdict {
            id: question.to_string(),
            q: ask.q.clone(),
            picked: picked.to_string(),
            correct,
            answer: ask.answer.clone(),
            why,
            explain: ask.explain.clone(),
        })
    }

    /// Sınavın bütün soruları yanıtlanmış olmalı; eksik yanıtla puan verilmez.
    pub fn grade_exam(&self, id: &str, answers: &[(String, String)]) -> Result<ExamResult> {
        let (_, asks) = self.exam_of(id).ok_or_else(|| unknown(id))?;
        let given: HashSet<_> = answers.iter().map(|(question, _)| question.as_str()).collect();
        let whole = (0..asks.len()).all(|place| given.contains(format!("{id}:{place}").as_str()));
        if !whole || answers.len() != asks.len() {
            return Err(Error::AnswerMismatch);
        }
        let items = answers
            .iter()
            .map(|(question, picked)| self.grade(question, picked))
            .collect::<Result<Vec<_>>>()?;
        let correct = items.iter().filter(|item| item.correct).count();
        Ok(ExamResult { correct, total: items.len(), passed: correct * 100 >= items.len() * PASS, items })
    }

    pub fn has_exam(&self, id: &str) -> bool {
        self.exam_of(id).is_some()
    }

    pub fn has_lesson(&self, id: &str) -> bool {
        self.modules.values().any(|module| module.lessons.iter().any(|lesson| lesson.id == id))
    }
}

impl Lesson {
    fn row(&self, progress: &Progress) -> LessonRow {
        let words: usize =
            self.slides.iter().flat_map(|slide| &slide.say).map(|say| say.t.split_whitespace().count()).sum();
        LessonRow {
            id: self.id.clone(),
            title: self.title.clone(),
            minutes: words.div_ceil(WORDS_A_MINUTE) + THINKING,
            done: progress.marks.contains_key(&format!("lesson:{}", self.id)),
            started: progress.places.contains(&format!("lesson:{}", self.id)),
        }
    }
}

impl Ask {
    fn view(&self, id: String, module: &str, rng: &mut impl Rng) -> AskView {
        let mut options: Vec<_> =
            self.wrong.iter().map(|(text, _)| text.clone()).chain([self.answer.clone()]).collect();
        options.shuffle(rng);
        AskView { id, module: module.to_string(), q: self.q.clone(), code: self.code.clone(), options }
    }
}
