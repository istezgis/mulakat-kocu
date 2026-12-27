//! Uygulamanın iş kuralları.
//!
//! Bu paket arayüzü de MCP'yi de tanımaz; ikisi de bu paketi kullanır (Clean Architecture'daki
//! "Core" katmanı). Dışarıya açılan tek kapı [`Coach`] tipidir.
//!
//! Okuma sırası: `model` → `grading` → `schedule` → `mastery` → `session` → `store` → bu dosya.

/// Uygulamanın değişmeyen kimliği. Görünen ad değişse de kayıtların yeri değişmesin diye ayrı.
/// `src-tauri/tauri.conf.json` içindeki `identifier` ile aynı olmalıdır; bunu bir test denetler.
pub const APP_ID: &str = "com.istezgis.interviewcoach";

pub mod content;
pub mod error;
pub mod grading;
pub mod mastery;
pub mod model;
pub mod schedule;
pub mod session;
pub mod store;
pub mod view;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rand::Rng;

use content::Bank;
use error::{Error, Result};
use model::{Answer, Job, Lang, Outcome, Question};
use session::Scope;
use store::{Attempt, Store};
use view::{Brief, BriefTopic, Feedback, JobView, Overview, QuestionView, Settings, TopicView, Trap};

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
        for question in self.store.custom_questions()? {
            let same_lang = question.origin.as_ref().is_none_or(|origin| origin.lang == self.lang);
            if same_lang && self.bank.question(&question.id).is_none() {
                self.bank.add(question)?;
            }
        }
        Ok(())
    }

    /// Yeni bir tur hazırlar.
    pub fn start(&mut self, scope: &Scope, now: i64, rng: &mut impl Rng) -> Result<Vec<QuestionView>> {
        self.reload_custom_questions()?;
        let cards = self.store.cards()?;
        let mastery = mastery_by_topic(&self.store.attempts()?);
        let demand = demand(&self.store.jobs()?);
        let input = session::Input {
            questions: &self.bank.questions,
            cards: &cards,
            mastery: &mastery,
            demand: &demand,
            now,
        };
        let planned = session::plan(&input, scope, rng);
        Ok(planned
            .iter()
            .filter_map(|item| {
                let question = self.bank.question(&item.question_id)?;
                Some(QuestionView::new(question, self.bank.topic_name(&question.topic), item.reason, rng))
            })
            .collect())
    }

    /// Yanıtı değerlendirir, kaydeder ve öğretici geri bildirimi döndürür.
    pub fn answer(
        &mut self,
        question_id: &str,
        answer: &Answer,
        confident: bool,
        now: i64,
    ) -> Result<Feedback> {
        let question =
            self.bank.question(question_id).ok_or_else(|| Error::UnknownQuestion(question_id.to_string()))?;
        let outcome = grading::grade(question, answer, confident)?;
        let card = schedule::next(self.store.cards()?.get(question_id).copied(), outcome, now);
        let feedback = Feedback::new(question, outcome, card.interval, self.bank.videos(&question.topic));
        let attempt = Attempt { question_id: question.id.clone(), topic: question.topic.clone(), outcome };
        self.store.record(&attempt, card, now)?;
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

        let mut topics: Vec<TopicView> = self
            .bank
            .topics
            .iter()
            .map(|topic| {
                let ids = || self.bank.questions.iter().filter(|q| q.topic == topic.id);
                TopicView {
                    id: topic.id.clone(),
                    name: topic.name.clone(),
                    score: mastery.get(&topic.id).copied(),
                    seen: ids().filter(|q| cards.contains_key(&q.id)).count(),
                    total: ids().count(),
                    jobs: demand.get(&topic.id).copied().unwrap_or(0),
                }
            })
            .collect();
        // En riskli önce: ölçülmüş zayıflar, sonra ölçülmemişler (çok istenen önce), en sonda güçlüler.
        topics
            .sort_by(|a, b| a.risk_order().partial_cmp(&b.risk_order()).unwrap_or(std::cmp::Ordering::Equal));

        let active_days = self.store.active_days_ago(now)?;
        Ok(Overview {
            due: cards
                .iter()
                .filter(|(id, card)| card.due <= now && self.bank.question(id).is_some())
                .count(),
            answered: attempts.len(),
            streak: streak(&active_days),
            recent_days: (0..7).map(|day| active_days.contains(&day)).collect(),
            traps: self.traps(&attempts),
            jobs: jobs.iter().map(|job| JobView::new(job, &mastery)).collect(),
            topics,
        })
    }

    /// JSON metninden iş listesini içe aktarır. Bilinmeyen konu varsa hiçbir şey değişmez.
    pub fn import_jobs(&mut self, json: &str) -> Result<usize> {
        let jobs: Vec<Job> = serde_json::from_str(json)?;
        jobs.iter().try_for_each(|job| self.check_job(job))?;
        self.store.replace_jobs(&jobs)?;
        Ok(jobs.len())
    }

    pub fn add_job(&mut self, job: &Job) -> Result<()> {
        self.check_job(job)?;
        self.store.add_job(job)
    }

    pub fn remove_job(&mut self, company: &str, role: &str) -> Result<()> {
        let mut jobs = self.store.jobs()?;
        jobs.retain(|job| job.company != company || job.role != role);
        self.store.replace_jobs(&jobs)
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
                existing: self
                    .bank
                    .questions
                    .iter()
                    .filter(|question| question.topic == topic.id)
                    .map(|question| question.q.clone())
                    .collect(),
            })
            .collect();
        let mut roles: Vec<String> = overview.jobs.into_iter().map(|job| job.job.role).collect();
        roles.sort();
        roles.dedup();
        Ok(Brief { lang: self.lang, profile: self.settings()?.profile, roles, topics })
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

/// Kayıtlı dili okur; kayıt yoksa ya da tanınmıyorsa Türkçe.
fn read_lang(store: &Store) -> Result<Lang> {
    Ok(match store.setting("lang")?.as_deref() {
        Some("en") => Lang::En,
        _ => Lang::Tr,
    })
}

/// Konu → o konuyu isteyen iş sayısı.
fn demand(jobs: &[Job]) -> HashMap<String, usize> {
    let mut demand = HashMap::new();
    for topic in jobs.iter().flat_map(|job| &job.topics) {
        *demand.entry(topic.clone()).or_default() += 1;
    }
    demand
}

/// Arka arkaya çalışılan gün sayısı. Bugün henüz çalışılmadıysa dünden sayar.
fn streak(days_ago: &[i64]) -> usize {
    let start = i64::from(!days_ago.contains(&0));
    (start..).take_while(|day| days_ago.contains(day)).count()
}
