//! Soru bankası: uygulamaya gömülü JSON dosyalarını okur ve denetler.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::level;
use crate::model::{Body, Lang, Question, Topic, Video};

/// Bir konunun iki dildeki dosyasını programın içine gömer.
///
/// `macro_rules!` derleme anında kod üretir: aşağıdaki her satır, iki `include_str!` çağrısına açılır.
/// `include_str!` ise dosyanın metnini derleme anında okur (.NET'teki Embedded Resource).
macro_rules! topic_files {
    ($($name:literal),* $(,)?) => {
        &[$((
            include_str!(concat!("../content/tr/", $name, ".json")),
            include_str!(concat!("../content/en/", $name, ".json")),
        )),*]
    };
}

/// Yeni konu eklemek için iki dilde dosya koyup buraya adını yazmak yeterli.
const FILES: &[(&str, &str)] = topic_files![
    "csharp",
    "aspnet",
    "efcore",
    "sql",
    "architecture",
    "microservices",
    "kubernetes",
    "nosql",
    "payments",
    "finance",
    "security",
    "llm",
    "agents",
    "python",
    "frontend",
    "system-design",
    "leadership",
    "rust",
];

/// Kavram → onu ölçen hazır sorular. İki dil aynı dosyayı kullanır.
const CONCEPTS: &str = include_str!("../content/concepts.json");

/// Emekliye ayrılan soru → yerine geçen soru. İkisi aynı kavramı ölçer.
const RETIRED: &str = include_str!("../content/retired.json");

/// Konu başına elle seçilmiş ve YouTube'dan doğrulanmış videolar.
const VIDEOS: &str = include_str!("../content/videos.json");

#[derive(Deserialize)]
struct TopicFile {
    topic: Topic,
    questions: Vec<Question>,
}

#[derive(Debug, Clone, Default)]
pub struct Bank {
    pub topics: Vec<Topic>,
    pub questions: Vec<Question>,
    videos: HashMap<String, Vec<Video>>,
}

impl Bank {
    /// Gömülü içeriği seçilen dilde yükler. Tek bir hatalı soru bile varsa hata döner.
    pub fn embedded(lang: Lang) -> Result<Self> {
        let mut bank = Bank { videos: serde_json::from_str(VIDEOS)?, ..Bank::default() };
        let levels = level::built_in()?;
        let concepts = concepts()?;
        let mut retired: HashMap<String, String> = serde_json::from_str(RETIRED)?;
        for (tr, en) in FILES {
            let text = match lang {
                Lang::Tr => tr,
                Lang::En => en,
            };
            let file: TopicFile = serde_json::from_str(text)?;
            bank.topics.push(file.topic);
            for mut question in file.questions {
                question.level = levels.get(&question.id).copied();
                question.concept = concepts.get(&question.id).cloned();
                question.successor = retired.remove(&question.id);
                bank.add(question)?;
            }
        }
        Ok(bank)
    }

    /// Bir soruyu denetleyip bankaya ekler.
    pub fn add(&mut self, question: Question) -> Result<()> {
        self.validate(&question)?;
        self.questions.push(question);
        Ok(())
    }

    /// Konuyu ve sorularını bankadan çıkarır.
    pub fn remove_topic(&mut self, id: &str) {
        self.topics.retain(|topic| topic.id != id);
        self.questions.retain(|question| question.topic != id);
    }

    /// `&str` ödünç alınmış metindir (kopya yok), `Option<&Question>` ise "belki bulunur" demektir.
    pub fn question(&self, id: &str) -> Option<&Question> {
        self.questions.iter().find(|question| question.id == id)
    }

    /// Yeni turlarda sorulabilecekler: emekliye ayrılanlar dışındaki bütün sorular.
    pub fn askable(&self) -> impl Iterator<Item = &Question> {
        self.questions.iter().filter(|question| question.successor.is_none())
    }

    /// Kimliğin bugünkü sorusu: emekliye ayrıldıysa yerine geçen, değilse kendisi.
    pub fn current(&self, id: &str) -> Option<&Question> {
        let question = self.question(id)?;
        question.successor.as_deref().map_or(Some(question), |next| self.question(next))
    }

    pub fn topic_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.topics.iter().find(|topic| topic.id == id).map_or(id, |topic| &topic.name)
    }

    pub fn videos(&self, topic: &str) -> &[Video] {
        self.videos.get(topic).map_or(&[], Vec::as_slice)
    }

    pub fn has_topic(&self, id: &str) -> bool {
        self.topics.iter().any(|topic| topic.id == id)
    }

    fn validate(&self, question: &Question) -> Result<()> {
        // Closure (C#'taki lambda): aynı hata kalıbını tekrar tekrar yazmamak için.
        let fail =
            |reason: &str| Err(Error::InvalidContent { id: question.id.clone(), reason: reason.to_string() });

        if question.id.trim().is_empty() {
            return fail("kimlik boş");
        }
        if self.question(&question.id).is_some() {
            return fail("aynı kimlikte başka soru var");
        }
        if !self.has_topic(&question.topic) {
            return fail("bilinmeyen konu");
        }
        if [&question.q, &question.explain, &question.mentor].iter().any(|text| text.trim().is_empty()) {
            return fail("soru, açıklama ve mentor notu dolu olmalı");
        }

        match &question.body {
            Body::Choice { answer, wrong } => {
                if !(1..=4).contains(&wrong.len()) {
                    return fail("1 ile 4 arasında yanlış şık olmalı");
                }
                if wrong.iter().any(|option| option.why.trim().is_empty()) {
                    return fail("her yanlış şıkkın gerekçesi olmalı");
                }
                let mut seen = HashSet::from([answer.as_str()]);
                // `insert` öğe zaten varsa `false` döner; böylece tekrar eden şık yakalanır.
                if !wrong.iter().all(|option| seen.insert(&option.t)) {
                    return fail("aynı şık iki kez yazılmış");
                }
            }
            Body::Order { steps } => {
                let unique: HashSet<_> = steps.iter().collect();
                if steps.len() < 3 || unique.len() != steps.len() {
                    return fail("sıralama için en az 3 farklı adım gerekir");
                }
            }
            Body::Recall { points } => {
                if points.len() < 2 {
                    return fail("açık uçlu soru en az 2 beklenen nokta ister");
                }
            }
        }
        Ok(())
    }
}

/// Hazır sorunun kimliği → kavramı.
fn concepts() -> Result<HashMap<String, String>> {
    let groups: HashMap<String, Vec<String>> = serde_json::from_str(CONCEPTS)?;
    Ok(groups
        .into_iter()
        .flat_map(|(concept, ids)| ids.into_iter().map(move |id| (id, concept.clone())))
        .collect())
}
