//! Doğal ses, gerçek model inmeden: indirme sahte kaynaktan, hesap elle yazılmış dört minik ONNX
//! modelinden geçer. Gerçek modelin giriş ve çıkış adları aynıdır; sesin güzelliği burada ölçülmez.

use std::cell::RefCell;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use coach_core::model::Lang;
use coach_voice::model::{Item, Seal, Source};
use coach_voice::natural::{Engine, Maker, Output, SUPPORTED, Shelf, Sound, read, style_of, voices};
use coach_voice::{Error, Result};

static ITEMS: [Item; 2] = [
    Item { file: "LICENSE", bytes: 5, seal: Seal::Git("9033296159b99df844df0d5740fc8ea1d2572a84") },
    Item {
        file: "onnx/a.onnx",
        bytes: 5,
        seal: Seal::Sha256("2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"),
    },
];

struct Fake(RefCell<Vec<String>>, &'static [u8]);

impl Source for Fake {
    fn open(&self, file: &str, from: u64, _: u64) -> Result<Box<dyn Read>> {
        self.0.borrow_mut().push(file.into());
        let content = if file == "LICENSE" { b"hallo" } else { self.1 };
        Ok(Box::new(Cursor::new(&content[from as usize..])))
    }
}

#[test]
fn all_files_come_are_checked_and_can_be_removed() {
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::of(folder.path().into(), &ITEMS);
    let (source, go) = (Fake(RefCell::default(), b"hello"), AtomicBool::new(false));
    let mut steps = Vec::new();
    shelf.download(&source, &go, &mut |have| steps.push(have)).unwrap();
    assert!(steps.is_sorted() && steps.last() == Some(&10), "{steps:?}");
    let shown = shelf.shown();
    assert!(shown.ready && shown.have == shown.bytes);
    shelf.check(&go).unwrap();
    // Hazır dosya yeniden inmez.
    shelf.download(&source, &go, &mut |_| {}).unwrap();
    assert_eq!(*source.0.borrow(), ["LICENSE", "onnx/a.onnx"]);

    std::fs::write(folder.path().join("supertonic-3/onnx/a.onnx"), b"jello").unwrap();
    assert!(matches!(shelf.check(&go), Err(Error::Broken)));
    shelf.remove().unwrap();
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    assert!(matches!(shelf.engine(&go), Err(Error::Missing)));
}

#[test]
fn a_changed_file_is_refused_and_the_good_ones_stay() {
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::of(folder.path().into(), &ITEMS);
    let source = Fake(RefCell::default(), b"jello");
    let result = shelf.download(&source, &AtomicBool::new(false), &mut |_| {});
    assert!(matches!(result, Err(Error::Broken)));
    assert_eq!((shelf.shown().have, shelf.shown().ready), (5, false));
}

#[test]
fn ten_voices_read_both_languages() {
    for lang in [Lang::Tr, Lang::En] {
        let all = voices(lang);
        assert_eq!(all.len(), 10);
        assert!(all.iter().all(|voice| voice.natural && style_of(&voice.id).is_some()));
    }
    assert_eq!(style_of("supertonic:F1"), Some("F1"));
    assert_eq!((style_of("supertonic:../x"), style_of("com.apple.voice")), (None, None));
}

/// Her cümle için biraz bekleyip kendi numarasını çalan sahte üretici.
struct Slow(AtomicUsize, Option<usize>);

impl Maker for Slow {
    fn make(&mut self, _: &str, _: &AtomicBool) -> Result<Sound> {
        std::thread::sleep(Duration::from_millis(60));
        let number = self.0.fetch_add(1, Ordering::SeqCst);
        if self.1 == Some(number) {
            return Err(Error::Engine("deneme".into()));
        }
        Ok(Sound { samples: vec![number as f32], rate: 100 })
    }
}

#[derive(Default)]
struct Heard(Vec<f32>, Vec<Instant>, bool);

impl Output for Heard {
    fn play(&mut self, sound: Sound) {
        self.0.push(sound.samples[0]);
        self.1.push(Instant::now());
    }
    fn idle(&self) -> bool {
        true
    }
    fn stop(&mut self) {
        self.2 = true;
    }
}

fn three() -> Vec<String> {
    ["bir", "iki", "üç"].map(String::from).to_vec()
}

#[test]
fn the_first_sentence_plays_before_the_last_is_made() {
    let (mut heard, mut maker) = (Heard::default(), Slow(AtomicUsize::new(0), None));
    let start = Instant::now();
    read(&three(), &mut maker, &mut heard, &|| true).unwrap();
    assert_eq!(heard.0, [0.0, 1.0, 2.0]);
    assert!(heard.1[0] - start < Duration::from_millis(150) && heard.1[2] > heard.1[0]);
    assert!(!heard.2);
}

#[test]
fn hushing_stops_at_once_and_a_failure_is_told() {
    let (mut heard, mut maker) = (Heard::default(), Slow(AtomicUsize::new(0), None));
    read(&three(), &mut maker, &mut heard, &|| false).unwrap();
    assert!(heard.2 && heard.0.is_empty());

    let (mut heard, mut maker) = (Heard::default(), Slow(AtomicUsize::new(0), Some(1)));
    let result = read(&three(), &mut maker, &mut heard, &|| true);
    assert!(matches!(result, Err(Error::Engine(_))) && heard.2);
}

#[test]
fn the_pipeline_runs_on_the_real_runtime_with_tiny_models() {
    if !SUPPORTED {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    tiny::write(folder.path());
    let mut engine = Engine::load(folder.path().into()).unwrap();
    let go = AtomicBool::new(false);
    let mut length = |lang, pace, text: &str| {
        let sound = engine.voice(lang, "F1", pace).unwrap().make(text, &go).unwrap();
        assert_eq!(sound.rate, 100);
        sound.samples.len() - 30
    };
    // Sahte süre modeli her karaktere bir saniye verir; "<tr>Neden?</tr>" 15 karakterdir.
    assert_eq!(length(Lang::Tr, 1.0, "Neden?"), (15.0_f32 / 1.05 * 100.0) as usize);
    assert_eq!(length(Lang::Tr, 2.0, "Neden?"), (15.0_f32 / 2.1 * 100.0) as usize);
    // Modelin tanımadığı harf atlanır.
    assert_eq!(length(Lang::Tr, 1.0, "Ne漢den?"), (15.0_f32 / 1.05 * 100.0) as usize);

    let mut reader = engine.voice(Lang::Tr, "F1", 1.0).unwrap();
    assert!(matches!(reader.make(&"a".repeat(90), &go), Err(Error::Engine(_))), "süre sınırı");
    assert!(matches!(reader.make("a", &AtomicBool::new(true)), Err(Error::Cancelled)));
    drop(reader);
    std::fs::write(folder.path().join("voice_styles/F1.json"), "{").unwrap();
    assert!(matches!(engine.voice(Lang::Tr, "F1", 1.0), Err(Error::Broken)));
    std::fs::write(folder.path().join("onnx/vocoder.onnx"), "bozuk").unwrap();
    assert!(matches!(Engine::load(folder.path().into()), Err(Error::Engine(_))));
}

/// Protobuf'la elle yazılmış ONNX modelleri: gerçek modelin girişlerini ister, basit bir işlem yapar.
mod tiny {
    use super::Path;

    const FLOAT: u64 = 1;
    const INT64: u64 = 7;

    fn number(field: u64, value: u64) -> Vec<u8> {
        let mut bytes = varint(field << 3);
        bytes.extend(varint(value));
        bytes
    }

    fn nested(field: u64, content: &[u8]) -> Vec<u8> {
        let mut bytes = varint(field << 3 | 2);
        bytes.extend(varint(content.len() as u64));
        bytes.extend(content);
        bytes
    }

    fn varint(mut value: u64) -> Vec<u8> {
        let mut bytes = Vec::new();
        while value > 127 {
            bytes.push(value as u8 | 128);
            value >>= 7;
        }
        bytes.push(value as u8);
        bytes
    }

    /// Adı, tipi ve boyut sayısı olan giriş ya da çıkış.
    fn port(name: &str, kind: u64, rank: usize) -> Vec<u8> {
        let size = |at: usize| nested(1, &nested(2, format!("{name}{at}").as_bytes()));
        let shape: Vec<u8> = (0..rank).flat_map(size).collect();
        let tensor = [number(1, kind), nested(2, &shape)].concat();
        [nested(1, name.as_bytes()), nested(2, &nested(1, &tensor))].concat()
    }

    fn attribute(name: &str, values: &[u64]) -> Vec<u8> {
        let ints: Vec<u8> = values.iter().flat_map(|value| number(8, *value)).collect();
        nested(5, &[nested(1, name.as_bytes()), ints, number(20, 7)].concat())
    }

    fn flag(name: &str, value: u64) -> Vec<u8> {
        nested(5, &[nested(1, name.as_bytes()), number(3, value), number(20, 2)].concat())
    }

    fn model(
        op: &str,
        from: &str,
        attributes: Vec<u8>,
        inputs: &[Vec<u8>],
        output: (&str, usize),
    ) -> Vec<u8> {
        let node = [
            nested(1, from.as_bytes()),
            nested(2, output.0.as_bytes()),
            nested(4, op.as_bytes()),
            attributes,
        ];
        let mut graph = [nested(1, &node.concat()), nested(2, b"g")].concat();
        graph.extend(inputs.iter().flat_map(|input| nested(11, input)));
        graph.extend(nested(12, &port(output.0, FLOAT, output.1)));
        [number(1, 7), nested(7, &graph), nested(8, &number(2, 11))].concat()
    }

    pub fn write(folder: &Path) {
        for name in ["onnx", "voice_styles"] {
            std::fs::create_dir_all(folder.join(name)).unwrap();
        }
        let save = |name: &str, content: &[u8]| std::fs::write(folder.join(name), content).unwrap();
        let (ids, mask) = (port("text_ids", INT64, 2), port("text_mask", FLOAT, 3));
        let (text, time) = (port("style_ttl", FLOAT, 3), port("style_dp", FLOAT, 3));
        let sum = [attribute("axes", &[1, 2]), flag("keepdims", 0)].concat();
        let words = [ids.clone(), time, mask.clone()];
        save("onnx/duration_predictor.onnx", &model("ReduceSum", "text_mask", sum, &words, ("duration", 1)));
        let words = [ids, text.clone(), mask.clone()];
        save("onnx/text_encoder.onnx", &model("Identity", "text_mask", vec![], &words, ("text_emb", 3)));
        let noisy = [
            port("noisy_latent", FLOAT, 3),
            port("text_emb", FLOAT, 3),
            text,
            port("latent_mask", FLOAT, 3),
            mask,
            port("current_step", FLOAT, 1),
            port("total_step", FLOAT, 1),
        ];
        let clean = model("Identity", "noisy_latent", vec![], &noisy, ("denoised_latent", 3));
        save("onnx/vector_estimator.onnx", &clean);
        let wave = model("Flatten", "latent", flag("axis", 1), &[port("latent", FLOAT, 3)], ("wav_tts", 2));
        save("onnx/vocoder.onnx", &wave);
        // Bir kare 8 örnek: 4 × 2 derinlik de aynı sayıyı verir.
        save(
            "onnx/tts.json",
            br#"{"ae":{"sample_rate":100,"base_chunk_size":4},"ttl":{"chunk_compress_factor":2,"latent_dim":4}}"#,
        );
        let letters: Vec<i64> = (0..0x400).collect();
        save("onnx/unicode_indexer.json", format!("{letters:?}").as_bytes());
        let block = r#"{"data":[[[0.5,0.5]]],"dims":[1,1,2],"type":"float32"}"#;
        save("voice_styles/F1.json", format!(r#"{{"style_ttl":{block},"style_dp":{block}}}"#).as_bytes());
    }
}

/// Hoparlör ister, bu yüzden elle çalıştırılır. Ses kapalıdır, bir şey duyulmaz.
#[test]
#[ignore = "hoparlör ister"]
fn the_speakers_play_to_the_end_and_stop_when_told() {
    let sound = || Sound { samples: vec![0.1; 22_050], rate: 44_100 };
    let mut speakers = coach_voice::natural::Speakers::open(0.0).unwrap();
    speakers.play(sound());
    speakers.play(sound());
    let start = Instant::now();
    while !speakers.idle() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let taken = start.elapsed().as_secs_f32();
    assert!((0.7..1.8).contains(&taken), "{taken}");
    speakers.play(sound());
    speakers.stop();
    std::thread::sleep(Duration::from_millis(100));
    assert!(speakers.idle());
}
