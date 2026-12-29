//! Belge okuma: gerçek PDF ve DOCX dosyalarıyla.
//!
//! `fixtures/` içindeki PDF'leri macOS'in kendi PDF motoru (Quartz) üretti; ilan metni kurgudur.
//! Elle kurulan PDF'ler, normal bir programın üretmeyeceği bozuk yapıları sınamak içindir.

use std::io::{Cursor, Write};

use coach_core::Coach;
use coach_core::documents::{MAX_BYTES, Problem, text_of};
use coach_core::error::Error;
use coach_core::level::LevelChoice;
use coach_core::model::{Job, Need, Requirement};
use coach_core::schedule::DAY;
use coach_core::store::Store;
use zip::write::{SimpleFileOptions, ZipWriter};

/// Türkçe metin, üstünde bir logo.
const POSTING: &[u8] = include_bytes!("fixtures/posting.pdf");
/// Yalnızca resim.
const SCANNED: &[u8] = include_bytes!("fixtures/scanned.pdf");
/// Açmak için parola ister.
const LOCKED: &[u8] = include_bytes!("fixtures/locked.pdf");
/// Herkes açabilir, yalnızca düzenlemesi ve kopyalaması kısıtlı.
const NO_EDIT: &[u8] = include_bytes!("fixtures/no-edit.pdf");

const TEXT: &str = "İleri düzey C# bilen, güçlü iletişimi olan ĞÜŞÖÇ ğüşıöç yazılımcı";

fn zipped(name: &str, content: &[u8]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(name, SimpleFileOptions::default()).unwrap();
    zip.write_all(content).unwrap();
    zip.finish().unwrap().into_inner()
}

fn docx(body: &str) -> Vec<u8> {
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><w:body>{body}</w:body></w:document>"#
    );
    zipped("word/document.xml", xml.as_bytes())
}

/// Verilen nesnelerden, adres tablosu doğru bir PDF kurar. İlk nesne kök (Catalog) olmalıdır.
fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut file = String::from("%PDF-1.4\n");
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for (index, object) in objects.iter().enumerate() {
        table.push_str(&format!("{:010} 00000 n \n", file.len()));
        file.push_str(&format!("{} 0 obj\n{object}\nendobj\n", index + 1));
    }
    let start = file.len();
    file.push_str(&format!(
        "{table}trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF",
        objects.len() + 1
    ));
    file.into_bytes()
}

fn stream(dict: &str, content: &str) -> String {
    format!("<< {dict} /Length {} >>\nstream\n{content}\nendstream", content.len())
}

const CATALOG: &str = "<< /Type /Catalog /Pages 2 0 R >>";
const FONT: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";
const WORDS: &str = "BT /F1 12 Tf 20 100 Td (Senior developer with PostgreSQL knowledge) Tj ET";

#[test]
fn pdf_text_keeps_turkish_letters_and_ignores_the_logo() {
    let text = text_of("İlan.PDF", POSTING).unwrap();
    for part in
        ["Örnek Yazılım A.Ş.", "Kıdemli .NET Geliştirici", "5 yıl C# deneyimi", "İleri düzey PostgreSQL"]
    {
        assert!(text.contains(part), "{part:?} yok:\n{text}");
    }
    assert!(text.contains("mikroservislerin yönetimi, güçlü iletişim."), "{text}");
}

#[test]
fn only_a_pdf_that_needs_a_password_is_locked() {
    assert_eq!(text_of("a.pdf", LOCKED), Err(Problem::Locked));
    assert!(text_of("a.pdf", NO_EDIT).unwrap().contains("Kıdemli .NET Geliştirici"));
}

#[test]
fn pdf_without_selectable_text_says_so() {
    assert_eq!(text_of("a.pdf", SCANNED), Err(Problem::NoText));
}

#[test]
fn damaged_pdf_is_reported() {
    for bytes in [&b""[..], b"%PDF-1.7", b"not a pdf at all", &POSTING[..300]] {
        assert_eq!(text_of("a.pdf", bytes), Err(Problem::Broken), "{} bayt", bytes.len());
    }
}

