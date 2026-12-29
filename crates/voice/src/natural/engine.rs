//! Modelin çalıştırılması: süre tahmini, metin kodlama, gürültüden sese adımlar, dalga biçimi.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use coach_core::model::Lang;
use ort::session::Session;
use ort::value::Tensor;
use rand::RngExt;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::{Maker, Sound};
use crate::model::stop_if;
use crate::script::tagged;
use crate::{Error, Result};

/// Gürültüden sese kaç adımda gidilir. Örnek kodun değeri; artarsa yavaşlar.
const STEPS: usize = 8;
/// Örnek kodun olağan hızı; kullanıcının seçimi bununla çarpılır.
const SPEED: f32 = 1.05;
/// Cümle sonundaki es, saniye.
const PAUSE: f32 = 0.3;
/// En çok 300 karakterlik parça bundan uzun sürmez; bozuk bir tahmin belleği doldurmasın.
const LONGEST: f32 = 60.0;

#[derive(Deserialize)]
struct Config {
    ae: Wave,
    ttl: Latent,
}

#[derive(Deserialize)]
struct Wave {
    sample_rate: u32,
    base_chunk_size: usize,
}

#[derive(Deserialize)]
struct Latent {
    chunk_compress_factor: usize,
    latent_dim: usize,
}

#[derive(Deserialize)]
struct Style {
    style_ttl: Block,
    style_dp: Block,
}

#[derive(Deserialize)]
struct Block {
    data: Vec<Vec<Vec<f32>>>,
    dims: Vec<usize>,
}

impl Block {
    fn tensor(self) -> Result<Tensor<f32>> {
        tensor(self.dims, self.data.into_iter().flatten().flatten().collect())
    }
}

pub struct Engine {
    folder: PathBuf,
    config: Config,
    /// Karakterin Unicode numarası → modelin numarası; bilinmeyen -1.
    letters: Vec<i64>,
    duration: Session,
    encoder: Session,
    estimator: Session,
    vocoder: Session,
}

impl From<ort::Error> for Error {
    fn from(error: ort::Error) -> Self {
        Error::Engine(error.to_string())
    }
}

impl Engine {
    pub fn load(folder: PathBuf) -> Result<Self> {
        // Kitaplık Windows'ta kullanım bilgisi yollayabiliyor; kapatılır.
        let environment = ort::environment::init().with_name("tutod").with_telemetry(false).build()?;
        let session = |name: &str| -> Result<Session> {
            Ok(Session::builder(&environment)?.commit_from_file(folder.join("onnx").join(name))?)
        };
        Ok(Self {
            config: json(&folder.join("onnx/tts.json"))?,
            letters: json(&folder.join("onnx/unicode_indexer.json"))?,
            duration: session("duration_predictor.onnx")?,
            encoder: session("text_encoder.onnx")?,
            estimator: session("vector_estimator.onnx")?,
            vocoder: session("vocoder.onnx")?,
            folder,
        })
    }

    /// `style`: "F1" gibi. `pace`: 1 olağan hız.
    pub fn voice(&mut self, lang: Lang, style: &str, pace: f32) -> Result<impl Maker + '_> {
        let style: Style = json(&self.folder.join(format!("voice_styles/{style}.json")))?;
        Ok(Reader {
            text_style: style.style_ttl.tensor()?,
            time_style: style.style_dp.tensor()?,
            speed: SPEED * pace,
            engine: self,
            lang,
        })
    }
}

struct Reader<'a> {
    engine: &'a mut Engine,
    text_style: Tensor<f32>,
    time_style: Tensor<f32>,
    speed: f32,
    lang: Lang,
}

impl Maker for Reader<'_> {
    fn make(&mut self, piece: &str, cancel: &AtomicBool) -> Result<Sound> {
        stop_if(cancel)?;
        let engine = &mut *self.engine;
        let ids: Vec<i64> = tagged(piece, self.lang)
            .chars()
            .filter_map(|letter| engine.letters.get(letter as usize).copied())
            // Modelin tanımadığı karakter okunmaz.
            .filter(|id| *id >= 0)
            .collect();
        let count = ids.len();
        let ids = Tensor::from_array(([1, count], ids))?;
        let text_mask = tensor(vec![1, 1, count], vec![1.0; count])?;

        let found = engine.duration.run(ort::inputs! {
            "text_ids" => &ids, "style_dp" => &self.time_style, "text_mask" => &text_mask
        })?;
        let seconds = found["duration"].try_extract_tensor::<f32>()?.1.first().copied().unwrap_or(f32::NAN);
        let seconds = seconds / self.speed;
        if !(seconds > 0.0 && seconds <= LONGEST) {
            return Err(Error::Engine(format!("beklenmeyen süre: {seconds}")));
        }
        let encoded = engine.encoder.run(ort::inputs! {
            "text_ids" => &ids, "style_ttl" => &self.text_style, "text_mask" => &text_mask
        })?;

        let rate = engine.config.ae.sample_rate;
        let length = (seconds * rate as f32) as usize;
        let chunk = engine.config.ae.base_chunk_size * engine.config.ttl.chunk_compress_factor;
        let depth = engine.config.ttl.latent_dim * engine.config.ttl.chunk_compress_factor;
        let frames = length.div_ceil(chunk);
        let mut latent = tensor(vec![1, depth, frames], noise(depth * frames))?;
        let latent_mask = tensor(vec![1, 1, frames], vec![1.0; frames])?;
        let total = tensor(vec![1], vec![STEPS as f32])?;
        for step in 0..STEPS {
            stop_if(cancel)?;
            let current = tensor(vec![1], vec![step as f32])?;
            let cleaner = engine.estimator.run(ort::inputs! {
                "noisy_latent" => &latent,
                "text_emb" => &encoded["text_emb"],
                "style_ttl" => &self.text_style,
                "latent_mask" => &latent_mask,
                "text_mask" => &text_mask,
                "current_step" => &current,
                "total_step" => &total
            })?;
            let values = cleaner["denoised_latent"].try_extract_tensor::<f32>()?.1.to_vec();
            latent = tensor(vec![1, depth, frames], values)?;
        }
        stop_if(cancel)?;
        let wave = engine.vocoder.run(ort::inputs! { "latent" => &latent })?;
        let mut samples = wave["wav_tts"].try_extract_tensor::<f32>()?.1.to_vec();
        samples.truncate(length);
        if samples.iter().any(|sample| !sample.is_finite()) {
            return Err(Error::Engine("bozuk ses üretildi".into()));
        }
        samples.extend(std::iter::repeat_n(0.0, (PAUSE * rate as f32) as usize));
        Ok(Sound { samples, rate })
    }
}

fn json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    // İndirilen dosya okunamıyorsa bozulmuştur; silip yeniden indirmek çözer.
    serde_json::from_reader(BufReader::new(File::open(path)?)).map_err(|_| Error::Broken)
}

fn tensor(shape: Vec<usize>, values: Vec<f32>) -> Result<Tensor<f32>> {
    Ok(Tensor::from_array((shape, values))?)
}

/// Ortalaması 0, sapması 1 olan gürültü (Box-Muller).
fn noise(count: usize) -> Vec<f32> {
    let mut rng = rand::rng();
    (0..count)
        .map(|_| {
            let (a, b): (f32, f32) = (rng.random(), rng.random());
            (-2.0 * (1.0 - a).ln()).sqrt() * (std::f32::consts::TAU * b).cos()
        })
        .collect()
}
