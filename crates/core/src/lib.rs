//! Uygulamanın iş kuralları.
//!
//! Bu paket arayüzü de MCP'yi de tanımaz; ikisi de bu paketi kullanır (Clean Architecture'daki
//! "Core" katmanı). Dışarıya açılan tek kapı [`Coach`] tipidir.
//!
//! Okuma sırası: `model` → `grading` → `schedule` → `mastery` → `level` → `session` → `store` → `documents` → `keywords` → `score` → bu dosya.

/// Uygulamanın değişmeyen kimliği. Görünen ad değişse de kayıtların yeri değişmesin diye ayrı.
/// `src-tauri/tauri.conf.json` içindeki `identifier` ile aynı olmalıdır; bunu bir test denetler.
pub const APP_ID: &str = "com.istezgis.interviewcoach";

pub mod asking;
pub mod career;
pub mod cases;
pub mod companies;
pub mod content;
pub mod courses;
pub mod documents;
pub mod error;
pub mod grading;
pub mod keywords;
pub mod level;
pub mod mastery;
pub mod model;
mod preparation;
pub use preparation::{CaseBrief, RehearsalBrief};
pub mod readiness;
pub mod rehearsal;
pub mod requirements;
pub mod schedule;
pub mod score;
pub mod session;
pub mod similarity;
pub mod speech;
pub mod store;
pub mod usage;
pub mod view;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rand::Rng;

use content::Bank;
use error::{Error, Result};
use level::{Level, LevelChoice};
use mastery::State;
use model::{Answer, Job, Lang, Outcome, Question, Requirement, Topic};
use schedule::{Card, DAY, REST};
use score::ScoreBoard;
use session::{Reason, SESSION_SIZE, Scope};
use store::{Attempt, SavedJob, Store, StoredFile};
use usage::{MentorRequest, Usage};
use view::{
    Brief, BriefDocument, BriefTopic, Feedback, JobView, Known, LastAnswer, Overview, Pace, QuestionView,
    Refill, Settings, TopicView, Trap,
};

/// Uygulamanın beyni: soru bankası ile kayıtları bir araya getirir.
///
/// Saat (`now`) dışarıdan verilir. .NET'te `TimeProvider` enjekte etmekle aynı sebep:
/// testte zamanı istediğimiz gibi ilerletebilelim.
pub struct Coach {
    bank: Bank,
    store: Store,
    lang: Lang,
    /// Uygulama açıkken gösterilmiş sorular.
    shown: HashSet<String>,
}

/// Bir konuda, sorulan seviyede bundan az görülmemiş soru kaldıysa yenisi yazılır.
const FEW_LEFT: usize = 5;
/// Uygulamanın kendiliğinden başlattığı parti sayısı, günde.
const MAX_REFILLS: usize = 2;
/// Kendiliğinden başlayan iki parti arasında en az bu kadar beklenir: ikisi aynı beş saatlik hakka düşmesin.
const REFILL_EVERY: i64 = 5 * 3600;
/// Mentora hiç ulaşılamadıysa daha erken yeniden denenir.
const RETRY_AFTER: i64 = 3600;
/// Mentor hiç çalışmadan dönen hatalar. Hak harcanmadığı için partiden sayılmaz.
const FREE_ERRORS: [&str; 4] = ["offline", "signed_out", "limit", "no_mentor"];
/// "Sık çalışılan konu" bu kadar günün yanıtlarından anlaşılır.
const RECENT_DAYS: i64 = 14;
/// Bir partide farklı senaryoyla yeniden sorulacak kavram sayısı; gerisi yeni kavram olsun.
const MAX_VARY: usize = 2;
/// Mentora gönderilen belge metninin sınırları (karakter). İlanın istediği beceriler genelde baştadır.
const DOCUMENT_CHARS: usize = 4_000;
const ALL_DOCUMENTS_CHARS: usize = 12_000;
/// Soru yazarken gösterilen ilan şartı ve sektör sayısı.
const MAX_REQUIREMENTS: usize = 12;
const MAX_FIELDS: usize = 4;
/// Kullanıcının açtığı konuların kimliği bununla başlar; hazır konularla karışmaz.
const OWN_TOPIC: &str = "own-";

impl Coach {
    pub fn open(path: &Path) -> Result<Self> {
        Self::new(Store::open(path)?)
    }

    pub fn new(store: Store) -> Result<Self> {
        let lang = read_lang(&store)?;
        let mut coach = Self { bank: Bank::embedded(lang)?, store, lang, shown: HashSet::new() };
        coach.reload_custom_questions()?;
        Ok(coach)
    }

    /// Uygulama açıkken MCP üzerinden eklenen soruları görmek için bankayı tazeler.
    fn reload_custom_questions(&mut self) -> Result<()> {
        for topic in self.store.topics()? {
            if !self.bank.has_topic(&topic.id) {
                self.bank.topics.push(topic);
            }
        }
        for question in self.store.custom_questions()? {
            let same_lang = question.origin.as_ref().is_none_or(|origin| origin.lang == self.lang);
            if same_lang && self.bank.question(&question.id).is_none() {
                self.bank.add(question)?;
            }
        }
        Ok(())
    }

    /// Mentora giden bir isteği sayıma ekler.
    pub fn count_request(&self, request: &MentorRequest) -> Result<()> {
        self.store.add_mentor_request(request)
    }

    /// Mentora ne harcandı? Günün ne zaman başladığını saat dilimini bilen arayüz söyler.
    pub fn usage(&self, today: i64, week: i64) -> Result<Usage> {
        Ok(Usage {
            today: self.store.mentor_usage(today)?,
            week: self.store.mentor_usage(week)?,
            total: self.store.mentor_usage(i64::MIN)?,
            since: self.store.first_mentor_request()?,
        })
    }

    /// Yeni bir tur hazırlar.
    pub fn start(&mut self, scope: &Scope, now: i64, rng: &mut impl Rng) -> Result<Vec<QuestionView>> {
        self.round(scope, None, now, rng)
    }

