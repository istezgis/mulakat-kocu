//! Uygulamanın iş kuralları.
//!
//! Bu paket arayüzü de MCP'yi de tanımaz; ikisi de bu paketi kullanır (Clean Architecture'daki
//! "Core" katmanı). Dışarıya açılan tek kapı [`Coach`] tipidir.
//!
//! Okuma sırası: `model` → `grading` → `schedule` → `mastery` → `level` → `session` → `store` → `documents` → `keywords` → `score` → bu dosya.

/// Uygulamanın değişmeyen kimliği. Görünen ad değişse de kayıtların yeri değişmesin diye ayrı.
/// `src-tauri/tauri.conf.json` içindeki `identifier` ile aynı olmalıdır; bunu bir test denetler.
pub const APP_ID: &str = "com.istezgis.interviewcoach";

pub mod cases;
pub mod content;
pub mod documents;
pub mod error;
pub mod grading;
pub mod keywords;
pub mod level;
pub mod mastery;
pub mod model;
mod preparation;
pub use preparation::CaseBrief;
pub mod readiness;
pub mod requirements;
pub mod schedule;
pub mod score;
pub mod session;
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
use score::ScoreBoard;
use session::{Reason, Scope};
use store::{Attempt, SavedJob, Store, StoredFile};
use usage::{MentorRequest, Usage};
use view::{
    Brief, BriefDocument, BriefTopic, Feedback, JobView, LastAnswer, Overview, QuestionView, Settings,
    TopicView, Trap,
};

/// Uygulamanın beyni: soru bankası ile kayıtları bir araya getirir.
///
/// Saat (`now`) dışarıdan verilir. .NET'te `TimeProvider` enjekte etmekle aynı sebep:
/// testte zamanı istediğimiz gibi ilerletebilelim.
pub struct Coach {
    bank: Bank,
    store: Store,
    lang: Lang,
}

/// Arka planda günde bir kez soru üretilir. 20 saat, saat kaymasına pay bırakır.
const AUTO_BATCH_EVERY: i64 = 20 * 3600;
/// Mentora gönderilen belge metninin sınırları (karakter). İlanın istediği beceriler genelde baştadır.
const DOCUMENT_CHARS: usize = 4_000;
const ALL_DOCUMENTS_CHARS: usize = 12_000;
/// Kullanıcının açtığı konuların kimliği bununla başlar; hazır konularla karışmaz.
const OWN_TOPIC: &str = "own-";

impl Coach {
    pub fn open(path: &Path) -> Result<Self> {
        Self::new(Store::open(path)?)
    }

    pub fn new(store: Store) -> Result<Self> {
        let lang = read_lang(&store)?;
        let mut coach = Self { bank: Bank::embedded(lang)?, store, lang };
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
            return self.exercise(*id, rng);
        }
        let attempts = self.store.attempts()?;
        let cards = self.store.cards()?;
        let mastery = mastery_by_topic(&attempts);
        let demand = demand(&self.store.jobs()?);
        let levels = self.levels(level, &mastery)?;
        let input = session::Input {
            questions: &self.bank.questions,
            cards: &cards,
            mastery: &mastery,
            demand: &demand,
            levels: &levels,
            now,
        };
        let planned = session::plan(&input, scope, rng);
        Ok(planned
            .iter()
            .filter_map(|item| {
                let question = self.bank.question(&item.question_id)?;
                let mut view =
                    QuestionView::new(question, self.bank.topic_name(&question.topic), item.reason, rng);
                // Yanıtlar en yeniden eskiye sıralı: ilk eşleşen, son yanıttır.
                view.last = attempts
                    .iter()
                    .find(|attempt| attempt.question_id == question.id)
                    .map(|attempt| LastAnswer { at: attempt.at, outcome: attempt.outcome });
                view.wanted = item.wanted;
                Some(view)
            })
            .collect())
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

