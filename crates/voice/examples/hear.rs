//! Elle deneme: `cargo run --release -p coach-voice --example hear -- model.bin tr ses.s16`
//! Ses dosyası ham örneklerdir: 16 kHz, tek kanal, 16 bit.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use coach_core::model::Lang;
use coach_voice::hear;

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [model, lang, sound, ..] = given.as_slice() else {
        return eprintln!("model, dil ve ses dosyası ver");
    };
    let lang = if lang == "tr" { Lang::Tr } else { Lang::En };
    let bytes = std::fs::read(sound).expect("ses okunamadı");
    let cancel = Arc::new(AtomicBool::new(false));
    // Dördüncü argüman: bu kadar milisaniye sonra iptal et.
    if let Some(wait) = std::env::args().nth(4).and_then(|wait| wait.parse().ok()) {
        let cancel = Arc::clone(&cancel);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(wait));
            cancel.store(true, Ordering::SeqCst);
        });
    }
    let started = Instant::now();
    println!("{:?}", hear::transcribe(model.as_ref(), &hear::samples(&bytes), lang, &cancel));
    println!("{:?}", started.elapsed());
}