    /// `level` verilirse kayıtlı seçimlerin yerine geçer; egzersiz isteği kendi seviyesini söyler.
    fn round(
        &mut self,
        scope: &Scope,
        level: Option<LevelChoice>,
        now: i64,
        rng: &mut impl Rng,
    ) -> Result<Vec<QuestionView>> {
        self.reload_custom_questions()?;
        if let Scope::Exercise { id } = scope {
            return self.exercise(*id, now, rng);
        }
        let record = self.record(level, now)?;
        if *scope == Scope::Mistakes {
            let mistakes = self.unsettled(&record.attempts).filter(|attempt| !attempt.outcome.is_correct());
            return Ok(mistakes
                .filter_map(|attempt| self.bank.current(&attempt.question_id))
                .take(SESSION_SIZE)
                .map(|question| self.view(question, Reason::Past, &record, rng))
                .collect());
        }
        let planned = session::plan(&self.input(&record), scope, rng);
        Ok(planned
            .iter()
            .filter_map(|item| {
                let question = self.bank.question(&item.question_id)?;
                Some(QuestionView { wanted: item.wanted, ..self.view(question, item.reason, &record, rng) })
            })
            .collect())
    }

    /// Sorunun ekrana giden hâli, önceki yanıtlarıyla birlikte.
    fn view(&self, question: &Question, reason: Reason, record: &Record, rng: &mut impl Rng) -> QuestionView {
        let mut view = QuestionView::new(question, self.bank.topic_name(&question.topic), reason, rng);
        // Yanıtlar en yeniden eskiye sıralı: ilk eşleşen, son yanıttır.
        let last = |fits: &dyn Fn(&str) -> bool| {
            let attempt = record.attempts.iter().find(|attempt| fits(&attempt.question_id))?;
            Some(LastAnswer { at: attempt.at, outcome: attempt.outcome })
        };
        view.last = last(&|id| id == question.id);
        if view.last.is_none() && matches!(reason, Reason::Due | Reason::Past) {
            let same = |id: &str| self.bank.question(id).is_some_and(|q| q.concept() == question.concept());
            view.related = last(&same);
        }
        view
    }

    /// Soru ekrana geldi. Yanıtlanmadan yeni tur açılırsa aynı soru yeniden en öne çıkmasın.
    pub fn mark_shown(&mut self, id: &str) {
        self.shown.insert(id.to_string());
    }

    /// Seçim için gereken kayıtları bir kerede okur.
    fn record(&self, level: Option<LevelChoice>, now: i64) -> Result<Record> {
        let attempts = self.store.attempts()?;
        let mastery = mastery_by_topic(&attempts);
        Ok(Record {
            cards: self.store.cards()?,
            last: latest(&attempts).map(|attempt| (attempt.question_id.clone(), attempt.at)).collect(),
            demand: demand(&self.store.jobs()?),
            levels: self.levels(level, &mastery)?,
            // Gece yarısını geçen çalışmada da az önce çözülen soru geri gelmesin.
            today: self.store.day_start(now)?.min(now - REST),
            attempts,
            mastery,
            now,
        })
    }

    fn input<'a>(&'a self, record: &'a Record) -> session::Input<'a> {
        session::Input {
            questions: &self.bank.questions,
            cards: &record.cards,
            last: &record.last,
            shown: &self.shown,
            mastery: &record.mastery,
            demand: &record.demand,
            levels: &record.levels,
            now: record.now,
            today: record.today,
        }
    }

    /// Konu → sorulacak seviye. Sıra: istekteki seçim, konunun kendi seçimi, genel seçim.
    fn levels(
        &self,
        asked: Option<LevelChoice>,
        mastery: &HashMap<String, f64>,
    ) -> Result<HashMap<String, Level>> {
        let general = self.settings()?.level;
        let mut levels = HashMap::new();
        for topic in &self.bank.topics {
            let choice = match asked {
                None => self.store.topic_level(&topic.id)?.unwrap_or(general),
                // İstekteki "Otomatik" genel seçimi değil, yalnızca konunun kendi seçimini dinler.
                Some(LevelChoice::Auto) => self.store.topic_level(&topic.id)?.unwrap_or_default(),
                Some(level) => level,
            };
            let state = State::of(mastery.get(&topic.id).copied());
            levels.insert(topic.id.clone(), choice.resolve(state));
        }
        Ok(levels)
    }

    /// Konuya özel seviye seçer; `None` genel seçime döndürür.
    pub fn set_topic_level(&mut self, topic: &str, level: Option<LevelChoice>) -> Result<()> {
        self.reload_custom_questions()?;
        if !self.bank.has_topic(topic) {
            return Err(Error::InvalidContent { id: topic.into(), reason: "bilinmeyen konu".into() });
        }
        self.store.set_topic_level(topic, level)
    }

    /// Kayıtlı egzersizin soruları. Sonradan kaldırılmış ve bugün çözülmüş sorular atlanır.
    fn exercise(&self, id: i64, now: i64, rng: &mut impl Rng) -> Result<Vec<QuestionView>> {
        let ids = self.store.exercise_questions(id)?;
        let record = self.record(None, now)?;
        Ok(ids
            .iter()
            .filter_map(|id| self.bank.current(id))
            .filter(|question| record.last.get(&question.id).is_none_or(|last| *last < record.today))
            .map(|question| self.view(question, Reason::Exercise, &record, rng))
            .collect())
    }

