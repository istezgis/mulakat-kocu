# Arayüz: `src/`

React ve TypeScript. Ek bir arayüz kütüphanesi, yönlendirici ya da durum yöneticisi yok; dört ekran ve bir quiz için gerekmiyor.

## Dosyalar

| Dosya | İşi |
|---|---|
| `main.tsx` | Yazı tiplerini ve stilleri yükler, `App`'i ekrana koyar |
| `App.tsx` | Hangi ekran açık, hangi veri yüklü |
| `api.ts` | Rust ile tek temas noktası |
| `i18n.ts` | Türkçe ve İngilizce metinler |
| `ui.tsx` | Ortak küçük parçalar: hata, bağlantı, video listesi |
| `screens/` | Bugün, Konular, İşler, Ayarlar |
| `quiz/` | Tur, üç soru türü, açıklama, özet |
| `styles.css` | Bütün görünüm |

## `api.ts`

```ts
answer: (id: string, answer: Answer, confident: boolean) =>
  invoke<Feedback>("answer", { id, answer, confident }),
```

- `invoke` komutun adını ve argümanlarını Rust'a yollar, `Promise` döner.
- Tipler `view.rs`'in aynasıdır. **Riski:** Rust değişip burası unutulursa derleyici uyarmaz. `App.test.tsx`'teki son test en azından komut adlarının iki tarafta aynı olduğunu denetler.
- `Answer` bir **discriminated union**'dır: `kind` alanına bakınca TypeScript geri kalan alanları bilir. Rust'taki `enum`un karşılığı.

## `App.tsx`

- `useState`: bileşenin hafızası. Değişince ekran yeniden çizilir. WPF'teki `INotifyPropertyChanged`'in yerini tutar.
- `useEffect(…, [bağımlılıklar])`: ekranın dışıyla iş. Açılışta veri yükler ve "writing" olayını dinler. Döndürdüğü fonksiyon temizliktir; dinleyici kapatılmazsa sızar.
- `attempt(work)`: hata yakalamayı tek yerde toplar.
- Tema `<html data-theme="dark">` olarak yazılır; renk seçimini CSS yapar. `setTheme` pencere çubuğunu da değiştirir.
- `<Quiz key={round.key}>`: `key` değişince React bileşeni sıfırdan kurar. Yeni tur eskisinin cevaplarını taşımaz.

## `i18n.ts`

```ts
const tr = { … };
export type Texts = typeof tr;
const en: Texts = { … };
```

- Türkçe nesnenin tipi, İngilizcenin sözleşmesidir. Bir metni çevirmeyi unutursan **derlenmez**.
- Sayı içeren metinler fonksiyondur: İngilizcede "1 question" ve "2 questions" ayrımı böyle çözülür.
- `createContext` metinleri her bileşene parametreyle taşımadan ulaştırır.

## `quiz/`

`Quiz.tsx` turun durumunu tutar: kaçıncı soru, sonuçlar, açık olan geri bildirim. `question` tanımsızsa tur bitmiştir ve özet gelir.

`submit` başında `if (sending || feedback) return;` var: çift tıklama iki yanıt kaydetmesin.

`Submit.tsx` klavyeyi dinler: Enter "Eminim", T "Tahmin". Odak zaten bu düğmelerdeyse karışmaz, yoksa Enter iki kez sayılırdı.

`ChoiceQuestion.tsx` gerçek `<input type="radio">` kullanır, görünmez yapıp etiketi biçimlendirir. Böylece ok tuşları ve ekran okuyucu bedavaya çalışır. Yanıttan sonra gerekçeler her şıkkın altında açılır; `grid-template-rows: 0fr → 1fr` geçişi, yüksekliği bilmeden yumuşak açılma sağlar.

`OrderQuestion.tsx` sürükleme yerine sırayla seçme kullanır. Klavyeyle de çalışır, daha hızlıdır.

`RecallQuestion.tsx` önce sana cevap kurdurur, sonra beklenen noktaları gösterir. Yazdığın metin hiçbir yere gitmez.

`Explanation.tsx` açılınca odağı "Sonraki"ye verir; `preventScroll` sayfayı yerinde tutar. `role="status"` sonucu ekran okuyucuya duyurur.

`Summary.tsx` puanı kutlamaz; zorlandığın soruların açıklamasını yineler. Tur bitiminde bir kez daha görmek hatırlamayı güçlendirir.

## `styles.css`

- **Fikir:** Sınav kâğıdı lacivert, mentorun kalemi pembe. Pembe yalnızca mentorun sözünde geçer; göz onu öğrenir.
- Renkler CSS değişkenidir. Koyu tema yalnızca değişkenleri değiştirir, tek bir kural bile tekrarlanmaz.
- "Sistem" seçiliyken `prefers-color-scheme` izlenir. Koyu renkler iki yerde yazılıdır, çünkü CSS'te "seçildiyse YA DA sistem koyuysa" tek seçiciyle yazılamaz.
- Yazı tipleri paketin içindedir, internet istemez. Gövde yazısı Atkinson Hyperlegible: benzer harfleri (I, l, 1 ve 0, O) ayırt etmek için tasarlanmıştır.
- `prefers-reduced-motion`: hareket istemeyen kullanıcıya geçiş gösterilmez.

## `App.test.tsx`

Gerçek bileşenler çalışır, yalnızca Rust taklit edilir (`mockIPC`). Test, kullanıcı gibi düğmenin **adını** arar (`getByRole("button", { name: "Başla" })`). İç yapı değişse de davranış aynıysa test kırılmaz.
