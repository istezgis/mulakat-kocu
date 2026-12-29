//! İşe hazırlık: şartlara göre skor ve vaka çalışmaları.
//!
//! `Coach`'un bu konudaki yöntemleri ayrı dosyada durur (C#'taki `partial class`).

use crate::Coach;
use crate::cases;
use crate::companies::{self, Company, CompanyView};
use crate::error::{Error, Result};
use crate::level::{Level, LevelChoice};
use crate::mastery::State;
use crate::model::{Case, CaseResult, Requirement, Topic};
use crate::readiness::{self, JobReadiness};
use crate::view::Brief;

/// Mentorun vaka yazmak için bilmesi gerekenler.
pub struct CaseBrief {
    pub brief: Brief,
    pub role: String,
    pub requirements: Vec<Requirement>,
    /// Şirketin ne yaptığı, ürünleri ve teknolojileri; araştırılmadıysa boş.
    pub company: Vec<String>,
    pub level: Level,
}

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
        Ok(readiness::of_jobs(&jobs, &self.store.attempts()?, &self.store.case_results()?, &name))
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
}
