//! Mentora verilen işin türü ve o işin ne kadar harcayabileceği.
//!
//! Her işe aynı model ve sınırsız arama verilince bir şirket araştırması 118 bin token tutuyordu.
//! Burada her iş yalnızca kendisine yetecek kadarını alır.

use std::time::Duration;

use crate::Web;

/// C#'taki `enum` gibi; ayarları `match` ile okunur, yeni iş eklenince derleyici eksik ayarı söyler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    /// Çoktan seçmeli soru yazma.
    Write,
    /// Yazılan soruların kör denetimi.
    Check,
    /// Şirket araştırma.
    Research,
    /// İlandan iş ve şart çıkarma.
    Extract,
    /// Vaka yazma ve prova planlama.
    Plan,
    /// Tek takip sorusu.
    FollowUp,
    /// Vaka ve prova değerlendirme.
    Grade,
    /// Mentora serbest soru.
    Talk,
}

/// İşin istediği model boyu. Adları sağlayıcı bilir (`cli`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Small,
    Usual,
}

impl Task {
    /// İnternet izni. İstemde kişisel bilgi varken sayfa açılmaz.
    pub fn web(self) -> Web {
        match self {
            Task::Research => Web::Read,
            Task::Write | Task::Check | Task::Talk => Web::Search,
            Task::Extract | Task::Plan | Task::FollowUp | Task::Grade => Web::Off,
        }
    }

    /// Doğruluk ve muhakeme isteyen işler küçük modele verilmez. Takip sorusu da öyle: cevaptaki
    /// boşluğu görmek ilan okumaktan zordur.
    pub(crate) fn size(self) -> Size {
        match self {
            Task::Research | Task::Extract => Size::Small,
            Task::Write | Task::Check | Task::Plan | Task::FollowUp | Task::Grade | Task::Talk => Size::Usual,
        }
    }

    /// En çok kaç arama. İstemde de yazar; model uymazsa program keser.
    pub(crate) fn searches(self) -> usize {
        match self {
            Task::Research => 3,
            Task::Write | Task::Check | Task::Talk => 2,
            Task::Extract | Task::Plan | Task::FollowUp | Task::Grade => 0,
        }
    }

    /// Modelin en çok kaç adım atabileceği: arama, sayfa açma ve yanıt. Her adım önceki her şeyi
    /// yeniden okutur, harcamayı asıl bu büyütür.
    pub(crate) fn steps(self) -> usize {
        match self {
            Task::Research => 12,
            _ => self.searches() * 2 + 4,
        }
    }

    pub(crate) fn timeout(self) -> Duration {
        Duration::from_secs(match self {
            Task::Research => 3 * 60,
            _ => 6 * 60,
        })
    }
}
