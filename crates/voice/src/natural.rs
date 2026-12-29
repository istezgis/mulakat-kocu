//! Doğal ses: Supertonic 3 modeliyle soruyu bu bilgisayarda seslendirir. Metin gönderilmez.
//!
//! Model kuruluma konmaz; kullanıcı düğmeye basınca iner. Lisansı (OpenRAIL-M) bazı kullanımları
//! yasaklar ve sesin makine üretimi olduğunun söylenmesini ister; ikisini de arayüz gösterir.
//!
//! Hesabın sırası Supertonic'in örnek kodundan uyarlandı: Copyright (c) 2025 Supertone Inc., MIT
//! (`licenses/supertonic-code-MIT.txt`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use coach_core::model::Lang;
use serde::Serialize;

use crate::model::{Item, Seal, Source, clear, fetch, stop_if};
use crate::speak::Voice;
use crate::{Error, Result};

/// Sürüm sabittir: depo değişse bile aynı dosyalar iner.
pub const HOME: &str = "https://huggingface.co/supertone-oss-archive/supertonic-3/resolve/aafc6e32416a594460b32413efc49d7fe4ce6d46";

/// Modelle birlikte gösterilen lisans metni.
pub const LICENSE: &str = include_str!("../licenses/supertonic-3-OpenRAIL-M.txt");

const fn sha(file: &'static str, bytes: u64, digest: &'static str) -> Item {
    Item { file, bytes, seal: Seal::Sha256(digest) }
}

const fn git(file: &'static str, bytes: u64, digest: &'static str) -> Item {
    Item { file, bytes, seal: Seal::Git(digest) }
}

const ITEMS: [Item; 17] = [
    git("LICENSE", 15_007, "1e2cbe6cef94c8cdf3ed1fcebc0f5317ca7ad5a1"),
    git("onnx/tts.json", 8_253, "28575b0793c92607a0f0a292550df9bd17709a79"),
    git("onnx/unicode_indexer.json", 277_676, "3aaf4d33024aff0be455633c24b3636b3a810150"),
    git("voice_styles/F1.json", 292_046, "421365f307ed1535d8da16845031d0e9fa3e60c5"),
    git("voice_styles/F2.json", 292_423, "b09a3a433df8a4856d1d7d64736a56ddf37a4ea3"),
    git("voice_styles/F3.json", 290_794, "a366f94c77c4b440404071f1a52bed3ccf83a5ff"),
    git("voice_styles/F4.json", 291_808, "39c78a52795320c6101b7eaf984c0e2352fbdc18"),
    git("voice_styles/F5.json", 291_479, "06983f8816ad00a8eeb7efd37a33d457587e16f8"),
    git("voice_styles/M1.json", 291_748, "bddfff85a7c4c140c11620bd7005d86681dccdac"),
    git("voice_styles/M2.json", 292_055, "602ff6c4d6d48cdb71c37461f7c175d71fe8b34b"),
    git("voice_styles/M3.json", 290_198, "000b60436b77619b933fdc33628ad737595e6794"),
    git("voice_styles/M4.json", 291_522, "aae253ae81185fa06a6469c3f1cdff04ed121ddf"),
    git("voice_styles/M5.json", 291_469, "0536b252698830f8536c077edcb94e1ce4768ab6"),
    sha(
        "onnx/duration_predictor.onnx",
        3_700_147,
        "c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db",
    ),
    sha(
        "onnx/text_encoder.onnx",
        36_416_150,
        "c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff",
    ),
    sha("onnx/vocoder.onnx", 101_424_195, "085de76dd8e8d5836d6ca66826601f615939218f90e519f70ee8a36ed2a4c4ba"),
    sha(
        "onnx/vector_estimator.onnx",
        256_534_781,
        "883ac868ea0275ef0e991524dc64f16b3c0376efd7c320af6b53f5b780d7c61c",
    ),
];

/// Intel Mac'te modeli çalıştıran hazır kitaplık yoktur.
pub const SUPPORTED: bool = !cfg!(all(target_os = "macos", target_arch = "x86_64"));

/// Ses kimliklerinin başı; sistem sesleriyle karışmasın.
const PREFIX: &str = "supertonic:";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub bytes: u64,
    pub have: u64,
    pub ready: bool,
}

/// Modelin durduğu klasör.
pub struct Shelf {
    folder: PathBuf,
    items: &'static [Item],
}

impl Shelf {
    /// `models`: uygulamanın model klasörü.
    pub fn new(models: PathBuf) -> Self {
        Self::of(models, &ITEMS)
    }

    /// Testler küçük dosyalarla dener.
    pub fn of(models: PathBuf, items: &'static [Item]) -> Self {
        Self { folder: models.join("supertonic-3"), items }
    }

    pub fn shown(&self) -> Shown {
        Shown {
            bytes: self.items.iter().map(|item| item.bytes).sum(),
            have: self.items.iter().map(|item| item.have(&self.folder)).sum(),
            ready: self.items.iter().all(|item| item.ready(&self.folder)),
        }
    }

