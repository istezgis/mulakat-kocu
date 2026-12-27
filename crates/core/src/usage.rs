//! Mentora giden isteklerin sayımı: kaç token gitti, hangi işe?
//!
//! Sayılar Claude Code ve Codex'in kendi yanıtından gelir, tahmin edilmez. Yanıtta sayı yoksa
//! istek "sayılamadı" diye geçer; sıfır yazmak harcanmamış gibi gösterirdi.

use serde::Serialize;

/// Bir isteğin token sayıları. Üçü ayrıktır: önbellekten okunanlar `input`a dahil değildir.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: i64,
    pub cached: i64,
    pub output: i64,
}

/// Mentora gönderilmiş tek bir istek. Yinelenen deneme ayrı istektir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MentorRequest {
    pub at: i64,
    /// "claude" ya da "chatgpt".
    pub provider: String,
    /// Ne için gönderildi: "exercise", "talk" gibi.
    pub work: String,
    /// `None`: program sayı bildirmedi (iptal, zaman aşımı, bağlantı hatası).
    pub tokens: Option<Tokens>,
    pub failed: bool,
}

/// Bir mentorun bir işe harcadıkları.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsageRow {
    pub provider: String,
    pub work: String,
    pub requests: i64,
    pub failed: i64,
    /// Token sayısı bilinmeyen istekler; aşağıdaki toplamlara girmez.
    pub uncounted: i64,
    pub input: i64,
    pub cached: i64,
    pub output: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Usage {
    pub today: Vec<UsageRow>,
    pub week: Vec<UsageRow>,
    pub total: Vec<UsageRow>,
    /// Sayılan ilk istek (Unix saniyesi). Öncesi bilinmez.
    pub since: Option<i64>,
}
