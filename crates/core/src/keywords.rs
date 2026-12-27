//! Metinden konu bulma: yapay zekâ olmadan, yalnızca kelime eşleştirerek.
//!
//! Mentor bağlı değilken de iş eklenebilsin ve egzersiz kurulabilsin diye var. Bağlamı anlamaz;
//! bu yüzden sonucu ekranda "kelime eşleşmesiyle bulundu" diye gösteririz ve kullanıcı düzeltebilir.

/// Konu kimliği ve onu ele veren kelimeler. Sonu `*` olan kelime ek alabilir ("mikroservis*",
/// "mikroservislerin" ile de eşleşir). Tamamı büyük yazılan kelime yalnızca büyük harfle aranır:
/// SOLID bir ilkedir ama "solid experience" değildir. Listenin sırası önemsizdir.
const WORDS: &[(&str, &[&str])] = &[
    ("csharp", &["c#", ".net", "dotnet", "csharp", "clr"]),
    ("aspnet", &["asp.net", "aspnet", "web api", "rest api", "restful", "minimal api", "signalr", "blazor"]),
    ("efcore", &["ef core", "entity framework", "efcore", "linq", "orm", "dapper"]),
    (
        "sql",
        &[
            "sql",
            "t-sql",
            "mssql",
            "postgresql",
            "postgres",
            "mysql",
            "oracle",
            "pl/sql",
            "ilişkisel veritaban*",
        ],
    ),
    (
        "architecture",
        &[
            "SOLID",
            "clean architecture",
            "design pattern*",
            "tasarım kalıp*",
            "tasarım desen*",
            "ddd",
            "domain driven",
            "domain-driven",
            "unit test*",
            "birim test*",
            "tdd",
            "xunit",
            "refactoring",
        ],
    ),
    (
        "microservices",
        &[
            "microservice*",
            "mikroservis*",
            "mikro servis*",
            "rabbitmq",
            "kafka",
            "message queue*",
            "event driven",
            "event-driven",
            "olay güdümlü",
            "masstransit",
            "service bus",
            "grpc",
            "saga",
            "cqrs",
            "mesajlaşma",
        ],
    ),
    (
        "kubernetes",
        &[
            "kubernetes",
            "k8s",
            "docker",
            "container*",
            "konteyner*",
            "ci/cd",
            "devops",
            "jenkins",
            "helm",
            "terraform",
            "github actions",
            "azure devops",
            "gitlab",
        ],
    ),
    ("nosql", &["nosql", "redis", "mongodb", "mongo", "elasticsearch", "elastic", "cassandra", "couchbase"]),
    (
        "payments",
        &[
            "payment*",
            "ödeme*",
            "pci",
            "pci-dss",
            "iyzico",
            "stripe",
            "sanal pos",
            "3d secure",
            "e-ticaret*",
            "e-commerce",
            "ecommerce",
        ],
    ),
    (
        "finance",
        &[
            "fintech",
            "fintek",
            "finans*",
            "finance",
            "financial",
            "banking",
            "bank",
            "banka*",
            "bankacılık*",
            "treasury",
            "hazine*",
            "blockchain",
            "blokzincir*",
            "crypto*",
            "kripto*",
            "SWIFT",
            "ledger",
        ],
    ),
    (
        "security",
        &[
            "security",
            "güvenlik",
            "güvenliği",
            "owasp",
            "oauth",
            "oauth2",
            "openid",
            "jwt",
            "identityserver",
            "penetration",
            "kvkk",
            "gdpr",
        ],
    ),
    (
        "llm",
        &[
            "llm",
            "llms",
            "rag",
            "prompt*",
            "openai",
            "gpt",
            "claude",
            "embedding*",
            "vector database*",
            "generative ai",
            "genai",
            "üretken yapay zek*",
            "machine learning",
            "makine öğrenmesi",
            "langchain",
        ],
    ),
    (
        "agents",
        &[
            "ai agent*",
            "agentic",
            "mcp",
            "model context protocol",
            "yapay zekâ ajan*",
            "yapay zeka ajan*",
            "langgraph",
            "tool calling",
        ],
    ),
    ("python", &["python", "django", "fastapi", "flask", "pandas"]),
    (
        "frontend",
        &[
            "react",
            "react.js",
            "reactjs",
            "typescript",
            "javascript",
            "angular",
            "vue",
            "vue.js",
            "frontend",
            "front-end",
            "next.js",
            "html",
            "css",
            "ön yüz",
            "önyüz",
        ],
    ),
    (
        "system-design",
        &[
            "system design",
            "sistem tasarım*",
            "distributed system*",
            "dağıtık sistem*",
            "scalab*",
            "ölçeklen*",
            "high availability",
            "yüksek erişilebilirlik",
            "observability",
            "monitoring",
            "opentelemetry",
            "grafana",
            "prometheus",
            "load balanc*",
        ],
    ),
    (
        "leadership",
        &[
            "team lead*",
            "tech lead*",
            "technical lead*",
            "leadership",
            "liderlik",
            "takım lider*",
            "ekip lider*",
            "mentoring",
            "mentorluk",
            "engineering manager",
            "yönetici*",
            "davranış soru*",
            "behavioral",
            "scrum",
        ],
    ),
    ("rust", &["rust", "tauri", "tokio"]),
];

