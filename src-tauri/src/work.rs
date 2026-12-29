//! Süren mentor işlerinin kaydı: hangisi çalışıyor, nasıl durdurulur?

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard, PoisonError};

use coach_mentor::Cancel;
use serde::Deserialize;

/// İptal edilebilen işler. Aynı adlar src/api.ts içindeki `Work` tipindedir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Work {
    Connect,
    Exercise,
    Posting,
    Requirements,
    Company,
    Case,
    Rehearsal,
    Talk,
    /// Konuşma tanıma dosyasını indirme.
    Voice,
    /// Doğal sesi indirme.
    Natural,
    /// Konuşmayı yazıya çevirme.
    Hearing,
}

impl Work {
    /// Kullanım sayımındaki adı; src/api.ts içindeki `Spender` ile aynıdır.
    pub fn name(self) -> &'static str {
        match self {
            Work::Connect => "connect",
            Work::Exercise => "exercise",
            Work::Posting => "posting",
            Work::Requirements => "requirements",
            Work::Company => "company",
            Work::Case => "case",
            Work::Rehearsal => "rehearsal",
            Work::Talk => "talk",
            Work::Voice => "voice",
            Work::Natural => "natural",
            Work::Hearing => "hearing",
        }
    }

    /// Bir kez başlatılan iş en çok bu kadar token işleyebilir. Ölçülen harcamanın iki katına yakındır:
    /// olağan işi kesmez, kontrolden çıkanı durdurur.
    pub fn budget(self) -> i64 {
        match self {
            Work::Exercise => 140_000,
            Work::Company => 200_000,
            _ => 60_000,
        }
    }

    /// Mentor hesabını kullanıyor mu? Çıkış yapmak ötekileri etkilemez.
    fn needs_mentor(self) -> bool {
        !matches!(self, Work::Voice | Work::Natural | Work::Hearing)
    }
}

#[derive(Default)]
pub struct Works {
    running: Mutex<HashMap<Work, Cancel>>,
}

impl Works {
    pub fn start(&self, work: Work) -> Working<'_> {
        self.start_with(work, Cancel::default())
    }

    /// İşi kaydeder. Aynı türde eski bir iş sürüyorsa önce o durdurulur.
    pub fn start_with(&self, work: Work, cancel: Cancel) -> Working<'_> {
        if let Some(old) = self.lock().insert(work, Cancel::clone(&cancel)) {
            old.store(true, Ordering::SeqCst);
        }
        Working { works: self, work, cancel }
    }

    pub fn cancel(&self, work: Work) {
        if let Some(cancel) = self.lock().get(&work) {
            cancel.store(true, Ordering::SeqCst);
        }
    }

    /// Mentorun süren bir işi var mı?
    pub fn any(&self) -> bool {
        self.lock().keys().any(|work| work.needs_mentor())
    }

    /// Mentorun bütün işlerini durdurur.
    pub fn cancel_all(&self) {
        let running = self.lock();
        let mentor = running.iter().filter(|(work, _)| work.needs_mentor());
        mentor.for_each(|(_, cancel)| cancel.store(true, Ordering::SeqCst));
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Work, Cancel>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Süren tek bir iş. Kapsamdan çıkınca kaydı kendiliğinden silinir (C#'taki `IDisposable`).
pub struct Working<'a> {
    works: &'a Works,
    work: Work,
    cancel: Cancel,
}

impl Working<'_> {
    pub fn cancel(&self) -> Cancel {
        Cancel::clone(&self.cancel)
    }
}

impl Drop for Working<'_> {
    fn drop(&mut self) {
        let mut running = self.works.lock();
        // Bu arada yerine yeni bir iş geçmişse onun kaydına dokunma.
        if running.get(&self.work).is_some_and(|cancel| Cancel::ptr_eq(cancel, &self.cancel)) {
            running.remove(&self.work);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stopped(work: &Working) -> bool {
        work.cancel().load(Ordering::SeqCst)
    }

    #[test]
    fn a_new_run_stops_the_old_one_and_survives_its_end() {
        let works = Works::default();
        let old = works.start(Work::Case);
        let new = works.start(Work::Case);
        assert!(stopped(&old) && !stopped(&new));
        drop(old);
        works.cancel(Work::Case);
        assert!(stopped(&new), "eski iş biterken yenisinin kaydını silmemeli");
    }

    #[test]
    fn cancelling_touches_only_the_named_work() {
        let works = Works::default();
        let (case, exercise) = (works.start(Work::Case), works.start(Work::Exercise));
        works.cancel(Work::Exercise);
        assert!(!stopped(&case) && stopped(&exercise));
        works.cancel_all();
        assert!(stopped(&case) && works.any());
        let download = works.start(Work::Voice);
        works.cancel_all();
        assert!(!stopped(&download), "hesaptan çıkmak dosya indirmeyi durdurmaz");
        drop((case, exercise));
        assert!(!works.any());
    }
}
