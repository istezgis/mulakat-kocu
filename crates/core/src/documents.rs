//! Belgeden düz metin çıkarır: PDF, DOCX, TXT ve MD.
//!
//! Her şey bu bilgisayarda olur; dosya hiçbir yere gönderilmez ve özgün dosyaya dokunulmaz.
//! Belge dışarıdan gelir, bozuk ya da kötü niyetli olabilir. Bu yüzden boyut sınırlıdır ve
//! PDF kütüphanesi çökerse uygulama değil yalnızca bu okuma başarısız olur.

use std::io::{Cursor, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};

use pdf_extract::content::Content;
use pdf_extract::{Dictionary, Document, Object, PlainTextOutput};
use quick_xml::Reader;
use quick_xml::events::Event;

/// Bir belgenin en büyük boyutu.
pub const MAX_BYTES: usize = 20 * 1024 * 1024;
/// DOCX aslında zip'tir. Küçük bir zip açılınca gigabaytlara çıkabilir ("zip bombası").
const MAX_XML: u64 = 50 * 1024 * 1024;
/// Bundan az harf çıkan belge taranmış resimdir ya da boştur.
const MIN_LETTERS: usize = 20;
/// Eski Word dosyalarının ve parolalı DOCX'in ilk baytları.
const OLE: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0];
/// PDF'te iç içe çizim ("form") derinliği ve toplam form sayısı için üst sınır.
const MAX_DEPTH: usize = 20;
const MAX_FORMS: usize = 5_000;

/// Belgenin neden okunamadığı. Her birinin ekranda ayrı açıklaması ve çözümü vardır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("belge 20 MB'tan büyük")]
    TooBig,
    #[error("bu dosya türü desteklenmiyor")]
    Unsupported,
    #[error("belge parolalı")]
    Locked,
    #[error("belge bozuk")]
    Broken,
    #[error("belgede seçilebilir metin yok")]
    NoText,
}

impl Problem {
    /// Arayüzün çevirisini seçtiği kısa kod.
    pub fn code(self) -> &'static str {
        match self {
            Problem::TooBig => "doc_too_big",
            Problem::Unsupported => "doc_unsupported",
            Problem::Locked => "doc_locked",
            Problem::Broken => "doc_broken",
            Problem::NoText => "doc_no_text",
        }
    }
}

/// Dosya adının uzantısına göre metni çıkarır.
pub fn text_of(name: &str, bytes: &[u8]) -> Result<String, Problem> {
    if bytes.len() > MAX_BYTES {
        return Err(Problem::TooBig);
    }
    let text = match extension(name).as_str() {
        "pdf" => pdf(bytes)?,
        "docx" => docx(bytes)?,
        "txt" | "md" => plain(bytes)?,
        _ => return Err(Problem::Unsupported),
    };
    let text = tidy(&text);
    if text.chars().filter(|letter| letter.is_alphabetic()).take(MIN_LETTERS).count() < MIN_LETTERS {
        return Err(Problem::NoText);
    }
    Ok(text)
}

pub fn extension(name: &str) -> String {
    name.rsplit_once('.').map(|(_, end)| end.to_lowercase()).unwrap_or_default()
}

fn pdf(bytes: &[u8]) -> Result<String, Problem> {
    // PDF biçimi çok gevşektir; kütüphane beklemediği bir dosyada `panic!` edebilir.
    // `catch_unwind` bunu yakalar: C#'ta dış kütüphaneyi try/catch ile sarmak gibi.
    catch_unwind(AssertUnwindSafe(|| {
        let mut document = Document::load_mem(bytes).map_err(|_| Problem::Broken)?;
        // Yalnızca düzenlemesi kısıtlanan PDF'ler boş parolayla açılır; gerçekten parolalı olan açılmaz.
        if document.is_encrypted() {
            document.decrypt("").map_err(|_| Problem::Locked)?;
        }
        drop_images(&mut document);
        if endless(&document) {
            return Err(Problem::Broken);
        }
        let mut text = String::new();
        pdf_extract::output_doc(&document, &mut PlainTextOutput::new(&mut text))
            .map_err(|_| Problem::Broken)?;
        Ok(text)
    }))
    .unwrap_or(Err(Problem::Broken))
}

