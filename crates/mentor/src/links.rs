//! Mentorun verdiği bağlantıları doğrular.
//!
//! Dil modelleri var olmayan adres uydurabilir. Kullanıcı ölü bağlantı görmesin diye her
//! adres önce buradan geçer; doğrulanamayan gösterilmez.

use std::time::Duration;

use coach_core::model::Video;
use serde::Deserialize;

/// Okunacak en büyük sayfa (bayt). Daha uzunu okunmaz, yalnızca açıldığı bilinir.
const MAX_PAGE: u64 = 4 * 1024 * 1024;

/// Bağlantı denetimi. Testler internete çıkmasın diye arayüz olarak ayrıldı.
pub trait Links {
    fn video(&self, url: &str) -> Option<Video>;
    fn page_exists(&self, url: &str) -> bool;
    /// Sayfanın metni. Açılamıyorsa `None`; açılıyor ama okunamıyorsa boş metin.
    fn page_text(&self, url: &str) -> Option<String>;
}

/// Gerçek denetim: internete sorar.
pub struct Online {
    agent: ureq::Agent,
}

impl Default for Online {
    fn default() -> Self {
        let tls = ureq::tls::TlsConfig::builder()
            // Sertifikaları işletim sisteminin deposuyla denetle; şirket ağlarında da çalışsın.
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .https_only(true)
            .max_redirects(4)
            .timeout_global(Some(Duration::from_secs(12)))
            .build();
        Self { agent: config.into() }
    }
}

#[derive(Deserialize)]
struct OEmbed {
    title: String,
    author_name: String,
}

impl Links for Online {
    /// YouTube'un açık oEmbed servisi video varsa başlığını ve kanalını verir, yoksa hata döner.
    fn video(&self, url: &str) -> Option<Video> {
        let url = format!("https://www.youtube.com/watch?v={}", youtube_id(url)?);
        let info: OEmbed = self
            .agent
            .get("https://www.youtube.com/oembed")
            .query("format", "json")
            .query("url", &url)
            .call()
            .ok()?
            .body_mut()
            .read_json()
            .ok()?;
        Some(Video { url, title: info.title, channel: info.author_name })
    }

    fn page_exists(&self, url: &str) -> bool {
        is_public_https(url) && self.agent.get(url).call().is_ok()
    }

    fn page_text(&self, url: &str) -> Option<String> {
        if !is_public_https(url) {
            return None;
        }
        let mut page = self.agent.get(url).call().ok()?;
        let body = page.body_mut().with_config().limit(MAX_PAGE).lossy_utf8(true).read_to_string();
        Some(body.unwrap_or_default())
    }
}

/// Farklı YouTube adres biçimlerinden 11 karakterlik video kimliğini alır.
pub fn youtube_id(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let rest = rest.strip_prefix("www.").or_else(|| rest.strip_prefix("m.")).unwrap_or(rest);
    let tail = if let Some(tail) = rest.strip_prefix("youtu.be/") {
        tail
    } else {
        let (_, query) = rest.strip_prefix("youtube.com/watch")?.split_once('?')?;
        query.split('&').find_map(|part| part.strip_prefix("v="))?
    };
    let id = tail.split(['?', '&', '#', '/']).next()?;
    let valid = id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    valid.then_some(id)
}

/// Adres herkese açık bir siteye mi ait? Model yanlışlıkla yerel ağdaki bir cihazı
/// gösterirse oraya istek atmayız.
fn is_public_https(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let last = host.rsplit('.').next().unwrap_or_default();
    host.contains('.')
        && !host.contains(['@', ':'])
        && last.len() >= 2
        && last.bytes().all(|b| b.is_ascii_alphabetic())
        && !["local", "localhost", "internal", "lan", "home"].contains(&last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_id_is_read_from_every_common_address() {
        for url in [
            "https://www.youtube.com/watch?v=zduSFxRajkE",
            "https://youtube.com/watch?list=x&v=zduSFxRajkE&t=10s",
            "https://youtu.be/zduSFxRajkE?si=abc",
        ] {
            assert_eq!(youtube_id(url), Some("zduSFxRajkE"), "{url}");
        }
        for url in
            ["https://evil.com/watch?v=zduSFxRajkE", "https://youtu.be/kisa", "http://youtu.be/zduSFxRajkE"]
        {
            assert_eq!(youtube_id(url), None, "{url}");
        }
    }

    #[test]
    fn only_public_https_pages_are_opened() {
        assert!(is_public_https("https://learn.microsoft.com/dotnet/"));
        for url in [
            "http://a.com",
            "https://localhost/x",
            "https://192.168.1.1/",
            "https://nas.local",
            "https://a.com:8443",
        ] {
            assert!(!is_public_https(url), "{url}");
        }
    }

    /// İnternet ister; elle çalıştırılır: `cargo test -p coach-mentor -- --ignored`
    #[test]
    #[ignore = "internet ister"]
    fn real_video_is_confirmed_and_fake_one_is_not() {
        let links = Online::default();
        assert!(links.video("https://youtu.be/zduSFxRajkE").unwrap().title.contains("GPT Tokenizer"));
        assert!(links.video("https://youtu.be/AAAAAAAAAAA").is_none());
    }
}