    /// Yanıtı değerlendirir, kaydeder ve öğretici geri bildirimi döndürür.
    pub fn answer(
        &mut self,
        question_id: &str,
        answer: &Answer,
        confident: bool,
        exercise: Option<i64>,
        now: i64,
    ) -> Result<Feedback> {
        let question =
            self.bank.question(question_id).ok_or_else(|| Error::UnknownQuestion(question_id.to_string()))?;
        let outcome = grading::grade(question, answer, confident)?;
        // Tekrar hesabı kavramındır: aynı fikri ölçen başka bir soru kaldığı yerden sürdürür.
        let cards = self.store.cards()?;
        let last = latest(&self.store.attempts()?)
            .map(|attempt| (attempt.question_id.clone(), attempt.at))
            .collect::<HashMap<_, _>>();
        let known = session::latest_by_concept(&self.bank.questions, &last).get(question.concept()).copied();
        let previous = known.and_then(|known| cards.get(&known.id).copied());
        let answered_at = known.and_then(|known| last.get(&known.id).copied());
        let card = schedule::next(previous, answered_at, outcome, now);
        let days = (card.due - now).max(0) as f64 / DAY as f64;
        let feedback = Feedback::new(question, outcome, days, self.bank.videos(&question.topic));
        let attempt =
            Attempt { question_id: question.id.clone(), topic: question.topic.clone(), outcome, at: now };
        // Emekli sorunun yerine gelen, egzersizin listesindeki eski yeri doldurur; yoksa "2 sorudan 3'ü" çıkardı.
        let slot = match exercise {
            Some(id) => {
                let listed = self.store.exercise_questions(id)?;
                let fills = |old: &String| self.bank.current(old).is_some_and(|now| now.id == question.id);
                Some((id, listed.into_iter().find(fills).unwrap_or_else(|| question.id.clone())))
            }
            None => None,
        };
        self.store.record(&attempt, card, slot.as_ref().map(|(id, place)| (*id, place.as_str())))?;
        Ok(feedback)
    }

    /// Ana ekranın ve MCP'nin kullandığı genel durum.
    pub fn overview(&mut self, now: i64) -> Result<Overview> {
        self.reload_custom_questions()?;
        let record = self.record(None, now)?;
        let Record { attempts, cards, mastery, demand, levels, .. } = &record;
        let jobs = self.store.jobs()?;
        let questions: Vec<&Question> = self.bank.askable().collect();

        let mut topics: Vec<TopicView> = self
            .bank
            .topics
            .iter()
            .map(|topic| {
                let ids = || self.bank.askable().filter(|q| q.topic == topic.id);
                Ok(TopicView {
                    level: levels[&topic.id],
                    own_level: self.store.topic_level(&topic.id)?,
                    id: topic.id.clone(),
                    name: topic.name.clone(),
                    score: mastery.get(&topic.id).copied(),
                    state: State::of(mastery.get(&topic.id).copied()),
                    seen: ids().filter(|q| cards.contains_key(&q.id)).count(),
                    total: ids().count(),
                    jobs: demand.get(&topic.id).copied().unwrap_or(0),
                    own: topic.id.starts_with(OWN_TOPIC),
                })
            })
            .collect::<Result<_>>()?;
        // En riskli önce: ölçülmüş zayıflar, sonra ölçülmemişler (çok istenen önce), en sonda güçlüler.
        topics
            .sort_by(|a, b| a.risk_order().partial_cmp(&b.risk_order()).unwrap_or(std::cmp::Ordering::Equal));

        let jobs = jobs
            .into_iter()
            .map(|SavedJob { id, job }| Ok(JobView::new(id, job, self.store.documents(id)?, mastery)))
            .collect::<Result<_>>()?;
        Ok(Overview {
            due: session::due(&self.input(&record), &questions).len(),
            mistakes: self
                .unsettled(attempts)
                .filter(|attempt| !attempt.outcome.is_correct())
                .filter(|attempt| self.bank.question(&attempt.question_id).is_some())
                .count(),
            answered: attempts.len(),
            traps: self.traps(attempts),
            jobs,
            topics,
        })
    }

    /// Skor tablosu: bütün konuların ölçümü ve geçmiş egzersizler.
    pub fn score_board(&mut self, now: i64) -> Result<ScoreBoard> {
        self.reload_custom_questions()?;
        let attempts = self.store.attempts()?;
        let levels = self.levels(None, &mastery_by_topic(&attempts))?;
        Ok(ScoreBoard {
            answered: attempts.len(),
            accuracy: score::accuracy(attempts.iter()),
            overconfident: score::overconfident(attempts.iter()),
            topics: self
                .bank
                .topics
                .iter()
                .map(|topic| score::row(topic, &attempts, levels[&topic.id], now))
                .collect(),
            exercises: self.store.exercises()?,
        })
    }

    /// Daha önce dışa aktarılmış iş listesini okur. Hiçbir şey kaydetmez; bilinmeyen konu varsa hata verir.
    pub fn parse_jobs(&self, json: &str) -> Result<Vec<Job>> {
        let jobs: Vec<Job> = serde_json::from_str(json)?;
        jobs.iter().try_for_each(|job| self.check_job(job))?;
        Ok(jobs)
    }

    /// Yapay zekâ olmadan, belge metninden tek bir iş taslağı çıkarır. Rol dosya adından gelir;
    /// kullanıcı kaydetmeden önce düzeltir.
    pub fn draft_job(&self, name: &str, text: &str) -> Job {
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        let role = stem.split(['_', '-', ' ']).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
        Job { company: String::new(), role, from_posting: true, topics: self.topics_in(text), status: None }
    }

    /// İşi ekler ve kimliğini döndürür. Aynı şirket ve rol zaten varsa yenisini açmaz, konularını birleştirir.
    pub fn add_job(&mut self, job: &Job) -> Result<i64> {
        self.check_job(job)?;
        let same = |saved: &SavedJob| {
            keywords::lower(&saved.job.company) == keywords::lower(&job.company)
                && keywords::lower(&saved.job.role) == keywords::lower(&job.role)
        };
        let Some(SavedJob { id, job: mut known }) = self.store.jobs()?.into_iter().find(same) else {
            return self.store.add_job(job);
        };
        merge(&mut known.topics, job.topics.clone());
        known.from_posting |= job.from_posting;
        known.status = job.status.clone().or(known.status);
        self.store.update_job(id, &known)?;
        Ok(id)
    }