    /// Kayıtlı egzersizin soruları. Sonradan kaldırılmış sorular atlanır.
    fn exercise(&self, id: i64, rng: &mut impl Rng) -> Result<Vec<QuestionView>> {
        let ids = self.store.exercise_questions(id)?;
        Ok(ids
            .iter()
            .filter_map(|id| self.bank.question(id))
            .map(|question| {
                QuestionView::new(question, self.bank.topic_name(&question.topic), Reason::Exercise, rng)
            })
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
        let card = schedule::next(self.store.cards()?.get(question_id).copied(), outcome, now);
        let feedback = Feedback::new(question, outcome, card.interval, self.bank.videos(&question.topic));
        let attempt =
            Attempt { question_id: question.id.clone(), topic: question.topic.clone(), outcome, at: now };
        self.store.record(&attempt, card, exercise)?;
        Ok(feedback)
    }

    /// Ana ekranın ve MCP'nin kullandığı genel durum.
    pub fn overview(&mut self, now: i64) -> Result<Overview> {
        self.reload_custom_questions()?;
        let attempts = self.store.attempts()?;
        let cards = self.store.cards()?;
        let jobs = self.store.jobs()?;
        let mastery = mastery_by_topic(&attempts);
        let demand = demand(&jobs);
        let levels = self.levels(None, &mastery)?;

        let mut topics: Vec<TopicView> = self
            .bank
            .topics
            .iter()
            .map(|topic| {
                let ids = || self.bank.questions.iter().filter(|q| q.topic == topic.id);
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
            .map(|SavedJob { id, job }| Ok(JobView::new(id, job, self.store.documents(id)?, &mastery)))
            .collect::<Result<_>>()?;
        Ok(Overview {
            due: cards
                .iter()
                .filter(|(id, card)| card.due <= now && self.bank.question(id).is_some())
                .count(),
            answered: attempts.len(),
            traps: self.traps(&attempts),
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
        Job { company: String::new(), role, from_posting: true, topics: self.topics_in(text) }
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
        self.store.update_job(id, &known)?;
        Ok(id)
    }

    pub fn update_job(&mut self, id: i64, job: &Job) -> Result<()> {
        self.check_job(job)?;
        self.store.update_job(id, job)
    }

    pub fn remove_job(&mut self, id: i64) -> Result<()> {
        self.store.remove_job(id)
    }

    /// Belgeyi işe bağlar ve metninde geçen konuları işe ekler. Yeni eklenen konu sayısını döndürür.
    pub fn attach(&mut self, job: i64, name: &str, content: &[u8]) -> Result<usize> {
        let text = documents::text_of(name, content)?;
        let mut known = self.saved_job(job)?;
        self.store.add_document(job, name, &text, content)?;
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
        merge(&mut saved.topics, found.iter().filter_map(|requirement| requirement.topic.clone()).collect());
        self.store.update_job(job, &saved)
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
        // Bir tur 7 sorudur; daha çoğu istendiyse konunun kalan sorularıyla tamamlanır.
        let levels = self.levels(Some(level), &mastery_by_topic(&self.store.attempts()?))?;
        let gap = |question: &Question| {
            question.level.map_or(u8::MAX, |level| level.distance(levels[&question.topic]))
        };
        let mut rest: Vec<&Question> =
            self.bank.questions.iter().filter(|question| topics.contains(&question.topic)).collect();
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
            level: LevelChoice::parse(&get("level", "auto")?).unwrap_or_default(),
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
        if settings.lang != self.lang {
            self.lang = settings.lang;
            self.bank = Bank::embedded(self.lang)?;
            self.reload_custom_questions()?;
        }
        Ok(())
    }

    /// Günlük otomatik üretimin sırası geldiyse `true` döner ve sırayı kullanılmış sayar.
    ///
    /// Önce işaretleyip sonra üretmek bilinçli: üretim hata verirse uygulama her açılışta
    /// yeniden deneyip kullanıcının kotasını harcamasın.
    pub fn take_daily_batch(&mut self, now: i64) -> Result<bool> {
        let last = self.store.setting("last_batch")?.and_then(|text| text.parse::<i64>().ok());
        let ready = last.is_none_or(|last| now - last >= AUTO_BATCH_EVERY);
        if ready {
            self.store.set_setting("last_batch", &now.to_string())?;
        }
        Ok(ready)
    }

    /// Mentora verilecek çalışma özeti: en riskli `count` konu ve onlarda var olan sorular.
    pub fn brief(&mut self, count: usize, now: i64) -> Result<Brief> {
        let overview = self.overview(now)?;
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
            })
            .collect();
        let ids: Vec<&str> = overview.topics.iter().take(count).map(|topic| topic.id.as_str()).collect();
        let documents = self.brief_documents(&ids, &overview.jobs)?;
        let mut roles: Vec<String> = overview.jobs.into_iter().map(|job| job.job.role).collect();
        roles.sort();
        roles.dedup();
        Ok(Brief { lang: self.lang, profile: self.settings()?.profile, roles, documents, topics })
    }

    /// Egzersizin özeti: verilen konular, istenen seviye ve var olan sorular.
    pub fn exercise_brief(&mut self, topics: &[Topic], level: LevelChoice, now: i64) -> Result<Brief> {
        let mut brief = self.brief(0, now)?;
        let ids: Vec<&str> = topics.iter().map(|topic| topic.id.as_str()).collect();
        let jobs = self.overview(now)?.jobs;
        brief.documents = self.brief_documents(&ids, &jobs)?;
        let mastery = mastery_by_topic(&self.store.attempts()?);
        let levels = self.levels(Some(level), &mastery)?;
        brief.topics = topics
            .iter()
            .map(|topic| BriefTopic {
                id: topic.id.clone(),
                name: topic.name.clone(),
                score: mastery.get(&topic.id).copied(),
                // Henüz açılmamış konu listede yoktur; ölçülmemiş sayılır.
                level: levels.get(&topic.id).copied().unwrap_or_else(|| level.resolve(State::Unmeasured)),
                existing: self.existing(&topic.id),
            })
            .collect();
        Ok(brief)
    }

    fn existing(&self, topic: &str) -> Vec<String> {
        self.bank.questions.iter().filter(|q| q.topic == topic).map(|q| q.q.clone()).collect()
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

    /// Emin olup yanıldığın ve henüz düzeltmediğin sorular.
    fn traps(&self, attempts: &[Attempt]) -> Vec<Trap> {
        let mut seen: HashSet<&str> = HashSet::new();
        attempts
            .iter()
            // Yanıtlar yeniden eskiye geldiği için her sorunun yalnızca ilk kaydı günceldir.
            .filter(|attempt| seen.insert(&attempt.question_id))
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
