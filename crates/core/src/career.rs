//! Meslekler, dört eğitimi kapsayan seviyeli sıra, projeler ve sertifika koşulları.

use std::collections::HashSet;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::courses::{self, Progress, Source};
use crate::{Error, Result};

const CAREER: &str = include_str!("../content/courses/tr/career.json");

/// Bütün sertifikalar alınınca verilen sertifikanın kimliği.
pub const ALL: &str = "all";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Career {
    /// Kolaydan zora seviyeler; her modül yalnızca bir seviyededir.
    pub stages: Vec<Stage>,
    pub roles: Vec<Role>,
    /// Rol haritası: bir yapay zekâ işinin başından sonuna yapılanlar.
    pub phases: Vec<Phase>,
    /// Aynı ekipteki diğer meslekler.
    pub others: Vec<Other>,
    pub sources: Vec<Source>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub id: String,
    pub title: String,
    pub goal: String,
    pub modules: Vec<String>,
    pub projects: Vec<Project>,
}

/// Gerçek iş. Programın dışında yapılır; yapıldığını kullanıcı söyler.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub id: String,
    /// Sertifikası bu projeyi isteyen eğitim.
    pub path: Option<String>,
    pub title: String,
    pub brief: String,
    pub steps: Vec<String>,
    pub done: Vec<String>,
    /// Görüşmede gösterilecek çıktı.
    pub show: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Role {
    pub path: String,
    /// Mesleğin adı; eğitimin adından farklı olabilir.
    pub title: String,
    pub short: String,
    /// Bu mesleğin yanıtladığı soru.
    pub question: String,
    pub about: String,
    pub owns: Vec<String>,
    pub makes: Vec<String>,
    /// Başkasına bıraktığı işler.
    pub leaves: Vec<String>,
    pub judged: String,
    pub trap: String,
    /// Ortak örnekte ne yaptığı.
    pub scene: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    pub title: String,
    pub work: Vec<Work>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Work {
    pub title: String,
    /// `roles` ile aynı sırada.
    pub parts: Vec<Share>,
    /// Bu işi öğreten modül.
    pub module: String,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Share {
    Leads,
    Shares,
    Knows,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Other {
    pub title: String,
    pub does: String,
}

#[derive(Debug, Serialize)]
pub struct CareerView {
    #[serde(flatten)]
    pub career: &'static Career,
    /// Yapıldı denen projeler.
    pub projects_done: Vec<&'static str>,
    pub certificates: Vec<Certificate>,
}

#[derive(Debug, Serialize)]
pub struct Certificate {
    /// Eğitimin kimliği ya da `all`.
    pub id: String,
    pub needs: Vec<Need>,
    /// Son koşulun tamamlandığı an. Boşsa henüz alınmadı.
    pub earned: Option<i64>,
}

/// Tek koşul. Dört eğitimin sertifikasında koşul, öbür sertifikalardır.
#[derive(Debug, Serialize)]
pub struct Need {
    pub kind: NeedKind,
    /// Modül, sınav, proje ya da eğitim kimliği.
    pub id: String,
    pub done: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NeedKind {
    Module,
    Final,
    Project,
    Certificate,
}

pub fn career() -> Result<&'static Career> {
    static LOADED: OnceLock<Career> = OnceLock::new();
    if let Some(ready) = LOADED.get() {
        return Ok(ready);
    }
    let fresh: Career = serde_json::from_str(CAREER)?;
    fresh
        .validate(&courses::catalog()?.paths)
        .map_err(|reason| Error::InvalidContent { id: "career".into(), reason })?;
    Ok(LOADED.get_or_init(|| fresh))
}

impl Career {
    fn projects(&self) -> impl Iterator<Item = &Project> {
        self.stages.iter().flat_map(|stage| &stage.projects)
    }

    pub fn has_project(&self, id: &str) -> bool {
        self.projects().any(|project| project.id == id)
    }

    fn validate(&self, paths: &[courses::Path]) -> std::result::Result<(), String> {
        let placed: Vec<_> = self.stages.iter().flat_map(|stage| &stage.modules).collect();
        let once: HashSet<_> = placed.iter().copied().collect();
        let all: HashSet<_> = paths.iter().flat_map(|path| &path.modules).collect();
        if once.len() != placed.len() || once != all {
            return Err("her modül tam bir seviyede olmalı".into());
        }
        if !self.roles.iter().map(|role| &role.path).eq(paths.iter().map(|path| &path.id)) {
            return Err("meslekler eğitimlerle aynı sırada olmalı".into());
        }
        let projects: HashSet<_> = self.projects().map(|project| &project.id).collect();
        if projects.len() != self.projects().count() {
            return Err("aynı kimlikte iki proje var".into());
        }
        if let Some(path) = paths.iter().find(|path| {
            self.projects().filter(|project| project.path.as_ref() == Some(&path.id)).count() != 1
        }) {
            return Err(format!("{}: sertifika tam bir proje istemeli", path.id));
        }
        for work in self.phases.iter().flat_map(|phase| &phase.work) {
            if work.parts.len() != self.roles.len() || !work.parts.contains(&Share::Leads) {
                return Err(format!("{}: her işin bir yürüteni olmalı", work.title));
            }
            if !all.contains(&work.module) {
                return Err(format!("{}: {} modülü yok", work.title, work.module));
            }
        }
        Ok(())
    }

    pub fn view(&'static self, paths: &[courses::Path], progress: &Progress) -> CareerView {
        let mut certificates: Vec<_> = paths.iter().map(|path| self.certificate(path, progress)).collect();
        let needs = certificates
            .iter()
            .map(|one| Need { kind: NeedKind::Certificate, id: one.id.clone(), done: one.earned.is_some() })
            .collect();
        let earned = certificates.iter().map(|one| one.earned).collect::<Option<Vec<_>>>();
        certificates.push(Certificate {
            id: ALL.into(),
            needs,
            earned: earned.and_then(|times| times.into_iter().max()),
        });
        CareerView {
            career: self,
            projects_done: self
                .projects()
                .map(|project| project.id.as_str())
                .filter(|id| progress.marks.contains_key(&format!("project:{id}")))
                .collect(),
            certificates,
        }
    }

    fn certificate(&self, path: &courses::Path, progress: &Progress) -> Certificate {
        let modules = path.modules.iter().map(|id| (NeedKind::Module, id.clone(), format!("exam:{id}")));
        let last = [(NeedKind::Final, path.id.clone(), format!("final:{}", path.id))];
        let project = self
            .projects()
            .filter(|project| project.path.as_ref() == Some(&path.id))
            .map(|project| (NeedKind::Project, project.id.clone(), format!("project:{}", project.id)));
        let (needs, times): (Vec<_>, Vec<_>) = modules
            .chain(last)
            .chain(project)
            .map(|(kind, id, mark)| {
                let at = progress.marks.get(&mark).copied();
                (Need { kind, id, done: at.is_some() }, at)
            })
            .unzip();
        let times: Option<Vec<i64>> = times.into_iter().collect();
        Certificate { id: path.id.clone(), needs, earned: times.and_then(|times| times.into_iter().max()) }
    }
}