    pub fn update_job(&mut self, id: i64, job: &Job) -> Result<()> {
        self.check_job(job)?;
        // Düzenleme formu durumu göndermez; kayıtlı olan silinmesin.
        let status = job.status.clone().or(self.saved_job(id)?.status);
        self.store.update_job(id, &Job { status, ..job.clone() })
    }

    pub fn remove_job(&mut self, id: i64) -> Result<()> {
        self.store.remove_job(id)
    }

    /// Belgeyi işe bağlar ve metninde geçen konuları işe ekler. Yeni eklenen konu sayısını döndürür.
    pub fn attach(&mut self, job: i64, name: &str, content: &[u8]) -> Result<usize> {
        let text = documents::text_of(name, content)?;
        let mut known = self.saved_job(job)?;
        self.store.add_document(job, name, &text, content)?;
        // Yeni belge yeni şart getirebilir; şartı olmayan işte bir kez daha bakılsın.
        self.store.remove_setting(&read_key(job))?;
        let before = known.topics.len();
        merge(&mut known.topics, self.topics_in(&text));
        let added = known.topics.len() - before;
        if added > 0 {
            self.store.update_job(job, &known)?;
        }
        Ok(added)
    }

    pub fn document_texts(&self, job: i64) -> Result<Vec<String>> {
        self.store.document_texts(job)
    }

    pub fn file(&self, document: i64) -> Result<Option<StoredFile>> {
        self.store.file(document)
    }

    pub fn remove_document(&self, id: i64) -> Result<()> {
        self.store.remove_document(id)
    }

    /// Mentorun çıkardığı şartları kaydeder ve teknik olanların konularını işe ekler.
    pub fn save_requirements(&mut self, job: i64, found: &[Requirement]) -> Result<()> {
        let mut saved = self.saved_job(job)?;
        self.store.replace_requirements(job, found)?;
        self.store.set_setting(&read_key(job), "yes")?;
        merge(&mut saved.topics, found.iter().filter_map(|requirement| requirement.topic.clone()).collect());
        self.store.update_job(job, &saved)
    }

    /// İlanı var ama şartları hiç çıkarılmamış mı? Bir kez çıkarılıp boş kalan işte yeniden sorulmaz.
    pub fn needs_requirements(&self, job: i64) -> Result<bool> {
        Ok(self.store.setting(&read_key(job))?.is_none()
            && self.store.requirements(job)?.is_empty()
            && !self.store.document_texts(job)?.is_empty())
    }

    pub fn update_requirement(&self, requirement: &Requirement) -> Result<()> {
        if let Some(topic) = requirement.topic.as_deref().filter(|topic| !self.bank.has_topic(topic)) {
            return Err(Error::InvalidContent { id: topic.into(), reason: "bilinmeyen konu".into() });
        }
        self.store.update_requirement(requirement)
    }

    pub fn remove_requirement(&self, id: i64) -> Result<()> {
        self.store.remove_requirement(id)
    }

    fn saved_job(&self, id: i64) -> Result<Job> {
        let found = self.store.jobs()?.into_iter().find(|saved| saved.id == id);
        found
            .map(|saved| saved.job)
            .ok_or_else(|| Error::InvalidContent { id: id.to_string(), reason: "iş bulunamadı".into() })
    }

    /// Metinde geçen konular: hazır konular kelimelerinden, kullanıcının konuları adlarından tanınır.
    pub fn topics_in(&self, text: &str) -> Vec<String> {
        let mut found: Vec<String> = keywords::topics_in(text).into_iter().map(String::from).collect();
        // Tam kelime aranır: "Go" konusu "Google" içinde bulunmasın.
        let text = keywords::fold(text);
        let own = self.bank.topics.iter().filter(|topic| topic.id.starts_with(OWN_TOPIC));
        let named = own.filter(|topic| keywords::count(&text, &keywords::fold(&topic.name)) > 0);
        found.extend(named.map(|topic| topic.id.clone()));
        found
    }

    /// Yazılan isim için konu taslağı. Kaydedilmez; ancak soruları hazır olunca [`Self::add_topic`] ile eklenir.
    pub fn draft_topic(&self, name: &str) -> Topic {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let slug: String = keywords::lower(&name)
            .chars()
            .map(|letter| if letter.is_alphanumeric() { letter } else { '-' })
            .collect();
        Topic { id: format!("{OWN_TOPIC}{slug}"), name }
    }

    pub fn add_topic(&mut self, topic: &Topic) -> Result<()> {
        self.reload_custom_questions()?;
        if !self.bank.has_topic(&topic.id) {
            self.store.add_topic(topic)?;
            self.bank.topics.push(topic.clone());
        }
        Ok(())
    }

    /// Kullanıcının açtığı konuyu soruları ve yanıtlarıyla siler, işlerden de çıkarır.
    pub fn remove_topic(&mut self, id: &str) -> Result<bool> {
        if !self.store.remove_topic(id)? {
            return Ok(false);
        }
        self.bank.remove_topic(id);
        for SavedJob { id: job_id, mut job } in self.store.jobs()? {
            if job.topics.iter().any(|topic| topic == id) {
                job.topics.retain(|topic| topic != id);
                self.store.update_job(job_id, &job)?;
            }
        }
        Ok(true)
    }

    pub fn add_exercise(&mut self, title: &str, questions: &[String], now: i64) -> Result<i64> {
        self.store.add_exercise(title, questions, now)
    }