/// Ölçüsü olmayan sayfada kütüphane `expect("MediaBox")` ile panik yapar. Önce bunun gerçekten
/// olduğunu, sonra bizim onu hataya çevirdiğimizi gösterir.
#[test]
fn panic_inside_the_pdf_library_is_caught() {
    let bytes = pdf(&[
        CATALOG,
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        &stream("", WORDS),
        FONT,
    ]);
    assert!(std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&bytes)).is_err());
    assert_eq!(text_of("a.pdf", &bytes), Err(Problem::Broken));
}

/// Yığın taşması yakalanamaz ve bütün süreci kapatır; bu testin bitmesi bile bir kanıttır.
#[test]
fn pdf_that_calls_itself_does_not_crash_the_app() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 4 0 R \
                /Resources << /Font << /F1 5 0 R >> /XObject << /Again 6 0 R >> >> >>";
    let with_form = |kind: &str, form: &str| {
        pdf(&[
            CATALOG,
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            page,
            &stream("", "/Again Do"),
            FONT,
            &stream(kind, form),
        ])
    };
    // Aynı yapı kendini çağırmıyorsa sorunsuz okunur.
    assert!(text_of("a.pdf", &with_form("/Subtype /Form", WORDS)).unwrap().contains("PostgreSQL"));
    // Kütüphane türe bakmadığı için türü yazılmamış form da tehlikelidir.
    for kind in ["/Subtype /Form", ""] {
        assert_eq!(text_of("a.pdf", &with_form(kind, "/Again Do")), Err(Problem::Broken));
    }

    let own_parent = pdf(&[
        CATALOG,
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /Parent 2 0 R >>",
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>",
        &stream("", WORDS),
    ]);
    assert_eq!(text_of("a.pdf", &own_parent), Err(Problem::Broken));
}

/// Kütüphane resim baytlarını da komut sanır; rastgele baytlar "yazı tipi seç" komutuna benzerse panik yapar.
#[test]
fn picture_bytes_are_never_read_as_commands() {
    let bytes = pdf(&[
        CATALOG,
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> /XObject << /Logo 6 0 R >> >> >>",
        &stream("", &format!("/Logo Do {WORDS}")),
        FONT,
        &stream("/Type /XObject /Subtype /Image /Width 1 /Height 1", "7 Tf"),
    ]);
    assert!(std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&bytes)).is_err());
    assert!(text_of("a.pdf", &bytes).unwrap().contains("PostgreSQL"));
}

#[test]
fn docx_text_is_read_with_escapes_and_paragraphs() {
    let bytes = docx(
        "<w:p><w:r><w:t>Araştırma &amp; Geliştirme</w:t></w:r></w:p>\
         <w:p><w:r><w:t xml:space=\"preserve\">C# </w:t></w:r><w:r><w:t>uzmanı &#350;irin</w:t><w:tab/><w:t>İzmir</w:t></w:r></w:p>\
         <w:p><w:r><w:delText>silinmiş</w:delText><w:t>T</w:t><w:noBreakHyphen/><w:t>SQL</w:t></w:r></w:p>",
    );
    assert_eq!(text_of("ilan.docx", &bytes).unwrap(), "Araştırma & Geliştirme\nC# uzmanı Şirin İzmir\nT-SQL");
}

#[test]
fn docx_text_box_is_not_read_twice() {
    let bytes = docx(&format!(
        "<w:p><mc:AlternateContent><mc:Choice><w:p><w:t>{TEXT}</w:t></w:p></mc:Choice>\
         <mc:Fallback><w:p><w:t>{TEXT}</w:t></w:p></mc:Fallback></mc:AlternateContent></w:p>"
    ));
    assert_eq!(text_of("ilan.docx", &bytes).unwrap(), TEXT);
}

