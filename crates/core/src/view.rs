//! Arayüze giden veriler (DTO). Arayüz, soru yanıtlanmadan doğru cevabı görmez.

use std::collections::HashMap;

use rand::Rng;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

use crate::level::{Level, LevelChoice};
use crate::mastery::State;
use crate::model::{Body, Document, Job, Lang, Outcome, Question, Video, WrongOption};
use crate::session::Reason;

#[derive(Debug, Clone, Serialize)]
pub struct QuestionView {
    pub id: String,
    pub topic: String,
    pub reason: Reason,
    pub q: String,
    pub code: Option<String>,
    pub kind: &'static str,
    /// Karıştırılmış şıklar ya da adımlar. Açık uçlu soruda beklenen noktalar:
    /// arayüz bunları kullanıcı kendi cevabını düşündükten sonra açar.
    pub options: Vec<String>,
    /// Soruyu yapay zekâ ürettiyse adı.
    pub author: Option<String>,
    /// Bu soruya verilen son yanıt. Ekran "neden bu soru?" cümlesini buradan kurar; yoksa yazmaz.
    pub last: Option<LastAnswer>,
    /// Kendisi yeni, ama zamanı gelen bir kavram için seçildi: o kavrama verilen son yanıt.
    pub related: Option<LastAnswer>,
    /// `None`: seviyesi bilinmiyor.
    pub level: Option<Level>,
    /// İstenen seviye bulunamadıysa o seviye; ekran bunu söyler.
    pub wanted: Option<Level>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LastAnswer {
    /// Unix saniyesi.
    pub at: i64,
    pub outcome: Outcome,
}

impl QuestionView {
    pub fn new(question: &Question, topic: &str, reason: Reason, rng: &mut impl Rng) -> Self {
        let (kind, options) = match &question.body {
            Body::Choice { answer, wrong } => {
                let mut options: Vec<_> = wrong.iter().map(|option| option.t.clone()).collect();
                options.push(answer.clone());
                options.shuffle(rng);
                ("choice", options)
            }
            Body::Order { steps } => {
                let mut options = steps.clone();
                // Karışım tesadüfen doğru sıraya denk gelirse yeniden karıştır.
                while options == *steps {
                    options.shuffle(rng);
                }
                ("order", options)
            }
            Body::Recall { points } => ("recall", points.clone()),
        };
        Self {
            id: question.id.clone(),
            topic: topic.to_string(),
            reason,
            q: question.q.clone(),
            code: question.code.clone(),
            kind,
            options,
            author: question.origin.as_ref().map(|origin| origin.author.clone()),
            last: None,
            related: None,
            level: question.level,
            wanted: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Feedback {
    pub outcome: Outcome,
    pub correct: bool,
    /// Doğru şık; sıralamada boş.
    pub answer: Option<String>,
    /// Yanlış şıkların gerekçeleri.
    pub wrong: Vec<WrongOption>,
    /// Sıralamada doğru sıra.
    pub steps: Vec<String>,
    pub explain: String,
    pub mentor: String,
    /// Kaç gün sonra yeniden sorulacak.
    pub next_in_days: f64,
    pub source: Option<String>,
    pub videos: Vec<Video>,
}

impl Feedback {
    pub fn new(question: &Question, outcome: Outcome, next_in_days: f64, topic_videos: &[Video]) -> Self {
        let (answer, wrong, steps) = match &question.body {
            Body::Choice { answer, wrong } => (Some(answer.clone()), wrong.clone(), Vec::new()),
            Body::Order { steps } => (None, Vec::new(), steps.clone()),
            Body::Recall { .. } => (None, Vec::new(), Vec::new()),
        };
        let origin = question.origin.as_ref();
        let own_video = origin.and_then(|origin| origin.video.clone());
        // Sorunun kendi videosu varsa o; yoksa yalnızca zorlanılan soruda konu videoları.
        let videos = match own_video {
            Some(video) => vec![video],
            None if outcome == Outcome::Solid => Vec::new(),
            None => topic_videos.to_vec(),
        };
        Self {
            outcome,
            correct: outcome.is_correct(),
            answer,
            wrong,
            steps,
            explain: question.explain.clone(),
            mentor: question.mentor.clone(),
            next_in_days,
            source: origin.and_then(|origin| origin.source.clone()),
            videos,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TopicView {
    pub id: String,
    pub name: String,
    /// `None`: hüküm vermek için yeterli yanıt yok.
    pub score: Option<f64>,
    pub state: State,
    pub seen: usize,
    pub total: usize,
    pub jobs: usize,
    /// Bu konuda sorulan seviye.
    pub level: Level,
    /// Konuya özel seçim. `None`: genel seçimi izler.
    pub own_level: Option<LevelChoice>,
    /// Kullanıcının kendi açtığı konu; yalnızca bunlar silinebilir.
    pub own: bool,
}

impl TopicView {
    /// Küçük değer = daha riskli.
    pub(crate) fn risk_order(&self) -> (u8, f64) {
        match (self.state, self.score) {
            (_, None) => (1, -(self.jobs as f64)),
            (State::Weak, Some(score)) => (0, score),
            (_, Some(score)) => (2, score),
        }
    }
}

/// Emin olunup yanlış yapılan soru.
#[derive(Debug, Clone, Serialize)]
pub struct Trap {
    pub topic: String,
    pub question: String,
    pub explain: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobView {
    pub id: i64,
    #[serde(flatten)]
    pub job: Job,
    pub documents: Vec<Document>,
    /// Ölçülmüş konuların ortalaması.
    pub score: Option<f64>,
    pub measured: usize,
}

impl JobView {
    pub fn new(id: i64, job: Job, documents: Vec<Document>, mastery: &HashMap<String, f64>) -> Self {
        let scores: Vec<f64> = job.topics.iter().filter_map(|topic| mastery.get(topic).copied()).collect();
        Self {
            id,
            job,
            documents,
            measured: scores.len(),
            score: (!scores.is_empty()).then(|| scores.iter().sum::<f64>() / scores.len() as f64),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    /// Bugün çözülebilecek, zamanı gelmiş tekrarlar.
    pub due: usize,
    /// Son yanıtı yanlış olan sorular.
    pub mistakes: usize,
    pub answered: usize,
    pub topics: Vec<TopicView>,
    pub traps: Vec<Trap>,
    pub jobs: Vec<JobView>,
}

/// Kullanıcının tercihleri.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub lang: Lang,
    pub theme: String,
    /// "auto", "claude", "chatgpt" ya da "off".
    pub mentor: String,
    /// Mentora verilecek kısa özgeçmiş. Yalnızca bu bilgisayarda durur ve mentora gönderilir.
    pub profile: String,
    /// İlk açılıştaki "Mentorunu seç" ekranı geçildi mi?
    #[serde(default)]
    pub setup_done: bool,
    /// Soruların genel seviyesi.
    #[serde(default)]
    pub level: LevelChoice,
    /// Yeni soru azalınca mentor arka planda yazsın mı?
    #[serde(default = "yes")]
    pub refill: bool,
    /// Sesli provada soru okunsun mu?
    #[serde(default = "yes")]
    pub read_aloud: bool,
    /// Soruyu okuyan sesin kimliği; boşsa kurulu en doğal ses.
    #[serde(default)]
    pub voice_tr: String,
    #[serde(default)]
    pub voice_en: String,
    /// Okuma hızı.
    #[serde(default)]
    pub voice_pace: Pace,
    /// Prova ekranındaki "Özgeçmişini ekle" önerisi bir kez gösterilir.
    #[serde(default)]
    pub profile_offered: bool,
    /// Sertifikada yazacak ad. Yalnızca bu bilgisayarda durur, mentora gönderilmez.
    #[serde(default)]
    pub certificate_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pace {
    Slow,
    #[default]
    Normal,
    Fast,
}

impl Pace {
    /// Olağan hızın kaç katı?
    pub fn factor(self) -> f32 {
        match self {
            Pace::Slow => 0.85,
            Pace::Normal => 1.0,
            Pace::Fast => 1.2,
        }
    }
}

fn yes() -> bool {
    true
}

/// Arka planda soru yazmanın bugünkü durumu.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Refill {
    /// Bugün eklenen soru; düğmeyle istenenler dahil.
    pub added: u32,
    /// Bugün arka planda kullanılan parti hakkı.
    pub batches: usize,
    pub max: usize,
    /// Neden bekliyor: "limit" (haftalık hak azaldı) ya da "unknown" (haftalık hak okunamadı).
    pub hold: Option<String>,
    /// Son parti hata verdiyse kodu.
    pub error: Option<String>,
}

/// Mentorun yeni soru yazmak için bilmesi gerekenler.
#[derive(Debug, Clone, Serialize)]
pub struct Brief {
    pub lang: Lang,
    pub profile: String,
    /// Başvurulan roller. Şirket adlarını biz eklemeyiz; kullanıcının belgesinde geçiyorsa orada kalır.
    pub roles: Vec<String>,
    /// Bu konuları isteyen işlere bağlanmış belgelerin baş kısımları.
    pub documents: Vec<BriefDocument>,
    /// Bu konuları isteyen ilanlardaki şartlar.
    pub requirements: Vec<String>,
    /// Bu konuları isteyen işverenlerin işi, birer cümleyle. Soruya sektör verir, soru konusu olmaz.
    pub fields: Vec<String>,
    pub topics: Vec<BriefTopic>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BriefDocument {
    pub role: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BriefTopic {
    pub id: String,
    pub name: String,
    pub score: Option<f64>,
    /// Yazılacak soruların seviyesi.
    pub level: Level,
    /// Aynısı yazılmasın diye var olan sorular.
    pub existing: Vec<Known>,
    /// Tekrarı yaklaşan ama başka sorusu olmayan kavramlar; farklı bir senaryoyla yeniden sorulmalı.
    pub vary: Vec<String>,
}

/// Bankada var olan bir soru, mentora anlatıldığı kadarıyla.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Known {
    pub concept: Option<String>,
    pub q: String,
}