    /// Mentor yokken: verilen konuların hazır sorularından egzersiz seçer. Zamanı gelen, zayıf ve
    /// yeni soru dengesi günlük turdakiyle aynıdır. İkinci değer, istenen seviyede soru yetmediği
    /// için başka seviyeden gelenlerin sayısıdır.
    pub fn pick_ready(
        &mut self,
        topics: &[String],
        count: usize,
        level: LevelChoice,
        now: i64,
        rng: &mut impl Rng,
    ) -> Result<(Vec<String>, usize)> {
        let mut picked: Vec<String> = Vec::new();
        let scope = Scope::Topics { ids: topics.to_vec() };
        merge(
            &mut picked,
            self.round(&scope, Some(level), now, rng)?.into_iter().map(|question| question.id).collect(),
        );
        // Bir tur 7 sorudur; daha çoğu istendiyse konunun görülmemiş sorularıyla tamamlanır.
        let Record { levels, last, .. } = self.record(Some(level), now)?;
        let gap = |question: &Question| {
            question.level.map_or(u8::MAX, |level| level.distance(levels[&question.topic]))
        };
        let mut rest: Vec<&Question> =
            self.bank.askable().filter(|question| topics.contains(&question.topic)).collect();
        rest.retain(|question| !last.contains_key(&question.id));
        rest.sort_by_key(|question| gap(question));
        merge(&mut picked, rest.iter().map(|question| question.id.clone()).collect());
        picked.truncate(count);
        let other = picked
            .iter()
            .filter_map(|id| self.bank.question(id))
            .filter(|question| gap(question) > 0)
            .count();
        Ok((picked, other))
    }

    fn check_job(&self, job: &Job) -> Result<()> {
        match job.topics.iter().find(|topic| !self.bank.has_topic(topic)) {
            None => Ok(()),
            Some(topic) => Err(Error::InvalidContent {
                id: job.company.clone(),
                reason: format!("bilinmeyen konu: {topic}"),
            }),
        }
    }

    /// Denetimden geçen yeni soruyu kalıcı olarak ekler.
    pub fn add_question(&mut self, question: Question) -> Result<()> {
        self.reload_custom_questions()?;
        self.bank.add(question.clone())?;
        if let Err(error) = self.store.add_custom_question(&question) {
            // Diske yazılamadıysa bellekte de kalmasın.
            self.bank.questions.pop();
            return Err(error);
        }
        Ok(())
    }

    pub fn bank(&self) -> &Bank {
        &self.bank
    }

    /// Hatalı bulunan bir mentor sorusunu kaldırır.
    pub fn remove_question(&mut self, id: &str) -> Result<bool> {
        let removed = self.store.remove_custom_question(id)?;
        if removed {
            self.bank.questions.retain(|question| question.id != id);
        }
        Ok(removed)
    }

    // ---- Eğitimler ----

    pub fn courses(&self) -> Result<Vec<courses::PathView>> {
        Ok(courses::catalog()?.view(&self.store.course_progress()?))
    }

    pub fn lesson(&self, id: &str, now: i64, rng: &mut impl Rng) -> Result<courses::LessonView> {
        courses::catalog()?.lesson(id, &self.store.course_progress()?, now, rng)
    }

    /// Dersin sonundaki ya da başındaki tek soru.
    pub fn answer_course(&self, question: &str, picked: &str, now: i64) -> Result<courses::Verdict> {
        let verdict = courses::catalog()?.grade(question, picked)?;
        self.store.save_course_answer(question, verdict.correct, now)?;
        Ok(verdict)
    }

    pub fn finish_lesson(&self, id: &str, now: i64) -> Result<()> {
        if !courses::catalog()?.has_lesson(id) {
            return Err(Error::UnknownQuestion(id.to_string()));
        }
        let key = format!("lesson:{id}");
        self.store.mark_course(&key, true, now)?;
        self.store.save_course_place(&key, None)
    }

    /// Yarıda bırakılan yer. `id`: `lesson:…`, `exam:…` ya da `final:…`.
    pub fn course_place(&self, id: &str) -> Result<Option<String>> {
        self.store.course_place(id)
    }

    pub fn save_course_place(&self, id: &str, place: &str) -> Result<()> {
        let known = match id.strip_prefix("lesson:") {
            Some(lesson) => courses::catalog()?.has_lesson(lesson),
            None => courses::catalog()?.has_exam(id),
        };
        if !known {
            return Err(Error::UnknownQuestion(id.to_string()));
        }
        self.store.save_course_place(id, Some(place))
    }

    pub fn mark_lab(&self, module: &str, done: bool, now: i64) -> Result<()> {
        if !courses::catalog()?.has_lab(module) {
            return Err(Error::UnknownQuestion(module.to_string()));
        }
        self.store.mark_course(&format!("lab:{module}"), done, now)
    }

    /// Meslekler, seviyeler, projeler ve sertifikaların durumu.
    pub fn career(&self) -> Result<career::CareerView> {
        Ok(career::career()?.view(&courses::catalog()?.paths, &self.store.course_progress()?))
    }

    pub fn mark_project(&self, id: &str, done: bool, now: i64) -> Result<()> {
        if !career::career()?.has_project(id) {
            return Err(Error::UnknownQuestion(id.to_string()));
        }
        self.store.mark_course(&format!("project:{id}"), done, now)
    }

    pub fn course_exam(&self, id: &str, rng: &mut impl Rng) -> Result<Vec<courses::AskView>> {
        courses::catalog()?.exam(id, rng)
    }

    pub fn grade_course_exam(
        &mut self,
        id: &str,
        answers: &[(String, String)],
        now: i64,
    ) -> Result<courses::ExamResult> {
        let result = courses::catalog()?.grade_exam(id, answers)?;
        self.store.save_course_exam(id, &result, now)?;
        Ok(result)
    }

    /// İlk açılışta bilgisayarın dilini kullanır; kullanıcı dil seçtiyse ona dokunmaz.
    pub fn use_system_lang(&mut self, lang: Lang) -> Result<()> {
        if self.store.setting("lang")?.is_none() {
            self.save_settings(&Settings { lang, ..self.settings()? })?;
        }
        Ok(())
    }

