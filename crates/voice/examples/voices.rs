//! Bu bilgisayarda uygulamanın kullanabildiği sesleri listeler ve her birini duyulmayacak kadar kısık
//! okutup konuşmanın gerçekten bittiğini ölçer: `cargo run -p coach-voice --example voices`

use std::time::Instant;

use coach_core::model::Lang;
use coach_voice::speak::{Ending, Speaker, of, voices};

fn main() {
    let mut speaker = Speaker::default();
    for lang in [Lang::Tr, Lang::En] {
        for voice in of(voices(), lang) {
            let start = Instant::now();
            speaker.say("Servis yavaşladı. İlk neye bakarsınız?", &voice.id, 1.0, 0.01);
            let mut ending = Ending::new(start);
            while !ending.reached(speaker.speaking(), Instant::now()) {
                turn();
            }
            println!("{} {} doğal: {} süre: {:.1?}", voice.lang, voice.name, voice.natural, start.elapsed());
        }
    }
}

/// Uygulamada olay döngüsünü Tauri döndürür; burada elle döner.
fn turn() {
    #[cfg(target_os = "macos")]
    objc2_foundation::NSRunLoop::currentRunLoop()
        .runUntilDate(&objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(0.05));
    #[cfg(not(target_os = "macos"))]
    std::thread::sleep(std::time::Duration::from_millis(50));
}