/// Metinde geçen konular, en çok geçen önce.
pub fn topics_in(text: &str) -> Vec<&'static str> {
    let folded = fold(text);
    let times = |word: &str| {
        let shouted = word.chars().all(|letter| letter.is_ascii_uppercase());
        if shouted { count(text, word) } else { count(&folded, &fold(word)) }
    };
    let mut found: Vec<(usize, &str)> = WORDS
        .iter()
        .map(|(topic, words)| (words.iter().map(|word| times(word)).sum(), *topic))
        .filter(|(times, _)| *times > 0)
        .collect();
    // Kararlı sıralama: eşit sayıda geçenler listedeki sırayı korur.
    found.sort_by_key(|(times, _)| std::cmp::Reverse(*times));
    found.into_iter().map(|(_, topic)| topic).collect()
}

/// Türkçe büyük İ, `to_lowercase` ile iki karaktere ("i" ve üstünde nokta) dönüşür; tek harfe indiririz.
pub fn lower(text: &str) -> String {
    text.replace('İ', "i").to_lowercase()
}

/// Karşılaştırma için: küçük harf, üstelik ı ile i aynı sayılır. Büyük harfli "DAĞITIK" küçülünce
/// "dağitik" olur; hangi I'nın ı olduğunu dili bilmeden ayıramayız (C#'ta kültür vermeden `ToLower`).
/// Ayrı karakter olarak yazılmış i noktası da atılır.
pub(crate) fn fold(text: &str) -> String {
    lower(text).replace('ı', "i").replace('\u{307}', "")
}

/// Kelimenin tam olarak kaç kez geçtiği. "trust" içindeki "rust" sayılmaz.
pub(crate) fn count(text: &str, word: &str) -> usize {
    let (stem, open_ended) = match word.strip_suffix('*') {
        Some(stem) => (stem, true),
        None => (word, false),
    };
    text.match_indices(stem)
        .filter(|(start, _)| {
            let before = text[..*start].chars().next_back();
            let after = text[start + stem.len()..].chars().next();
            // ".net" kelimesi "asp.net" içinde de sayılmasın diye önündeki harfe bakılır.
            let starts = before.is_none_or(|letter| !letter.is_alphanumeric());
            let ends = open_ended || after.is_none_or(|letter| !letter.is_alphanumeric());
            starts && ends
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Bank;
    use crate::model::Lang;

    #[test]
    fn words_are_matched_whole_and_turkish_endings_are_allowed() {
        assert_eq!(topics_in("Trust us, we are oracles"), Vec::<&str>::new());
        assert_eq!(topics_in("MİKROSERVİSLERİN yönetimi"), ["microservices"]);
        assert_eq!(topics_in("ASP.NET bilen"), ["aspnet"]);
        assert_eq!(topics_in("DAĞITIK SİSTEMLER ve TASARIM KALIPLARI"), ["architecture", "system-design"]);
        assert_eq!(topics_in("Kubernetes'te çalışan C# servisleri, C# ile"), ["csharp", "kubernetes"]);
    }

    #[test]
    fn everyday_words_are_not_mistaken_for_technologies() {
        assert_eq!(topics_in("Solid experience, swift delivery, cargo tracking"), Vec::<&str>::new());
        assert_eq!(topics_in("SOLID prensipleri"), ["architecture"]);
    }

    #[test]
    fn every_built_in_topic_has_words() {
        let bank = Bank::embedded(Lang::Tr).unwrap();
        for topic in &bank.topics {
            assert!(WORDS.iter().any(|(id, _)| *id == topic.id), "{} için kelime yok", topic.id);
        }
        assert_eq!(WORDS.len(), bank.topics.len());
    }
}