    pub fn settings(&self) -> Result<Settings> {
        let get = |key: &str, default: &str| {
            Ok::<_, Error>(self.store.setting(key)?.unwrap_or_else(|| default.to_string()))
        };
        Ok(Settings {
            lang: self.lang,
            theme: get("theme", "system")?,
            mentor: get("mentor", "auto")?,
            profile: get("profile", "")?,
            setup_done: get("setup_done", "")? == "yes",
            refill: get("refill", "on")? == "on",
            level: LevelChoice::parse(&get("level", "auto")?).unwrap_or_default(),
            read_aloud: get("read_aloud", "on")? == "on",
            voice_tr: get("voice_tr", "")?,
            voice_en: get("voice_en", "")?,
            voice_pace: match get("voice_pace", "")?.as_str() {
                "slow" => Pace::Slow,
                "fast" => Pace::Fast,
                _ => Pace::Normal,
            },
            profile_offered: get("profile_offered", "")? == "yes",
            certificate_name: get("certificate_name", "")?,
        })
    }

    /// Ayarları kaydeder; dil değiştiyse soru bankasını yeni dilde yeniden yükler.
    pub fn save_settings(&mut self, settings: &Settings) -> Result<()> {
        let lang = match settings.lang {
            Lang::Tr => "tr",
            Lang::En => "en",
        };
        self.store.set_setting("lang", lang)?;
        self.store.set_setting("theme", &settings.theme)?;
        self.store.set_setting("mentor", &settings.mentor)?;
        self.store.set_setting("profile", settings.profile.trim())?;
        self.store.set_setting("setup_done", if settings.setup_done { "yes" } else { "" })?;
        self.store.set_setting("level", settings.level.as_str())?;
        self.store.set_setting("refill", if settings.refill { "on" } else { "off" })?;
        self.store.set_setting("read_aloud", if settings.read_aloud { "on" } else { "off" })?;
        self.store.set_setting("voice_tr", &settings.voice_tr)?;
        self.store.set_setting("voice_en", &settings.voice_en)?;
        let pace = match settings.voice_pace {
            Pace::Slow => "slow",
            Pace::Normal => "normal",
            Pace::Fast => "fast",
        };
        self.store.set_setting("voice_pace", pace)?;
        self.store.set_setting("profile_offered", if settings.profile_offered { "yes" } else { "" })?;
        self.store.set_setting("certificate_name", settings.certificate_name.trim())?;
        if settings.lang != self.lang {
            self.lang = settings.lang;
            self.bank = Bank::embedded(self.lang)?;
            self.reload_custom_questions()?;
        }
        Ok(())
    }

    /// Yeni sorusu azalan konular, en gerekli `count` tanesi: işlerde istenen, zayıf ve sık çalışılan
    /// konular önce. Üçünden biri de değilse konu listeye girmez.
    pub fn running_low(&mut self, count: usize, now: i64) -> Result<Vec<String>> {
        self.reload_custom_questions()?;
        let record = self.record(None, now)?;
        let recent = |topic: &str| {
            let since = now - RECENT_DAYS * DAY;
            record.attempts.iter().filter(|attempt| attempt.topic == topic && attempt.at >= since).count()
        };
        let demand = |topic: &str| record.demand.get(topic).copied().unwrap_or(0);
        // En çok olana oranla: 40 işin istediği konu, 5 işin istediğinin sekiz katı ağırdır.
        let share = |value: usize, most: usize| if most == 0 { 0.0 } else { value as f64 / most as f64 };
        let topics = &self.bank.topics;
        let most_wanted = topics.iter().map(|topic| demand(&topic.id)).max().unwrap_or(0);
        let most_studied = topics.iter().map(|topic| recent(&topic.id)).max().unwrap_or(0);

        let mut low: Vec<(f64, usize, &str)> = topics
            .iter()
            .filter_map(|topic| {
                let id = topic.id.as_str();
                let level = Some(record.levels[id]);
                let own = self.bank.askable().filter(|q| q.topic == id && q.level == level);
                let left = own.filter(|q| !record.last.contains_key(&q.id)).count();
                let weak = State::of(record.mastery.get(id).copied()) == State::Weak;
                let need = share(demand(id), most_wanted)
                    + share(recent(id), most_studied)
                    + if weak { 1.0 } else { 0.0 };
                (left < FEW_LEFT && need > 0.0).then_some((need, left, id))
            })
            .collect();
        low.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        Ok(low.into_iter().take(count).map(|(_, _, id)| id.to_string()).collect())
    }

    /// Arka planda bir parti yazmanın sırası mı? Mentorun kalan hakkına çağıran bakar.
    pub fn refill_is_due(&mut self, now: i64) -> Result<bool> {
        if !self.settings()?.refill || self.store.attempts()?.is_empty() {
            return Ok(false);
        }
        let today = self.store.day_start(now)?;
        let resting = |writing: &store::Writing| match writing.error.as_deref() {
            // Hak dolduysa o gün yeniden denenmez. Gece yarısına az kala dolduysa beş saat yine beklenir;
            // beş saatlik hak o süre içinde mutlaka yenilenmiş olur.
            Some("limit") => writing.at >= today || writing.at > now - REFILL_EVERY,
            Some(error) if FREE_ERRORS.contains(&error) => writing.at > now - RETRY_AFTER,
            _ => writing.at > now - REFILL_EVERY,
        };
        let recent = self.store.writings(today.min(now - REFILL_EVERY))?;
        Ok(!recent.iter().any(|writing| writing.auto && resting(writing))
            && self.refills_today(now)? < MAX_REFILLS
            && !self.running_low(1, now)?.is_empty())
    }

    fn refills_today(&self, now: i64) -> Result<usize> {
        let counts =
            |error: &Option<String>| error.as_deref().is_none_or(|error| !FREE_ERRORS.contains(&error));
        let today = self.store.writings(self.store.day_start(now)?)?;
        Ok(today.iter().filter(|writing| writing.auto && counts(&writing.error)).count())
    }

