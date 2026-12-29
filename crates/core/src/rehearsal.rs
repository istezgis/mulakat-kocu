//! Mülakat provası: soruların sırası, takip sorusu ve süre.
//!
//! Bu dosya ne mentoru ne mikrofonu bilir; yalnızca "şimdi ne olmalı?" sorusunu yanıtlar. Her
//! adımdan sonra prova kaydedilir, uygulama kapanırsa kaldığı yerden sürer.
//!
//! ```text
//! Question ──cevap──▶ Deciding ──takip sorusu──▶ FollowUp ──cevap──▶ sonraki Question
//!     │                  └──gerek yok──────────────────────────────▶ sonraki Question
//!     └──geçildi ya da süre doldu──▶ sonraki Question / Done
//! ```

use serde::{Deserialize, Serialize};

use crate::asking::{Beat, Complaint, Why};
use crate::error::{Error, Result};
use crate::model::Lang;
use crate::speech::Speech;

/// Bir sorunun tam puanı; vaka ölçütleriyle aynı ölçek.
pub const FULL_POINTS: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Written,
    Voice,
    Video,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// İK ve tanışma görüşmesi.
    Intro,
    Technical,
    Case,
    Mixed,
}

/// Kullanıcının prova başlamadan yaptığı seçimler. Dil arayüzün dilinden bağımsızdır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    /// İş silinirse `None` olur, prova kalır.
    pub job: Option<i64>,
    pub lang: Lang,
    pub format: Format,
    pub kind: Kind,
    pub minutes: u32,
}

impl Setup {
    /// Süreye sığacak ana soru sayısı. Her soruya takip sorusuyla birlikte üç dakika kadar,
    /// vakaya altı dakika kadar düşer.
    pub fn questions(&self) -> usize {
        let minutes = self.minutes.clamp(10, 30) as usize;
        match self.kind {
            Kind::Case => (minutes / 6).max(1),
            _ => minutes / 3,
        }
    }
}

/// Mentorun prova başında yazdığı soru. Soru dışındaki her şey cevap verilene kadar gizlidir.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Planned {
    pub question: String,
    pub topic: Option<String>,
    /// Sorunun ölçtüğü fikir, `Question::concept` ile aynı biçimde.
    pub concept: Option<String>,
    /// İyi bir cevapta aranacaklar. Soruyla birlikte, cevaptan önce yazılır.
    pub looks_for: Vec<String>,
    /// Sorunun neyi ölçtüğü, tek cümle. Eski provalarda boş.
    #[serde(default)]
    pub measures: String,
    /// Zayıf cevabın düştüğü tuzak.
    #[serde(default)]
    pub trap: String,
    #[serde(default)]
    pub beat: Option<Beat>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    /// Plandaki sırası, 0'dan başlar.
    pub question: usize,
    pub asked: String,
    pub follow_up: bool,
    /// Boş metin: soru geçildi.
    pub text: String,
    pub seconds: u32,
    /// Yalnızca sesli cevapta.
    #[serde(default)]
    pub speech: Option<Speech>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
enum Stage {
    Question,
    /// Cevap kaydedildi; takip sorusu gerekip gerekmediğine mentor bakacak.
    Deciding,
    FollowUp {
        asked: String,
    },
    Done,
}

/// Ekranın göstereceği an.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "at", rename_all = "lowercase")]
pub enum Step {
    Ask { asked: String, follow_up: bool, number: usize, total: usize },
    Deciding,
    Done,
}

/// Yabancı dilde söylenen bir cümle ve düzeltilmişi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fix {
    pub said: String,
    pub better: String,
    pub why: String,
}

/// Bir ana sorunun ve takibinin değerlendirmesi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Review {
    pub question: usize,
    pub points: u8,
    pub good: String,
    pub missing: String,
    pub strong: String,
    /// Yalnızca İngilizce provada dolar.
    #[serde(default)]
    pub fixes: Vec<Fix>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub author: String,
    pub at: i64,
    pub summary: String,
    pub reviews: Vec<Review>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rehearsal {
    /// Veritabanı kimliği; henüz kaydedilmemişse 0.
    #[serde(default)]
    pub id: i64,
    pub at: i64,
    pub setup: Setup,
    pub company: String,
    pub role: String,
    pub author: String,
    pub plan: Vec<Planned>,
    pub replies: Vec<Reply>,
    /// Sıradaki ana soru.
    next: usize,
    stage: Stage,
    #[serde(default)]
    pub report: Option<Report>,
    /// Tekrara eklenmiş sorular; düğme ikinci kez basılmasın.
    #[serde(default)]
    pub repeated: Vec<usize>,
    /// "Bu soru kötü" denenler.
    #[serde(default)]
    pub complaints: Vec<Complaint>,
}

impl Rehearsal {
    pub fn new(
        setup: Setup,
        company: String,
        role: String,
        author: String,
        plan: Vec<Planned>,
        at: i64,
    ) -> Result<Self> {
        if plan.is_empty() || plan.iter().any(|planned| planned.question.trim().is_empty()) {
            return Err(Error::InvalidContent {
                id: "prova".into(),
                reason: "prova planında soru yok".into(),
            });
        }
        Ok(Self {
            id: 0,
            at,
            setup,
            company,
            role,
            author,
            plan,
            replies: Vec::new(),
            next: 0,
            stage: Stage::Question,
            report: None,
            repeated: Vec::new(),
            complaints: Vec::new(),
        })
    }

    pub fn step(&self) -> Step {
        let ask = |asked: &str, follow_up| Step::Ask {
            asked: asked.to_string(),
            follow_up,
            number: self.next + 1,
            total: self.plan.len(),
        };
        match &self.stage {
            Stage::Question => ask(&self.plan[self.next].question, false),
            Stage::FollowUp { asked } => ask(asked, true),
            Stage::Deciding => Step::Deciding,
            Stage::Done => Step::Done,
        }
    }