    /// Eksik dosyaları indirir. `progress`: bütün dosyaların inen baytı.
    pub fn download(
        &self,
        source: &dyn Source,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64),
    ) -> Result<()> {
        let mut done = 0;
        for item in self.items {
            fetch(&self.folder, item, source, cancel, &mut |have| progress(done + have))?;
            done += item.bytes;
            progress(done);
        }
        Ok(())
    }

    pub fn remove(&self) -> Result<()> {
        for item in self.items {
            clear(&self.folder, item.file)?;
        }
        // Yalnızca boş kalan klasörler; içine başka bir şey konduysa dokunulmaz.
        for folder in ["onnx", "voice_styles", ""] {
            let _ = std::fs::remove_dir(self.folder.join(folder));
        }
        Ok(())
    }

    /// Dosyalar hâlâ indirildiği gibi mi?
    pub fn check(&self, cancel: &AtomicBool) -> Result<()> {
        self.items.iter().try_for_each(|item| item.check(&self.folder, cancel))
    }

    pub fn engine(&self, cancel: &AtomicBool) -> Result<Engine> {
        if !self.shown().ready {
            return Err(Error::Missing);
        }
        stop_if(cancel)?;
        Engine::load(self.folder.clone())
    }
}

/// Modelin on sesi. Her biri iki dili de okur.
pub fn voices(lang: Lang) -> Vec<Voice> {
    let lang = match lang {
        Lang::Tr => "tr",
        Lang::En => "en",
    };
    let one = |female: bool, number: usize| Voice {
        id: format!("{PREFIX}{}{number}", if female { "F" } else { "M" }),
        name: format!("Supertonic {}{number}", if female { "F" } else { "M" }),
        lang: lang.into(),
        natural: true,
        female: Some(female),
    };
    (1..=5).map(|number| one(true, number)).chain((1..=5).map(|number| one(false, number))).collect()
}

/// Kimlik doğal seslerden birininse stil dosyasının adı.
pub fn style_of(voice: &str) -> Option<&str> {
    let style = voice.strip_prefix(PREFIX)?;
    voices(Lang::En).iter().any(|known| known.id == voice).then_some(style)
}

/// Üretilen ses: tek kanal.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub samples: Vec<f32>,
    pub rate: u32,
}

/// Sesin gittiği yer. Testler hoparlör açmasın diye arayüz olarak ayrıldı.
pub trait Output {
    fn play(&mut self, sound: Sound);
    fn idle(&self) -> bool;
    fn stop(&mut self);
}

/// Hesabı yapan taraf: metin parçasını sese çevirir.
pub trait Maker: Send {
    fn make(&mut self, piece: &str, cancel: &AtomicBool) -> Result<Sound>;
}

/// Parçaları sırayla üretir ve çalar; ilki hazır olunca beklemeden başlar. `go` "hayır" deyince hemen susar.
pub fn read(
    pieces: &[String],
    maker: &mut dyn Maker,
    output: &mut dyn Output,
    go: &dyn Fn() -> bool,
) -> Result<()> {
    const LOOK: Duration = Duration::from_millis(40);
    let cancel = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let (send, ready) = mpsc::channel();
        let stopped = &cancel;
        // Üretim ayrı parçacıkta sürer: çalarken sonraki cümle hazırlanır, susturma üretimi beklemez.
        scope.spawn(move || {
            for piece in pieces {
                let made = maker.make(piece, stopped);
                let failed = made.is_err();
                if send.send(made).is_err() || failed {
                    return;
                }
            }
        });
        let mut making = true;
        let result = loop {
            if !go() {
                output.stop();
                break Ok(());
            }
            match ready.recv_timeout(LOOK) {
                Ok(Ok(sound)) => output.play(sound),
                Ok(Err(error)) => {
                    output.stop();
                    break Err(error);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    making = false;
                    std::thread::sleep(LOOK);
                }
            }
            if !making && output.idle() {
                break Ok(());
            }
        };
        cancel.store(true, Ordering::SeqCst);
        result
    })
}

/// Bilgisayarın hoparlörü.
pub struct Speakers {
    // Bırakılırsa ses kesilir; bu yüzden elde tutulur.
    _device: rodio::MixerDeviceSink,
    player: rodio::Player,
}

impl Speakers {
    pub fn open(volume: f32) -> Result<Self> {
        let failed = |error: &dyn std::fmt::Display| Error::Engine(format!("hoparlör açılamadı: {error}"));
        let mut device = rodio::DeviceSinkBuilder::open_default_sink().map_err(|error| failed(&error))?;
        device.log_on_drop(false);
        let player = rodio::Player::connect_new(device.mixer());
        player.set_volume(volume);
        Ok(Self { _device: device, player })
    }
}

impl Output for Speakers {
    fn play(&mut self, sound: Sound) {
        let one = std::num::NonZero::<u16>::MIN;
        if let Some(rate) = std::num::NonZero::new(sound.rate) {
            self.player.append(rodio::buffer::SamplesBuffer::new(one, rate, sound.samples));
        }
    }

    fn idle(&self) -> bool {
        self.player.empty()
    }

    fn stop(&mut self) {
        self.player.stop();
    }
}

#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
mod engine;
#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
pub use engine::Engine;

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub use without::Engine;

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
mod without {
    use super::*;

    pub struct Engine;

    impl Engine {
        pub fn load(_: PathBuf) -> Result<Self> {
            Err(Error::Engine("bu işlemcide doğal ses yok".into()))
        }

        pub fn voice(&mut self, _: Lang, _: &str, _: f32) -> Result<impl Maker + '_> {
            Err::<Self, _>(Error::Engine("bu işlemcide doğal ses yok".into()))
        }
    }

    impl Maker for Engine {
        fn make(&mut self, _: &str, _: &AtomicBool) -> Result<Sound> {
            Err(Error::Missing)
        }
    }
}