    /// Partiyi başlamadan kaydeder. Dönen kimlik [`Self::finish_writing`] içindir.
    pub fn start_writing(&self, auto: bool, now: i64) -> Result<i64> {
        self.store.set_setting("refill_hold", "")?;
        self.store.add_writing(auto, now)
    }

    pub fn finish_writing(&self, id: i64, added: usize, error: Option<&str>) -> Result<()> {
        self.store.finish_writing(id, added, error)
    }

    /// Arka plan yazımı mentorun hakkı yüzünden bekliyor; nedeni Ayarlar'da görünür.
    pub fn hold_refill(&self, why: &str) -> Result<()> {
        self.store.set_setting("refill_hold", why)
    }

    pub fn refill(&self, now: i64) -> Result<Refill> {
        let today = self.store.writings(self.store.day_start(now)?)?;
        Ok(Refill {
            added: today.iter().map(|writing| writing.added).sum(),
            batches: self.refills_today(now)?,
            max: MAX_REFILLS,
            hold: self.store.setting("refill_hold")?.filter(|why| !why.is_empty()),
            error: today.first().and_then(|writing| writing.error.clone()),
        })
    }

    /// Bankada bunun neredeyse aynısı var mı? Yalnızca aynı konunun soruları karşılaştırılır.
    pub fn has_copy_of(&self, question: &Question) -> bool {
        let same_topic = self.bank.questions.iter().filter(|known| known.topic == question.topic);
        same_topic.into_iter().any(|known| similarity::alike(&known.q, &question.q) >= similarity::COPY)
    }

    /// Yazılan konular için mentora verilecek özet.
    pub fn topic_brief(&mut self, topics: &[String], now: i64) -> Result<Brief> {
        let mut brief = self.brief(usize::MAX, now)?;
        brief.topics.retain(|topic| topics.contains(&topic.id));
        let ids: Vec<&str> = topics.iter().map(String::as_str).collect();
        let jobs = self.overview(now)?.jobs;
        self.add_job_context(&mut brief, &ids, &jobs, now)?;
        Ok(brief)
    }

    /// Mentora verilecek çalışma özeti: en riskli `count` konu ve onlarda var olan sorular.
    pub fn brief(&mut self, count: usize, now: i64) -> Result<Brief> {
        let overview = self.overview(now)?;
        let record = self.record(None, now)?;
        let vary = |topic: &str| self.concepts_to_vary(topic, &record);
        let topics = overview
            .topics
            .iter()
            .take(count)
            .map(|topic| BriefTopic {
                id: topic.id.clone(),
                name: topic.name.clone(),
                score: topic.score,
                level: topic.level,
                existing: self.existing(&topic.id),
                vary: vary(&topic.id),
            })
            .collect();
        let ids: Vec<&str> = overview.topics.iter().take(count).map(|topic| topic.id.as_str()).collect();
        let mut roles: Vec<String> = overview.jobs.iter().map(|job| job.job.role.clone()).collect();
        roles.sort();
        roles.dedup();
        let mut brief = Brief {
            lang: self.lang,
            profile: self.settings()?.profile,
            roles,
            documents: Vec::new(),
            requirements: Vec::new(),
            fields: Vec::new(),
            topics,
        };
        self.add_job_context(&mut brief, &ids, &overview.jobs, now)?;
        Ok(brief)
    }

    /// Egzersizin özeti: verilen konular, istenen seviye ve var olan sorular.
    pub fn exercise_brief(&mut self, topics: &[Topic], level: LevelChoice, now: i64) -> Result<Brief> {
        let mut brief = self.brief(0, now)?;
        let ids: Vec<&str> = topics.iter().map(|topic| topic.id.as_str()).collect();
        let jobs = self.overview(now)?.jobs;
        self.add_job_context(&mut brief, &ids, &jobs, now)?;
        let record = self.record(Some(level), now)?;
        let Record { mastery, levels, .. } = &record;
        brief.topics = topics
            .iter()
            .map(|topic| BriefTopic {
                id: topic.id.clone(),
                name: topic.name.clone(),
                score: mastery.get(&topic.id).copied(),
                // Henüz açılmamış konu listede yoktur; ölçülmemiş sayılır.
                level: levels.get(&topic.id).copied().unwrap_or_else(|| level.resolve(State::Unmeasured)),
                existing: self.existing(&topic.id),
                // Kullanıcının isteği önde gelir; ona ayrıca konu dayatılmaz.
                vary: Vec::new(),
            })
            .collect();
        Ok(brief)
    }

    fn existing(&self, topic: &str) -> Vec<Known> {
        let own = self.bank.askable().filter(|q| q.topic == topic);
        own.map(|q| Known { concept: q.concept.clone(), q: q.q.clone() }).collect()
    }

    /// Tekrarı en yakın olan ve görülmemiş kardeş sorusu bulunmayan kavramlar, zorlanılanlar önce.
    fn concepts_to_vary(&self, topic: &str, record: &Record) -> Vec<String> {
        let latest = session::latest_by_concept(&self.bank.questions, &record.last);
        let unseen = |concept: &str| {
            let mut own = self.bank.askable().filter(|q| q.concept() == concept);
            own.any(|q| !record.last.contains_key(&q.id))
        };
        let mut found: Vec<(Card, &String)> = latest
            .into_values()
            .filter(|question| question.topic == topic && !unseen(question.concept()))
            // Etiketsiz eski sorunun kavram adı yoktur, mentora söylenemez.
            .filter_map(|question| {
                Some((record.cards.get(&question.id).copied()?, question.concept.as_ref()?))
            })
            .collect();
        found.sort_by_key(|(card, concept)| (card.streak, card.due, *concept));
        found.into_iter().take(MAX_VARY).map(|(_, concept)| concept.clone()).collect()
    }