    /// Kullanıcının cevap verirken geçirdiği süre; mentorun düşündüğü süre sayılmaz.
    pub fn spent(&self) -> u32 {
        self.replies.iter().map(|reply| reply.seconds).sum()
    }

    /// Ekrandaki soruya verilen cevap. Boş metin soruyu geçer; geçilen soruya takip sorusu gelmez.
    pub fn answer(&mut self, text: &str, seconds: u32, speech: Option<Speech>) -> Result<()> {
        let Step::Ask { asked, follow_up, .. } = self.step() else {
            return Err(self.unexpected());
        };
        let text = text.trim().to_string();
        let skipped = text.is_empty();
        self.replies.push(Reply { question: self.next, asked, follow_up, text, seconds, speech });
        if follow_up || skipped || self.is_time_up() {
            self.advance();
        } else {
            self.stage = Stage::Deciding;
        }
        Ok(())
    }

    /// Mentorun kararı: takip sorusu ya da `None`. Mentora ulaşılamazsa da `None` ile sürülür.
    pub fn follow_up(&mut self, asked: Option<String>) -> Result<()> {
        if self.stage != Stage::Deciding {
            return Err(self.unexpected());
        }
        match asked.map(|asked| asked.trim().to_string()).filter(|asked| !asked.is_empty()) {
            Some(asked) => self.stage = Stage::FollowUp { asked },
            None => self.advance(),
        }
        Ok(())
    }

    /// Kullanıcı ekrandaki soruyu kötü buldu. Ana soruysa yerine yenisi yazılacak soruyu döndürür;
    /// takip sorusunun yerine yenisi yazılmaz, sıradakine geçilir.
    pub fn complain(&mut self, why: Why) -> Result<Option<String>> {
        let Step::Ask { asked, follow_up, .. } = self.step() else {
            return Err(self.unexpected());
        };
        // Yenisi yazılamayıp yeniden denenirse aynı şikâyet ikinci kez yazılmaz.
        self.complaints.retain(|one| one.question != asked);
        self.complaints.push(Complaint { question: asked.clone(), why });
        if follow_up {
            self.advance();
            return Ok(None);
        }
        Ok(Some(asked))
    }

    /// Kötü bulunan sorunun yerine yenisini koyar. Mentor yazarken kullanıcı ilerlediyse hata verir.
    pub fn replace(&mut self, old: &str, new: Planned) -> Result<()> {
        if self.stage != Stage::Question || self.plan[self.next].question != old {
            return Err(self.unexpected());
        }
        self.plan[self.next] = new;
        Ok(())
    }

    /// Ekrandaki ana sorunun görüşmedeki yeri. Eski provalarda yazmaz.
    pub fn beat(&self) -> Beat {
        self.plan.get(self.next).and_then(|planned| planned.beat).unwrap_or(match self.setup.kind {
            Kind::Intro => Beat::Behavioural,
            Kind::Case => Beat::Design,
            Kind::Technical | Kind::Mixed => Beat::Technical,
        })
    }

    /// Kullanıcı erken bitirdi. Verdiği cevaplar değerlendirilir.
    pub fn end(&mut self) {
        self.stage = Stage::Done;
    }

    /// Değerlendirilecek ana sorular: en az bir cevabı olanlar.
    pub fn answered(&self) -> Vec<usize> {
        let mut found: Vec<usize> =
            self.replies.iter().filter(|reply| !reply.text.is_empty()).map(|reply| reply.question).collect();
        found.dedup();
        found
    }

    /// Değerlendirilen soruların ortalaması, 0 ile 1 arası. Quiz skoruna katılmaz.
    pub fn score(&self) -> Option<f64> {
        let reviews = &self.report.as_ref()?.reviews;
        let points: u32 = reviews.iter().map(|review| u32::from(review.points)).sum();
        (!reviews.is_empty()).then(|| f64::from(points) / (reviews.len() as f64 * f64::from(FULL_POINTS)))
    }

    fn is_time_up(&self) -> bool {
        self.spent() >= self.setup.minutes * 60
    }

    fn advance(&mut self) {
        self.next += 1;
        self.stage =
            if self.next >= self.plan.len() || self.is_time_up() { Stage::Done } else { Stage::Question };
    }

    /// Aynı düğmeye iki kez basılması gibi: istek, provanın bulunduğu adıma uymuyor.
    fn unexpected(&self) -> Error {
        Error::InvalidContent { id: "prova".into(), reason: "prova başka bir adımda".into() }
    }
}

/// Provanın ekrana giden hâli. Aranan noktalar cevaptan önce sızmasın diye plan verilmez.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RehearsalView {
    pub id: i64,
    pub at: i64,
    pub setup: Setup,
    pub company: String,
    pub role: String,
    pub step: Step,
    /// Cevaplarken geçen saniye.
    pub spent: u32,
    pub replies: Vec<Reply>,
    pub score: Option<f64>,
    pub report: Option<Report>,
    /// Soru → konusu; konusu yoksa o sorudan quiz başlatılamaz ve tekrara eklenemez.
    pub topics: Vec<Option<String>>,
    pub repeated: Vec<usize>,
}

impl From<Rehearsal> for RehearsalView {
    fn from(from: Rehearsal) -> Self {
        Self {
            step: from.step(),
            spent: from.spent(),
            score: from.score(),
            topics: from.plan.into_iter().map(|planned| planned.topic).collect(),
            id: from.id,
            at: from.at,
            setup: from.setup,
            company: from.company,
            role: from.role,
            replies: from.replies,
            report: from.report,
            repeated: from.repeated,
        }
    }
}
