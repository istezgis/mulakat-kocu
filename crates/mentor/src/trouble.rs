//! Mentor programlarının hata metnini anlamlandırır.
//!
//! Claude Code ve Codex hata kodu vermez, İngilizce bir satır yazar. Kullanıcıya ne yapacağını
//! söyleyebilmek için o satır burada bir türe ayrılır. Tanınmayan metin zorla bir türe sokulmaz.

use serde_json::Value;

use crate::Error;

/// Bundan uzun "kelimeler" gösterilmez; kod, anahtar ya da adres olabilir.
const LONGEST_WORD: usize = 40;
const LONGEST_DETAIL: usize = 200;

/// Sıra önemlidir: "429" hem sunucu hatası hem kullanım sınırıdır, sınır önce denenir ki
/// yeniden deneyip hakkı boşa harcamayalım.
const SIGNS: [(Kind, &[&str]); 4] = [
    (
        Error::Limit,
        &[
            "usage limit",
            "hit your limit",
            "limit reached",
            "rate limit",
            "rate_limit",
            "quota",
            "credit balance",
            "too many requests",
            "status: 429",
            "status 429",
        ],
    ),
    (
        Error::SignedOut,
        &[
            "401 unauthorized",
            "status: 401",
            "not logged in",
            "please run /login",
            "log in again",
            "sign in again",
            "invalid api key",
            "token has expired",
            "token expired",
            "refresh token",
            "authentication_error",
            "invalid authentication",
        ],
    ),
    (
        Error::Model,
        &[
            "model is not supported",
            "model is not available",
            "newer version of codex",
            "model_not_found",
            "issue with the selected model",
        ],
    ),
    (
        Error::Offline,
        &[
            "stream disconnected",
            "error sending request",
            "connection error",
            "connection refused",
            "connection reset",
            "connection closed",
            "unable to connect",
            "econnrefused",
            "econnreset",
            "enotfound",
            "etimedout",
            "dns error",
            "could not resolve",
            "network is unreachable",
            "overloaded",
            "at capacity",
            "internal server error",
            "bad gateway",
            "service unavailable",
            "gateway timeout",
        ],
    ),
];

/// Metni taşıyan hata türünü kuran fonksiyon. C#'taki `Func<string, Error>`.
type Kind = fn(String) -> Error;

/// Programın yazdığı hata metninden hata türünü seçer.
pub(crate) fn classify(text: &str) -> Error {
    let message = message_in(text);
    let small = message.to_lowercase();
    // Codex: "The 'x' model is not supported…". Tırnak içindeki ad değişse de kalıp tutar.
    let kind = SIGNS
        .iter()
        .find(|(_, signs)| signs.iter().any(|sign| small.contains(sign)))
        .map_or(Error::Failed as Kind, |(kind, _)| *kind);
    kind(tidy(&message))
}

/// Codex bazen sunucunun JSON yanıtını olduğu gibi yazar; içinden yalnızca açıklama alınır.
fn message_in(text: &str) -> String {
    let text = text.trim().trim_start_matches("ERROR:").trim();
    let json = text.find('{').and_then(|start| serde_json::from_str::<Value>(&text[start..]).ok());
    let found = json.as_ref().and_then(|json| {
        [&json["error"]["message"], &json["message"], &json["detail"]].into_iter().find_map(Value::as_str)
    });
    found.unwrap_or(text).to_string()
}

/// Ekranda "Teknik ayrıntı" olarak gösterilebilecek hâl: tek satır, kısa; adres, e-posta ve
/// anahtar olabilecek uzun kelimeler çıkarılmış.
pub(crate) fn tidy(text: &str) -> String {
    let words: Vec<_> = text
        .split_whitespace()
        .filter(|word| !word.contains("://") && !word.contains('@') && !word.starts_with("sk-"))
        .filter(|word| word.chars().count() <= LONGEST_WORD)
        .collect();
    words.join(" ").chars().take(LONGEST_DETAIL).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_messages_find_their_kind_and_others_stay_unknown() {
        for (text, code) in [
            ("ERROR: The 'gpt-5.4' model is not supported when using Codex with a ChatGPT account.", "model"),
            (
                r#"ERROR: {"type":"error","status":400,"error":{"message":"The 'x' model is not supported when using Codex"}}"#,
                "model",
            ),
            ("ERROR: You've hit your usage limit. Try again at 6:12 PM.", "limit"),
            ("You've hit your limit · resets 3pm", "limit"),
            ("Credit balance is too low", "limit"),
            ("exceeded retry limit, last status: 429 Too Many Requests", "limit"),
            ("unexpected status 401 Unauthorized: Missing bearer", "signed_out"),
            ("Your access token could not be refreshed. Please log out and sign in again.", "signed_out"),
            ("Invalid API key · Please run /login", "signed_out"),
            ("stream disconnected before completion: error sending request", "offline"),
            ("API Error: Unable to connect to API (ENOTFOUND)", "offline"),
            (
                r#"API Error: 529 {"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
                "offline",
            ),
            ("something entirely new", "failed"),
            ("", "failed"),
        ] {
            assert_eq!(classify(text).code(), code, "{text}");
        }
    }

    #[test]
    fn details_carry_no_address_mail_or_key() {
        let text = format!("Failed for ali@example.com at https://x.test/?t=1 sk-abc {} now", "k".repeat(60));
        assert_eq!(classify(&text).detail(), "Failed for at now");
        assert_eq!(classify(r#"{"detail":"Bad thing"}"#).detail(), "Bad thing");
    }
}