#[test]
fn damaged_locked_and_oversized_docx_are_told_apart() {
    let good = docx(&format!("<w:p><w:t>{TEXT}</w:t></w:p>"));
    assert!(text_of("a.docx", &good).is_ok());
    for bytes in [b"PK\x03\x04".to_vec(), good[..good.len() / 2].to_vec(), zipped("other.xml", b"<a/>")] {
        assert_eq!(text_of("a.docx", &bytes), Err(Problem::Broken));
    }
    assert_eq!(text_of("a.docx", &docx("<w:p><w:t>yarım</w:p>")), Err(Problem::Broken));

    let old_word = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    assert_eq!(text_of("a.docx", &old_word), Err(Problem::Unsupported));
    let mut locked = old_word.to_vec();
    locked.extend("EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes));
    assert_eq!(text_of("a.docx", &locked), Err(Problem::Locked));

    // "Zip bombası": küçücük dosya, açılınca 51 MB.
    let bomb = docx(&" ".repeat(51 * 1024 * 1024));
    assert!(bomb.len() < 1024 * 1024);
    assert_eq!(text_of("a.docx", &bomb), Err(Problem::Broken));
}

#[test]
fn plain_text_is_read_in_every_common_encoding() {
    let wide = |mark: [u8; 2], split: fn(u16) -> [u8; 2]| {
        mark.into_iter().chain(TEXT.encode_utf16().flat_map(split)).collect::<Vec<u8>>()
    };
    let windows: Vec<u8> = TEXT
        .chars()
        .map(|letter| match letter {
            'Ğ' => 0xD0,
            'İ' => 0xDD,
            'Ş' => 0xDE,
            'ğ' => 0xF0,
            'ı' => 0xFD,
            'ş' => 0xFE,
            other => u8::try_from(u32::from(other)).unwrap(),
        })
        .collect();
    let files = [
        TEXT.as_bytes().to_vec(),
        format!("\u{feff}{TEXT}").into_bytes(),
        wide([0xFF, 0xFE], u16::to_le_bytes),
        wide([0xFE, 0xFF], u16::to_be_bytes),
        windows,
    ];
    for (index, bytes) in files.iter().enumerate() {
        assert_eq!(text_of("ilan.txt", bytes).as_deref(), Ok(TEXT), "{index}. kodlama");
    }

    // Word'den kopyalanan tırnak, tire ve madde işareti.
    let copied = b"\x95 \x93clean code\x94 \x96 m\xFChendis aran\xFDyor";
    assert_eq!(text_of("a.md", copied).unwrap(), "• “clean code” – mühendis aranıyor");
    assert_eq!(text_of("a.txt", b"binary\0file with enough letters"), Err(Problem::Broken));
}

#[test]
fn size_type_and_emptiness_are_checked() {
    assert_eq!(text_of("a.txt", &vec![b'a'; MAX_BYTES + 1]), Err(Problem::TooBig));
    assert!(text_of("a.txt", &vec![b'a'; MAX_BYTES]).is_ok());
    for name in ["a.doc", "a.pages", "a.exe", "pdf", ""] {
        assert_eq!(text_of(name, TEXT.as_bytes()), Err(Problem::Unsupported), "{name:?}");
    }
    for bytes in [&b""[..], b" \n\t ", b"12345 67890 12345 67890"] {
        assert_eq!(text_of("a.txt", bytes), Err(Problem::NoText));
    }
}

#[test]
fn attached_document_adds_topics_and_leaves_with_its_job() {
    let mut coach = Coach::new(Store::in_memory().unwrap()).unwrap();
    let job = Job {
        company: "Örnek".into(),
        role: "Geliştirici".into(),
        from_posting: true,
        topics: vec!["csharp".into()],
        status: None,
    };
    let id = coach.add_job(&job).unwrap();
    assert_eq!(coach.attach(id, "ilan.pdf", POSTING).unwrap(), 3);
    // Aynı konular ikinci belgede yeniden eklenmez.
    assert_eq!(coach.attach(id, "ek.txt", "PostgreSQL ve Redis bilen aranıyor".as_bytes()).unwrap(), 0);

    let view = coach.overview(0).unwrap().jobs.remove(0);
    let mut topics = view.job.topics.clone();
    topics.sort();
    assert_eq!(topics, ["csharp", "microservices", "nosql", "sql"]);
    let documents = view.documents;
    assert_eq!(documents.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["ilan.pdf", "ek.txt"]);
    assert_eq!(documents[0].bytes as usize, POSTING.len());
    // Özgün dosya bayt bayt saklanır.
    assert_eq!(coach.file(documents[0].id).unwrap().unwrap().content, POSTING);

    coach.remove_document(documents[1].id).unwrap();
    assert!(coach.file(documents[1].id).unwrap().is_none());
    assert_eq!(coach.overview(0).unwrap().jobs[0].documents.len(), 1);

    coach.remove_job(id).unwrap();
    assert!(coach.file(documents[0].id).unwrap().is_none());
}

#[test]
fn unreadable_document_or_unknown_job_leaves_nothing_behind() {
    let mut coach = Coach::new(Store::in_memory().unwrap()).unwrap();
    assert!(matches!(coach.attach(99, "ilan.pdf", POSTING), Err(Error::InvalidContent { .. })));
    let job =
        Job { company: "Örnek".into(), role: "R".into(), from_posting: false, topics: vec![], status: None };
    let id = coach.add_job(&job).unwrap();
    assert!(matches!(coach.attach(id, "a.pdf", LOCKED), Err(Error::Document(Problem::Locked))));
    assert!(coach.overview(0).unwrap().jobs[0].documents.is_empty());
}

/// Otuz kurgu başvuruluk liste. Mentorun hepsini görebilmesi için metnin eksiksiz çıkması gerekir.
#[test]
fn a_long_list_of_applications_is_read_completely() {
    let text = text_of("liste.pdf", include_bytes!("fixtures/applications.pdf")).unwrap();
    for number in 1..=30 {
        assert!(text.lines().any(|line| line.starts_with(&format!("{number}. "))), "{number}. başvuru yok");
    }
    assert!(text.contains("Çınaraltı Sigorta") && text.contains("Şimşek Kargo"));
}

/// Bu PDF harf genişliklerini aralık olarak yazar; yanlış okunursa kelimeler ortadan bölünür.
#[test]
fn words_are_not_split_between_letters() {
    let text = text_of("liste.pdf", include_bytes!("fixtures/applications.pdf")).unwrap();
    assert!(text.contains("7. Fındıklı Enerji - Backend Developer"), "{text}");
    assert!(text.contains("Durum: Yanıt bekleniyor. Kaynak: şirketin kariyer sayfası."), "{text}");
}

#[test]
fn questions_see_what_the_jobs_ask_for_and_the_sector_changes_daily() {
    use coach_core::companies::{Company, Fact, Match};
    use coach_core::model::Lang;
    let mut coach = Coach::new(Store::in_memory().unwrap()).unwrap();
    for number in 0..6 {
        let company = format!("Örnek {number}");
        let topics = vec!["sql".to_string()];
        let id = coach
            .add_job(&Job {
                company: company.clone(),
                role: "Dev".into(),
                from_posting: true,
                topics,
                status: None,
            })
            .unwrap();
        let need = |text: &str, topic: &str| Requirement {
            id: 0,
            text: text.into(),
            need: Need::Must,
            years: None,
            quote: "q".into(),
            topic: Some(topic.into()),
            met: None,
        };
        coach
            .save_requirements(id, &[need("Sorgu planı okuma", "sql"), need("Kafka", "microservices")])
            .unwrap();
        let fact = |text: String| Fact { text, url: "https://ornek.example/".into(), date: None };
        coach
            .save_company(&Company {
                name: company,
                at: 0,
                author: "Claude".into(),
                lang: Lang::Tr,
                found: Match::Employer,
                about: vec![fact(format!("{number}. sektör"))],
                products: vec![fact("Ürün".into())],
                technologies: vec![],
                news: vec![fact("Haber".into())],
                reasons: vec![],
            })
            .unwrap();
    }
    let mut brief = |now| coach.topic_brief(&["sql".into()], now).unwrap();
    let (today, tomorrow) = (brief(0), brief(DAY));
    assert_eq!(today.requirements, ["Sorgu planı okuma"], "yalnızca sorulan konunun şartı, bir kez");
    assert_eq!(today.fields, ["5. sektör", "4. sektör", "3. sektör", "2. sektör"]);
    assert_ne!(today.fields, tomorrow.fields);

    // Vaka, işin kendi şirketini görür; haberler vakaya girmez.
    let job = coach.overview(0).unwrap().jobs[0].id;
    let case = coach.case_brief(job, LevelChoice::Auto, 0).unwrap();
    assert_eq!(case.company, ["0. sektör", "Ürün"]);
}