/// Resimlerin içini boşaltır. Kütüphane resmi de çizim komutu sanıp okumaya çalışıyor; bu hem
/// yavaş hem de logolu bir ilanı "bozuk" gösterebilir. Bellekteki kopya değişir, dosya değil.
fn drop_images(document: &mut Document) {
    for object in document.objects.values_mut() {
        if let Object::Stream(stream) = object
            && is_kind(&stream.dict, b"Image")
        {
            stream.dict.remove(b"Filter");
            stream.content.clear();
        }
    }
}

fn is_kind(dict: &Dictionary, kind: &[u8]) -> bool {
    dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|name| name == kind)
}

/// PDF kendini çağıran bir yapı içeriyor mu? Kütüphane böyle bir dosyada sonsuza kadar iç içe
/// girer ve yığın taşar. Yığın taşması `panic!` değildir, `catch_unwind` yakalayamaz ve uygulama
/// kapanır (.NET'teki StackOverflowException gibi). Bu yüzden okumadan önce bakılır.
fn endless(document: &Document) -> bool {
    let mut left = MAX_FORMS;
    document.get_pages().into_values().any(|page| {
        // Sayfa, eksik bilgisini üst düğümlerden alır; üst düğüm kendisine dönüyor olabilir.
        let mut resources = None;
        let mut node = document.get_dictionary(page).ok();
        for _ in 0..=MAX_DEPTH {
            let Some(dict) = node else { break };
            resources = resources.or_else(|| child(document, dict, b"Resources"));
            node = child(document, dict, b"Parent");
        }
        if node.is_some() {
            return true;
        }
        // Çizim nesnesi olmayan sayfada içerik boşuna iki kez çözülmesin.
        resources.is_some_and(|dict| dict.has(b"XObject")) && {
            let content = document.get_page_content(page).unwrap_or_default();
            too_deep(document, &content, resources, 0, &mut left)
        }
    })
}

/// Çizim komutlarındaki `Do` çağrılarını, kütüphanenin yaptığı gibi ama sınırlı derinlikte izler.
fn too_deep(
    document: &Document,
    content: &[u8],
    resources: Option<&Dictionary>,
    depth: usize,
    left: &mut usize,
) -> bool {
    let Ok(content) = Content::decode(content) else { return false };
    let forms = resources.and_then(|dict| child(document, dict, b"XObject"));
    content.operations.iter().filter(|operation| operation.operator == "Do").any(|operation| {
        let form = operation
            .operands
            .first()
            .and_then(|name| forms?.get(name.as_name().ok()?).ok())
            .and_then(|object| document.dereference(object).ok()?.1.as_stream().ok());
        // Kütüphane türe bakmaz; bu yüzden yalnızca içini boşalttığımız resimler atlanır.
        let Some(form) = form.filter(|form| !is_kind(&form.dict, b"Image")) else { return false };
        if depth == MAX_DEPTH || *left == 0 {
            return true;
        }
        *left -= 1;
        let inner = form.decompressed_content().unwrap_or_else(|_| form.content.clone());
        // Kendi kaynak listesi olmayan form, çağıranınkini kullanır.
        too_deep(document, &inner, child(document, &form.dict, b"Resources").or(resources), depth + 1, left)
    })
}

fn child<'a>(document: &'a Document, dict: &'a Dictionary, key: &[u8]) -> Option<&'a Dictionary> {
    document.dereference(dict.get(key).ok()?).ok()?.1.as_dict().ok()
}

