//! İşe hazırlık: şartlara göre skor ve vaka çalışmaları.
//!
//! `Coach`'un bu konudaki yöntemleri ayrı dosyada durur (C#'taki `partial class`).

use crate::asking::{Beat, Complaint};
use crate::cases;
use crate::companies::{self, Company, CompanyView};
use crate::error::{Error, Result};
use crate::level::{Level, LevelChoice};
use crate::mastery::State;
use crate::model::{Body, Case, CaseResult, Origin, Question, Requirement, Topic};
use crate::readiness::{self, JobReadiness, LastRehearsal};
use crate::rehearsal::{Planned, Rehearsal, Setup};
use crate::schedule::{Card, DAY};
use crate::view::{Brief, BriefDocument};
use crate::{Coach, DOCUMENT_CHARS};

/// Mentorun vaka yazmak için bilmesi gerekenler.
pub struct CaseBrief {
    pub brief: Brief,
    pub role: String,
    pub requirements: Vec<Requirement>,
    /// Şirketin ne yaptığı, ürünleri ve teknolojileri; araştırılmadıysa boş.
    pub company: Vec<String>,
    pub level: Level,
}

/// Mentorun prova planlamak için bilmesi gerekenler.
pub struct RehearsalBrief {
    pub setup: Setup,
    pub case: CaseBrief,
    /// Bu iş için önceki provalarda sorulanlar; yeniden sorulmaz.
    pub asked_before: Vec<String>,
    /// Kullanıcının kötü bulduğu sorular, bütün işlerden; en yenisi önce.
    pub complaints: Vec<Complaint>,
}

/// Önceki provalardan mentora hatırlatılacak soru sayısı.
const MAX_ASKED_BEFORE: usize = 20;
/// Mentora hatırlatılacak "Bu soru kötü" sayısı.
const MAX_COMPLAINTS: usize = 8;
/// Tekrara eklenen sorunun ilk kartı: yarın sorulur.
const FIRST_CARD: Card = Card { interval: 1.0, ease: 2.5, due: 0, streak: 0 };

impl Coach {
    /// Her işe ne kadar hazır olduğun: ilandaki şartlar, quiz yanıtları ve vaka puanları birlikte.
    pub fn readiness(&mut self) -> Result<Vec<JobReadiness>> {
        self.reload_custom_questions()?;
        let jobs = self
            .store
            .jobs()?
            .into_iter()
            .map(|saved| Ok((saved.clone(), self.store.requirements(saved.id)?)))
            .collect::<Result<Vec<_>>>()?;
        let name = |id: &str| self.bank.topic_name(id).to_string();
        let mut found =
            readiness::of_jobs(&jobs, &self.store.attempts()?, &self.store.case_results()?, &name);
        let rehearsals = self.store.rehearsals()?;
        for row in &mut found {
            let own = rehearsals.iter().filter(|one| one.setup.job == Some(row.job));
            let scored: Vec<_> = own.filter_map(|one| Some((one.at, one.score()?))).collect();
            row.rehearsal = scored.first().map(|(at, score)| LastRehearsal {
                at: *at,
                score: *score,
                count: scored.len(),
            });
        }
        Ok(found)
    }

    /// İşin şirketi hakkında bildiklerimiz. İnternete çıkmaz.
    pub fn company(&self, job: i64, now: i64) -> Result<CompanyView> {
        let name = self.saved_job(job)?.company;
        let company = self.store.company(&companies::key(&name))?;
        let stale = company.as_ref().is_some_and(|company| company.is_stale(now));
        Ok(CompanyView { skip: companies::skip(&name), company, stale })
    }

    /// Vakaya ve provaya verilecek kaynaklı cümleler.
    fn company_context(&self, name: &str) -> Result<Vec<String>> {
        let company = self.store.company(&companies::key(name))?;
        Ok(company.map(|company| company.context()).unwrap_or_default())
    }

