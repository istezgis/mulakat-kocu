//! Gerçek ChatGPT ile deneme. Kendiliğinden koşmaz: hesabın kullanım hakkını harcar.
//!
//! Elle: `cargo test -p coach-mentor --test real -- --ignored --nocapture`
//! Buradaki bütün şirketler ve metinler uydurmadır.

use std::time::Instant;

use coach_core::content::Bank;
use coach_core::documents;
use coach_core::model::Lang;
use coach_mentor::{cli, postings};

const POSTING: &str = "Örnek Ödeme A.Ş. Kıdemli Backend Developer arıyor.\n\
    Aranan nitelikler:\n- En az 5 yıl C# ve .NET deneyimi\n- MSSQL üzerinde sorgu iyileştirme\n\
    - Tercihen Kafka deneyimi\nHaftada iki gün ofisten çalışma.";
const SUMMARY: &str = "Başvurularım\n1. Örnek Ödeme A.Ş. - Kıdemli Backend Developer\n\
    Başvuru tarihi: 3 Aralık. Durum: yanıt bekleniyor.";
const APPLICATIONS: &[u8] = include_bytes!("../../core/tests/fixtures/applications.pdf");

#[test]
#[ignore = "gerçek ChatGPT hesabı gerekir"]
fn chatgpt_reads_postings_and_long_lists() {
    let bank = Bank::embedded(Lang::Tr).unwrap();
    let model = cli::choose("chatgpt").unwrap();
    let text = documents::text_of("basvurular.pdf", APPLICATIONS).unwrap();

    let started = Instant::now();
    let one = postings::read_jobs(&model, &bank, POSTING).unwrap();
    println!("tek ilan {:?}: {one:?}", started.elapsed());
    assert_eq!(one.len(), 1);

    let started = Instant::now();
    let many = postings::read_jobs(&model, &bank, &text).unwrap();
    println!("liste {:?}: {} iş", started.elapsed(), many.len());
    for job in &many {
        println!("  {} | {} | {:?}", job.company, job.role, job.topics);
    }
    assert_eq!(many.len(), 30);
    assert!(many.iter().all(|job| !job.company.is_empty() && !job.role.is_empty()));

    let asked = postings::read_requirements(&model, &bank, &[POSTING.into()], Lang::Tr).unwrap();
    println!("şartlar: {asked:#?}");
    assert!(asked.len() >= 3);

    let invented = postings::read_requirements(&model, &bank, &[SUMMARY.into()], Lang::Tr).unwrap();
    assert!(invented.is_empty(), "ilan metni yokken şart uyduruldu: {invented:?}");
}