    /// Konuları isteyen işlerin belgeleri, şartları ve işverenlerinin ne yaptığı.
    fn add_job_context(&self, brief: &mut Brief, topics: &[&str], jobs: &[JobView], now: i64) -> Result<()> {
        let wants = |topic: &String| topics.contains(&topic.as_str());
        brief.documents = self.brief_documents(topics, jobs)?;
        (brief.requirements, brief.fields) = (Vec::new(), Vec::new());
        // Son eklenen iş önce: görüşmesi en yakın olan odur.
        for job in jobs.iter().rev().filter(|job| job.job.topics.iter().any(wants)) {
            let own = self.store.requirements(job.id)?.into_iter();
            let own = own.filter(|requirement| requirement.topic.as_ref().is_some_and(wants));
            merge(&mut brief.requirements, own.map(|requirement| requirement.text).collect());
            let company = self.store.company(&companies::key(&job.job.company))?;
            let about = company.and_then(|company| company.about.into_iter().next());
            merge(&mut brief.fields, about.map(|fact| fact.text).into_iter().collect());
        }
        brief.requirements.truncate(MAX_REQUIREMENTS);
        // Her gün başka işverenlerden başlanır; yoksa bütün sorular aynı iki sektörden gelirdi.
        let turn = (now.div_euclid(DAY) as usize * MAX_FIELDS) % brief.fields.len().max(1);
        brief.fields.rotate_left(turn);
        brief.fields.truncate(MAX_FIELDS);
        Ok(())
    }

    fn brief_documents(&self, topics: &[&str], jobs: &[JobView]) -> Result<Vec<BriefDocument>> {
        let mut left = ALL_DOCUMENTS_CHARS;
        let mut documents = Vec::new();
        for job in jobs.iter().filter(|job| job.job.topics.iter().any(|id| topics.contains(&id.as_str()))) {
            for text in self.store.document_texts(job.id)? {
                // Bayt değil karakter sayılır; Türkçe harfin ortasından kesilmez.
                let text: String = text.chars().take(DOCUMENT_CHARS.min(left)).collect();
                left -= text.chars().count();
                if !text.is_empty() {
                    documents.push(BriefDocument { role: job.job.role.clone(), text });
                }
            }
        }
        Ok(documents)
    }

    /// Her sorunun son yanıtı. Emekli soru, yerine geçen yanıtlanınca kapanır; bir daha
    /// sorulmayacağı için yanlışı yoksa sonsuza dek listede kalırdı.
    fn unsettled<'a>(&'a self, attempts: &'a [Attempt]) -> impl Iterator<Item = &'a Attempt> {
        let answered: HashSet<&str> = attempts.iter().map(|attempt| attempt.question_id.as_str()).collect();
        latest(attempts).filter(move |attempt| {
            let next = self.bank.question(&attempt.question_id).and_then(|known| known.successor.as_deref());
            next.is_none_or(|next| !answered.contains(next))
        })
    }

    /// Emin olup yanıldığın ve henüz düzeltmediğin sorular.
    fn traps(&self, attempts: &[Attempt]) -> Vec<Trap> {
        self.unsettled(attempts)
            .filter(|attempt| attempt.outcome == Outcome::Overconfident)
            .filter_map(|attempt| self.bank.question(&attempt.question_id))
            .map(|question| Trap {
                topic: self.bank.topic_name(&question.topic).to_string(),
                question: question.q.clone(),
                explain: question.explain.clone(),
            })
            .collect()
    }
}

/// Seçim için bir kerede okunan kayıtlar.
struct Record {
    /// En yeniden en eskiye.
    attempts: Vec<Attempt>,
    cards: HashMap<String, Card>,
    /// Soru → son yanıtının zamanı.
    last: HashMap<String, i64>,
    mastery: HashMap<String, f64>,
    demand: HashMap<String, usize>,
    levels: HashMap<String, Level>,
    now: i64,
    today: i64,
}

/// Her sorunun yalnızca son yanıtı. Yanıtlar yeniden eskiye geldiği için ilk görülen günceldir.
fn latest(attempts: &[Attempt]) -> impl Iterator<Item = &Attempt> {
    let mut seen: HashSet<&str> = HashSet::new();
    attempts.iter().filter(move |attempt| seen.insert(&attempt.question_id))
}

/// Konu → hâkimiyet puanı. Yeterince ölçülmemiş konular haritada yer almaz.
fn mastery_by_topic(attempts: &[Attempt]) -> HashMap<String, f64> {
    let mut by_topic: HashMap<&str, Vec<Outcome>> = HashMap::new();
    for attempt in attempts {
        by_topic.entry(&attempt.topic).or_default().push(attempt.outcome);
    }
    by_topic
        .into_iter()
        .filter_map(|(topic, outcomes)| Some((topic.to_string(), mastery::score(&outcomes)?)))
        .collect()
}

/// `new` içinde olup `known` içinde olmayanları sırayı bozmadan ekler.
/// Şartların bu iş için bir kez çıkarıldığını tutan ayar.
pub(crate) fn read_key(job: i64) -> String {
    format!("requirements_read_{job}")
}

fn merge(known: &mut Vec<String>, new: Vec<String>) {
    for item in new {
        if !known.contains(&item) {
            known.push(item);
        }
    }
}

/// Kayıtlı dili okur; kayıt yoksa ya da tanınmıyorsa Türkçe.
fn read_lang(store: &Store) -> Result<Lang> {
    Ok(match store.setting("lang")?.as_deref() {
        Some("en") => Lang::En,
        _ => Lang::Tr,
    })
}

/// Konu → o konuyu isteyen iş sayısı.
fn demand(jobs: &[SavedJob]) -> HashMap<String, usize> {
    let mut demand = HashMap::new();
    for topic in jobs.iter().flat_map(|saved| &saved.job.topics) {
        *demand.entry(topic.clone()).or_default() += 1;
    }
    demand
}
