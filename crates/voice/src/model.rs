//! Konuşma tanıma dosyası: var mı, indir, doğrula, sil. Doğal ses de aynı indirmeyi kullanır.
//!
//! Dosya kuruluma konmaz, çünkü uygulamanın kendisinden kat kat büyüktür. Yarım kalan indirme
//! `.part` uzantısıyla durur ve kaldığı yerden sürer. Asıl adını ancak SHA-256'sı tutunca alır.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// İki boydan biri; ikisi de Türkçe ve İngilizce bilir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Large,
    Small,
}

/// Resmî whisper.cpp dağıtımındaki tek bir dosya.
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    pub size: Size,
    pub file: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

/// Çok hazır dosya varsa önce gelen kullanılır.
pub const SPECS: [Spec; 2] = [
    Spec {
        size: Size::Large,
        file: "ggml-large-v3-turbo-q5_0.bin",
        bytes: 574_041_195,
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
    },
    Spec {
        size: Size::Small,
        file: "ggml-small-q5_1.bin",
        bytes: 190_085_487,
        sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
    },
];

const HOME: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";
/// Dosya parça parça istenir: iptal hemen işler, kopan bağlantı yalnızca son parçayı yineler.
const PIECE: u64 = 8 * 1024 * 1024;
/// Hiç ilerlemeyen denemenin üst üste kaç kez yinelendiği.
const TRIES: u32 = 4;

/// Arayüze giden durum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub size: Size,
    pub bytes: u64,
    /// İnen bölüm. Tamamı indiyse `bytes` kadardır.
    pub have: u64,
    pub ready: bool,
}

/// Dosyanın bir parçasını veren yer. Testler internete çıkmasın diye arayüz olarak ayrıldı.
pub trait Source {
    /// `from`'dan başlayarak en çok `most` bayt.
    fn open(&self, file: &str, from: u64, most: u64) -> Result<Box<dyn Read>>;
}

pub struct Online {
    agent: ureq::Agent,
    home: &'static str,
}

impl Default for Online {
    fn default() -> Self {
        Self::at(HOME)
    }
}

impl Online {
    /// `home`: dosya adlarının ekleneceği adres.
    pub fn at(home: &'static str) -> Self {
        let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .https_only(true)
            .timeout_connect(Some(Duration::from_secs(15)))
            // Bir parçaya ait süre. Yarıda kesilse de inen baytlar diskte kalır.
            .timeout_global(Some(Duration::from_secs(120)))
            .build();
        Self { agent: config.into(), home }
    }
}

impl Source for Online {
    fn open(&self, file: &str, from: u64, most: u64) -> Result<Box<dyn Read>> {
        let response = self
            .agent
            .get(format!("{}/{file}", self.home))
            .header("Range", format!("bytes={from}-{}", from + most - 1))
            .call()
            .map_err(|error| Error::Download(error.to_string()))?;
        // 200 dönen sunucu dosyayı baştan yolluyordur; kaldığımız yere eklemek dosyayı bozardı.
        if response.status() != 206 {
            return Err(Error::Download(format!("beklenmeyen yanıt: {}", response.status())));
        }
        Ok(Box::new(response.into_body().into_reader()))
    }
}

/// Model dosyalarının durduğu klasör.
pub struct Shelf {
    folder: PathBuf,
}

impl Shelf {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub fn shown(&self) -> Vec<Shown> {
        SPECS.iter().map(|spec| self.show(spec)).collect()
    }

    fn show(&self, spec: &Spec) -> Shown {
        let ready = length(&self.path(spec)) == spec.bytes;
        let have = if ready { spec.bytes } else { length(&self.part(spec)).min(spec.bytes) };
        Shown { size: spec.size, bytes: spec.bytes, have, ready }
    }

    /// Kullanılacak dosya: hazır olanların en iyisi.
    pub fn best(&self) -> Option<(&'static Spec, PathBuf)> {
        SPECS.iter().find(|spec| self.show(spec).ready).map(|spec| (spec, self.path(spec)))
    }

    /// İndirir ya da yarım kalanı sürdürür. `progress`: inen bayt.
    pub fn download(
        &self,
        spec: &Spec,
        source: &dyn Source,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64),
    ) -> Result<()> {
        let item = Item { file: spec.file, bytes: spec.bytes, seal: Seal::Sha256(spec.sha256) };
        fetch(&self.folder, &item, source, cancel, progress)
    }

    /// Hem dosyayı hem yarım kalanı siler.
    pub fn remove(&self, spec: &Spec) -> Result<()> {
        clear(&self.folder, spec.file)
    }

    fn path(&self, spec: &Spec) -> PathBuf {
        self.folder.join(spec.file)
    }

    fn part(&self, spec: &Spec) -> PathBuf {
        part(&self.folder, spec.file)
    }
}

