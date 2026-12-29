//! İndirmenin kuralları, küçük bir sahte dosyayla. İnternete çıkılmaz.

use std::cell::RefCell;
use std::io::{Cursor, Read};
use std::sync::atomic::{AtomicBool, Ordering};

use coach_voice::model::{Shelf, Size, Source, Spec};
use coach_voice::{Error, Result};

const CONTENT: &[u8] = b"konusma tanima dosyasi";
const SPEC: Spec = Spec {
    size: Size::Small,
    file: "deneme.bin",
    bytes: CONTENT.len() as u64,
    sha256: "19d7dfece9c206779abac6547021def2c11f5c57a75fb62e37090865a6b9e853",
};

/// Her istekte sıradaki davranışı uygular: kaç bayt verecek ya da hata mı dönecek?
struct Fake {
    content: &'static [u8],
    plan: RefCell<Vec<Option<usize>>>,
    asked: RefCell<Vec<u64>>,
}

impl Fake {
    fn new(content: &'static [u8], plan: &[Option<usize>]) -> Self {
        Self { content, plan: RefCell::new(plan.to_vec()), asked: RefCell::default() }
    }
}

impl Source for Fake {
    fn open(&self, _: &str, from: u64, most: u64) -> Result<Box<dyn Read>> {
        self.asked.borrow_mut().push(from);
        let mut plan = self.plan.borrow_mut();
        let give = if plan.is_empty() { Some(usize::MAX) } else { plan.remove(0) };
        let give = give.ok_or(Error::Download("bağlantı koptu".into()))?;
        let rest = &self.content[from as usize..];
        Ok(Box::new(Cursor::new(&rest[..rest.len().min(most as usize).min(give)])))
    }
}

fn go(shelf: &Shelf, source: &Fake) -> Result<()> {
    shelf.download(&SPEC, source, &AtomicBool::new(false), &mut |_| {})
}

#[test]
fn a_broken_connection_continues_where_it_stopped() {
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::new(folder.path().join("models"));
    let source = Fake::new(CONTENT, &[Some(5), None, Some(4)]);
    go(&shelf, &source).unwrap();
    assert_eq!(*source.asked.borrow(), [0, 5, 5, 9]);
    assert_eq!(std::fs::read(folder.path().join("models/deneme.bin")).unwrap(), CONTENT);
    assert!(!folder.path().join("models/deneme.bin.part").exists());
    // Hazır dosya yeniden inmez.
    go(&shelf, &source).unwrap();
    assert_eq!(source.asked.borrow().len(), 4);
}

#[test]
fn a_file_with_the_wrong_digest_is_never_used() {
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::new(folder.path().into());
    let source = Fake::new(b"konusma tanima dosyasX", &[]);
    assert!(matches!(go(&shelf, &source), Err(Error::Broken)));
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0, "bozuk parça da durmaz");
}

#[test]
fn giving_up_keeps_what_was_downloaded() {
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::new(folder.path().into());
    let source = Fake::new(CONTENT, &[Some(7), None, None, None, None]);
    assert!(matches!(go(&shelf, &source), Err(Error::Download(_))));
    assert_eq!(std::fs::read(folder.path().join("deneme.bin.part")).unwrap(), &CONTENT[..7]);
}

#[test]
fn cancelling_stops_and_removing_cleans_up() {
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::new(folder.path().into());
    let cancel = AtomicBool::new(false);
    let source = Fake::new(CONTENT, &[Some(6)]);
    let result = shelf.download(&SPEC, &source, &cancel, &mut |_| cancel.store(true, Ordering::SeqCst));
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(folder.path().join("deneme.bin.part").exists());
    shelf.remove(&SPEC).unwrap();
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    shelf.remove(&SPEC).unwrap();
}

#[test]
fn the_shelf_tells_what_is_there() {
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::new(folder.path().into());
    std::fs::write(folder.path().join("ggml-small-q5_1.bin.part"), [0; 10]).unwrap();
    std::fs::write(folder.path().join("ggml-large-v3-turbo-q5_0.bin"), [0; 10]).unwrap();
    let shown = shelf.shown();
    assert!(shown.iter().all(|one| !one.ready), "boyu tutmayan dosya hazır sayılmaz");
    assert_eq!(shown[1].have, 10);
    assert!(shelf.best().is_none());
}
