//! Gerçek ChatGPT ile deneme. Kendiliğinden koşmaz: hesabın kullanım hakkını harcar.
//!
//! Elle: `cargo test -p coach-mentor --test real -- --ignored --nocapture`
//! Buradaki bütün şirketler ve metinler uydurmadır.

use std::time::Instant;

use coach_core::Coach;
use coach_core::content::Bank;
use coach_core::documents;
use coach_core::model::{Answer, Body, Lang};
use coach_core::store::Store;
use coach_mentor::links::Online;
use coach_mentor::{cli, postings, questions};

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

/// Hesap sorusu hak harcamaz. E-posta yazdırılmaz, yalnızca gelip gelmediğine bakılır.
#[test]
#[ignore = "bu bilgisayarda açık hesap gerekir"]
fn the_real_programs_tell_account_and_limits() {
    for provider in cli::Provider::ALL {
        let started = Instant::now();
        let account = coach_mentor::account::account(provider).unwrap();
        println!(
            "{provider:?}: girişli {}, e-posta {}, plan {:?}, sınırlar {:?}, {:?}",
            account.signed_in,
            account.email.is_some(),
            account.plan,
            account.limits,
            started.elapsed()
        );
        assert!(account.signed_in && account.email.is_some() && !account.limits.is_empty());
    }
}

#[test]
#[ignore = "gerçek hesap gerekir, her mentora küçük bir istek gönderir"]
fn the_real_programs_report_their_tokens() {
    let schema = serde_json::json!({
        "type": "object", "properties": {"ok": {"type": "boolean"}}, "required": ["ok"], "additionalProperties": false
    });
    for choice in ["claude", "chatgpt"] {
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = seen.clone();
        let mentor = cli::choose(choice).unwrap().with_meter(std::sync::Arc::new(move |tokens, failed| {
            sink.lock().unwrap().push((tokens, failed))
        }));
        coach_mentor::Model::complete(
            &mentor,
            "Reply with ok set to true.",
            &schema,
            coach_mentor::Task::Grade,
        )
        .unwrap();
        println!("{choice}: {:?}", seen.lock().unwrap());
        assert!(matches!(seen.lock().unwrap()[..], [(Some(_), false)]));
    }
}

/// Tek konuya bir parti (en çok 5 soru). Uydurma bir kullanıcının bellekteki kaydına yazılır.
/// Mentoru `MENTOR` seçer: claude, chatgpt ya da auto.
#[test]
#[ignore = "gerçek hesap gerekir, bir parti soru yazdırır"]
fn one_small_batch_brings_new_ideas_and_no_copies() {
    let now = 1_800_000_000;
    let mut coach = Coach::new(Store::in_memory().unwrap()).unwrap();
    // İki kavram çözüldü: biri yanlış, biri doğru. Mentordan bunları başka durumla sorması istenir.
    for (id, correct) in [("sql-deadlock", false), ("sql-window", true)] {
        let answer = match coach.bank().question(id).unwrap().body.clone() {
            Body::Choice { answer, wrong } => {
                Answer::Choice { text: if correct { answer } else { wrong[0].t.clone() } }
            }
            other => panic!("çoktan seçmeli bekleniyordu: {other:?}"),
        };
        coach.answer(id, &answer, true, None, now).unwrap();
    }
    let brief = coach.topic_brief(&["sql".into()], now).unwrap();
    let vary = brief.topics[0].vary.clone();
    println!("farklı durumla istenen kavramlar: {vary:?}");

    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = seen.clone();
    let choice = std::env::var("MENTOR").unwrap_or("auto".into());
    let mentor = cli::choose(&choice)
        .unwrap()
        .with_meter(std::sync::Arc::new(move |tokens, failed| sink.lock().unwrap().push((tokens, failed))));
    let started = Instant::now();
    let written = questions::write(&mentor, &Online::default(), &brief, now, &mut rand::rng()).unwrap();
    println!("{} soru, {:?}, istekler {:?}", written.len(), started.elapsed(), seen.lock().unwrap());
    for question in &written {
        println!(
            "\n[{:?}] {:?} kopya {}\n{}",
            question.concept,
            question.level,
            coach.has_copy_of(question),
            question.q
        );
        println!("  {:?}\n  açıklama: {}", question.body, question.explain);
    }
    assert!(!written.is_empty() && written.len() <= 5);
    assert!(written.iter().all(|question| question.concept.is_some() && !coach.has_copy_of(question)));
    assert!(written.iter().any(|question| vary.iter().any(|concept| concept == question.concept())));
}