/// Dosyanın tutması gereken özeti.
#[derive(Debug, Clone, Copy)]
pub enum Seal {
    Sha256(&'static str),
    /// Git'in dosya kimliği. Küçük dosyalar için kaynağın yayımladığı tek özet budur.
    Git(&'static str),
}

/// İndirilecek dosya. `file` alt klasör de içerebilir.
#[derive(Debug, Clone, Copy)]
pub struct Item {
    pub file: &'static str,
    pub bytes: u64,
    pub seal: Seal,
}

impl Item {
    pub fn have(&self, folder: &Path) -> u64 {
        if self.ready(folder) { self.bytes } else { length(&part(folder, self.file)).min(self.bytes) }
    }

    pub fn ready(&self, folder: &Path) -> bool {
        length(&folder.join(self.file)) == self.bytes
    }

    pub fn check(&self, folder: &Path, cancel: &AtomicBool) -> Result<()> {
        if self.sealed(&folder.join(self.file), cancel)? { Ok(()) } else { Err(Error::Broken) }
    }

    fn sealed(&self, path: &Path, cancel: &AtomicBool) -> Result<bool> {
        Ok(match self.seal {
            Seal::Sha256(wanted) => digest(path, cancel)? == wanted,
            Seal::Git(wanted) => {
                let head = format!("blob {}\0", self.bytes);
                hash(path, Sha1::new().chain_update(head), cancel)? == wanted
            }
        })
    }
}

fn part(folder: &Path, file: &str) -> PathBuf {
    folder.join(format!("{file}.part"))
}

/// İndirir ya da yarım kalanı sürdürür. `progress`: bu dosyanın inen baytı.
pub fn fetch(
    folder: &Path,
    item: &Item,
    source: &dyn Source,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<()> {
    if item.ready(folder) {
        return Ok(());
    }
    let (part, path) = (part(folder, item.file), folder.join(item.file));
    fs::create_dir_all(path.parent().unwrap_or(folder))?;
    if length(&part) > item.bytes {
        fs::remove_file(&part)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(&part)?;
    let mut have = file.metadata()?.len();
    let mut failed = 0;
    while have < item.bytes {
        let before = have;
        let most = PIECE.min(item.bytes - have);
        let result = source
            .open(item.file, have, most)
            .and_then(|from| copy(from.take(most), &mut file, cancel, &mut have, progress));
        match result {
            // Disk dolması ya da iptal yinelenince düzelmez.
            Err(error @ (Error::Io(_) | Error::Cancelled)) => return Err(error),
            _ if have > before => failed = 0,
            Err(error) if failed + 1 >= TRIES => return Err(error),
            Ok(()) if failed + 1 >= TRIES => return Err(Error::Download("boş yanıt".into())),
            _ => {
                failed += 1;
                std::thread::sleep(Duration::from_millis(250 << failed));
            }
        }
    }
    file.sync_all()?;
    drop(file);
    if !item.sealed(&part, cancel)? {
        // Bozuk parça durursa sonraki deneme de aynı yerden sürüp yine tutmazdı.
        fs::remove_file(&part)?;
        return Err(Error::Broken);
    }
    fs::rename(&part, path)?;
    Ok(())
}

/// Dosyayı ve yarım kalanını siler.
pub fn clear(folder: &Path, file: &str) -> Result<()> {
    for path in [folder.join(file), part(folder, file)] {
        match fs::remove_file(path) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    Ok(())
}

/// Hazır dosya hâlâ indirildiği gibi mi? Başka bir programın bozduğu dosya motoru çökertebilir.
pub fn check(spec: &Spec, path: &Path, cancel: &AtomicBool) -> Result<()> {
    if digest(path, cancel)? == spec.sha256 { Ok(()) } else { Err(Error::Broken) }
}

fn length(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |data| data.len())
}

fn copy(
    mut from: impl Read,
    to: &mut File,
    cancel: &AtomicBool,
    have: &mut u64,
    progress: &mut dyn FnMut(u64),
) -> Result<()> {
    let mut buffer = vec![0; 64 * 1024];
    loop {
        stop_if(cancel)?;
        // Okuma hatası ağdandır, yazma hatası diskten: ikisinde yapılacak şey farklı.
        let read = from.read(&mut buffer).map_err(|error| Error::Download(error.to_string()))?;
        if read == 0 {
            return Ok(());
        }
        to.write_all(&buffer[..read])?;
        *have += read as u64;
        progress(*have);
    }
}

fn digest(path: &Path, cancel: &AtomicBool) -> Result<String> {
    hash(path, Sha256::new(), cancel)
}

fn hash(path: &Path, mut hash: impl Digest, cancel: &AtomicBool) -> Result<String> {
    let mut file = File::open(path)?;
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        stop_if(cancel)?;
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect());
        }
        hash.update(&buffer[..read]);
    }
}

pub(crate) fn stop_if(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::SeqCst) { Err(Error::Cancelled) } else { Ok(()) }
}