    /// Aramaya çıkacak tek bilgi: şirketin ve rolün adı.
    pub fn company_to_find(&self, job: i64) -> Result<(String, String)> {
        let job = self.saved_job(job)?;
        match companies::skip(&job.company) {
            None => Ok((job.company, job.role)),
            Some(_) => {
                Err(Error::InvalidContent { id: job.company, reason: "şirket adı belli değil".into() })
            }
        }
    }

    pub fn save_company(&self, company: &Company) -> Result<()> {
        self.store.save_company(&companies::key(&company.name), company)
    }

    /// İşe özel vakalar ve ardından hazır vakalar.
    pub fn cases(&self, job: Option<i64>) -> Result<Vec<Case>> {
        let mut all = job.map(|job| self.store.cases(job)).transpose()?.unwrap_or_default();
        all.extend(cases::built_in(self.lang)?);
        Ok(all)
    }

    pub fn case(&self, id: &str, job: Option<i64>) -> Result<Case> {
        let found = self.cases(job)?.into_iter().find(|case| case.id == id);
        found.ok_or_else(|| Error::InvalidContent { id: id.into(), reason: "vaka bulunamadı".into() })
    }

    pub fn add_case(&self, job: i64, case: &Case) -> Result<()> {
        cases::validate(case)?;
        self.store.add_case(Some(job), case)
    }

    pub fn add_case_result(&self, result: &CaseResult) -> Result<()> {
        self.store.add_case_result(result)
    }

    pub fn case_results(&self) -> Result<Vec<CaseResult>> {
        self.store.case_results()
    }

    /// Bir iş için vaka yazdırırken mentora verilecekler.
    pub fn case_brief(&mut self, job: i64, level: LevelChoice, now: i64) -> Result<CaseBrief> {
        let saved = self.saved_job(job)?;
        let topics: Vec<Topic> =
            self.bank.topics.iter().filter(|topic| saved.topics.contains(&topic.id)).cloned().collect();
        let brief = self.exercise_brief(&topics, level, now)?;
        // Vaka birkaç konuyu birden ölçer: "Otomatik" ölçülmüş konuların ortalamasına bakar.
        let scores: Vec<f64> = brief.topics.iter().filter_map(|topic| topic.score).collect();
        let average = (!scores.is_empty()).then(|| scores.iter().sum::<f64>() / scores.len() as f64);
        Ok(CaseBrief {
            level: level.resolve(State::of(average)),
            requirements: self.store.requirements(job)?,
            company: self.company_context(&saved.company)?,
            role: saved.role,
            brief,
        })
    }

    /// Prova planı için mentora verilecekler. Dil arayüzün değil, provanın dilidir.
    pub fn rehearsal_brief(&mut self, setup: Setup, now: i64) -> Result<RehearsalBrief> {
        let job = setup
            .job
            .ok_or_else(|| Error::InvalidContent { id: "prova".into(), reason: "iş seçilmedi".into() })?;
        let saved = self.saved_job(job)?;
        // Kullanıcının seçtiği genel seviye; önceden hep "Otomatik" gidiyordu ve seçim provayı etkilemiyordu.
        let level = self.settings()?.level;
        let mut case = self.case_brief(job, level, now)?;
        case.brief.lang = setup.lang;
        // Yalnızca bu işin ilanı: aynı konuları isteyen başka ilanlar provayı bulandırırdı.
        let text = self.store.document_texts(job)?.join("\n\n");
        let text: String = text.chars().take(DOCUMENT_CHARS).collect();
        case.brief.documents =
            if text.is_empty() { Vec::new() } else { vec![BriefDocument { role: saved.role.clone(), text }] };
        case.company = self
            .store
            .company(&companies::key(&saved.company))?
            .map(|company| company.interview_context())
            .unwrap_or_default();
        let past = self.store.rehearsals()?;
        let complaints =
            past.iter().flat_map(|one| one.complaints.iter().rev()).take(MAX_COMPLAINTS).cloned().collect();
        let asked_before = past
            .into_iter()
            .filter(|one| one.setup.job == Some(job))
            .flat_map(|one| one.plan)
            // Kapanış sorusu her görüşmede aynıdır.
            .filter(|planned| planned.beat != Some(Beat::Closing))
            .map(|planned| planned.question)
            .take(MAX_ASKED_BEFORE)
            .collect();
        Ok(RehearsalBrief { setup, case, asked_before, complaints })
    }