fn docx(bytes: &[u8]) -> Result<String, Problem> {
    if bytes.starts_with(OLE) {
        // Parolalı DOCX, içinde bu adla UTF-16 bir kayıt taşır. Yoksa adı değiştirilmiş eski bir .doc'tur.
        let mark: Vec<u8> = "EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let locked = bytes.windows(mark.len()).any(|part| part == mark);
        return Err(if locked { Problem::Locked } else { Problem::Unsupported });
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| Problem::Broken)?;
    let file = archive.by_name("word/document.xml").map_err(|_| Problem::Broken)?;
    let mut xml = String::new();
    // Bir bayt fazlası istenir: sınıra dayanan belge yarım okunup tam sanılmasın.
    file.take(MAX_XML + 1).read_to_string(&mut xml).map_err(|_| Problem::Broken)?;
    if xml.len() as u64 > MAX_XML {
        return Err(Problem::Broken);
    }

    // Word metni <w:t> içinde, paragrafları <w:p> içinde tutar. Gerisi biçimdir, atlanır.
    let mut reader = Reader::from_str(&xml);
    let mut text = String::new();
    let mut inside_text = false;
    loop {
        match reader.read_event().map_err(|_| Problem::Broken)? {
            // Metin kutuları iki kez yazılır: yenisi ve eski Word için yedeği. Yedek atlanır.
            Event::Start(tag) if tag.name().as_ref() == "mc:Fallback" => {
                reader.read_to_end(tag.name()).map_err(|_| Problem::Broken)?;
            }
            Event::Start(tag) if tag.name().as_ref() == "w:t" => inside_text = true,
            Event::End(tag) if tag.name().as_ref() == "w:t" => inside_text = false,
            Event::End(tag) if tag.name().as_ref() == "w:p" => text.push('\n'),
            Event::Empty(tag) if matches!(tag.name().as_ref(), "w:br" | "w:cr" | "w:tab") => text.push(' '),
            Event::Empty(tag) if tag.name().as_ref() == "w:noBreakHyphen" => text.push('-'),
            Event::Text(part) if inside_text => text.push_str(&part),
            // "&amp;" gibi kaçışlar metinden ayrı bir olay olarak gelir.
            Event::GeneralRef(part) if inside_text => {
                let escaped = format!("&{};", &*part);
                text.push_str(&quick_xml::escape::unescape(&escaped).map_err(|_| Problem::Broken)?);
            }
            Event::Eof => return Ok(text),
            _ => {}
        }
    }
}

/// UTF-8, UTF-16 ya da eski Türkçe Windows (1254) metni.
fn plain(bytes: &[u8]) -> Result<String, Problem> {
    let wide = |rest: &[u8], join: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.chunks_exact(2).map(|pair| join([pair[0], pair[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    Ok(match bytes {
        [0xFF, 0xFE, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => wide(rest, u16::from_be_bytes),
        // Düz metinde sıfır baytı olmaz; bu, adı .txt yapılmış başka bir dosyadır.
        _ if bytes.contains(&0) => return Err(Problem::Broken),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => text.trim_start_matches('\u{feff}').to_string(),
            Err(_) => bytes.iter().map(|byte| turkish_windows(*byte)).collect(),
        },
    })
}

/// 1254 kod sayfası, altı Türkçe harf ve 0x80-0x9F arası dışında Latin-1 ile aynıdır.
/// O aralıkta Word'den kopyalanan tırnak, tire ve madde işaretleri bulunur.
fn turkish_windows(byte: u8) -> char {
    match byte {
        0xD0 => 'Ğ',
        0xDD => 'İ',
        0xDE => 'Ş',
        0xF0 => 'ğ',
        0xFD => 'ı',
        0xFE => 'ş',
        0x80 => '€',
        0x85 => '…',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x99 => '™',
        0x81..=0x9F => ' ',
        other => char::from(other),
    }
}

/// Satır içi boşlukları teke indirir, boş satırları ve görünmeyen karakterleri atar.
fn tidy(text: &str) -> String {
    // Gizli tire ve sıfır genişlikli boşluk kelimeyi ortadan böler, eşleşmeyi bozar.
    text.replace(['\u{ad}', '\u{200b}', '\u{feff}'], "")
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