    pub fn start_rehearsal(
        &self,
        setup: Setup,
        author: &str,
        plan: Vec<Planned>,
        now: i64,
    ) -> Result<Rehearsal> {
        let job = self.saved_job(setup.job.unwrap_or_default())?;
        let mut rehearsal = Rehearsal::new(setup, job.company, job.role, author.into(), plan, now)?;
        rehearsal.id = self.store.save_rehearsal(&rehearsal)?;
        Ok(rehearsal)
    }

    pub fn save_rehearsal(&self, rehearsal: &Rehearsal) -> Result<()> {
        self.store.save_rehearsal(rehearsal).map(|_| ())
    }

    pub fn rehearsals(&self) -> Result<Vec<Rehearsal>> {
        self.store.rehearsals()
    }

    pub fn rehearsal(&self, id: i64) -> Result<Rehearsal> {
        let found = self.store.rehearsals()?.into_iter().find(|one| one.id == id);
        found.ok_or_else(|| Error::InvalidContent { id: id.to_string(), reason: "prova bulunamadı".into() })
    }

    pub fn remove_rehearsal(&self, id: i64) -> Result<()> {
        self.store.remove_rehearsal(id)
    }

    /// Provada zorlanılan soruyu aralıklı tekrara ekler; yarın sorulur. Quiz yanıtı yazılmaz.
    pub fn repeat_later(&mut self, id: i64, index: usize, now: i64) -> Result<Rehearsal> {
        let mut rehearsal = self.rehearsal(id)?;
        if rehearsal.repeated.contains(&index) {
            return Ok(rehearsal);
        }
        let missing =
            || Error::InvalidContent { id: id.to_string(), reason: "bu soru tekrara eklenemez".into() };
        let planned = rehearsal.plan.get(index).ok_or_else(missing)?;
        let review = rehearsal
            .report
            .as_ref()
            .and_then(|report| report.reviews.iter().find(|review| review.question == index))
            .ok_or_else(missing)?;
        let filled = |text: &str| if text.is_empty() { review.strong.clone() } else { text.to_string() };
        let question = Question {
            id: format!("rehearsal-{id}-{index}"),
            topic: planned.topic.clone().ok_or_else(missing)?,
            q: planned.question.clone(),
            code: None,
            explain: review.strong.clone(),
            mentor: filled(&review.missing),
            level: None,
            concept: planned.concept.clone(),
            successor: None,
            // Arayüzün dili: İngilizce provanın sorusu Türkçe arayüzde de gelsin.
            origin: Some(Origin {
                author: rehearsal.author.clone(),
                lang: self.lang,
                source: None,
                video: None,
            }),
            body: Body::Recall { points: planned.looks_for.clone() },
        };
        // Kavram daha önce çalışıldıysa yeni kart açılmaz, onunki öne çekilir; soru onun yeni yüzü olur.
        let concept = question.concept().to_string();
        let record = self.record(None, now)?;
        let known = crate::session::latest_by_concept(&self.bank.questions, &record.last)
            .get(concept.as_str())
            .and_then(|known| Some((known.id.clone(), *record.cards.get(&known.id)?)));
        let tomorrow = now + DAY;
        let (card_of, card) = match known {
            Some((known, card)) => (known, Card { due: card.due.min(tomorrow), ..card }),
            None => (question.id.clone(), Card { due: tomorrow, ..FIRST_CARD }),
        };
        self.add_question(question)?;
        self.store.set_card(&card_of, card)?;
        rehearsal.repeated.push(index);
        self.store.save_rehearsal(&rehearsal)?;
        Ok(rehearsal)
    }
}
