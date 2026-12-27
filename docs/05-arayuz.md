# Arayüz: `src/`

React ve TypeScript. Ek bir arayüz kütüphanesi, yönlendirici ya da durum yöneticisi yok; bu boyutta bir uygulama için gerekmiyor.

## Dosyalar

| Dosya | İşi |
|---|---|
| `main.tsx` | Yazı tiplerini ve stilleri yükler, `App`'i ekrana koyar |
| `App.tsx` | Hangi ekran açık, hangi veri yüklü, masada hangi tur var |
| `api.ts` | Rust ile tek temas noktası |
| `i18n.ts` | Türkçe ve İngilizce metinler |
| `load.ts` | Veri yükleme: bekliyor, geldi, hata |
| `areas.ts`, `icons.tsx`, `ui.tsx` | Konu alanları ve renkleri, menü işaretleri, ortak küçük parçalar |
| `screens/` | İlk açılış, Bugün, Konular, İşler, Vakalar, Skor, Ayarlar |
| `today/`, `quiz/` | Çalışma masası; soru, açıklama, özet |
| `mentor/` | Bağlanma akışı ve penceresi |
| `jobs/`, `cases/`, `exercise/`, `score/` | O ekranların parçaları |
| `styles/` | Görünüm; renkler yalnızca `tokens.css` içinde |

## `api.ts`

```ts
answer: (id: string, answer: Answer, confident: boolean, exercise: number | null) =>
  invoke<Feedback>("answer", { id, answer, confident, exercise }),
```

- `invoke` komutun adını ve argümanlarını Rust'a yollar, `Promise` döner.
- Tipler `view.rs`'in aynasıdır. **Riski:** Rust değişip burası unutulursa derleyici uyarmaz. `App.test.tsx`'teki son test en azından komut adlarının iki tarafta aynı olduğunu denetler.
- `Answer` bir **discriminated union**'dır: `kind` alanına bakınca TypeScript geri kalan alanları bilir. Rust'taki `enum`un karşılığı.

## `App.tsx`

- `useState`: bileşenin hafızası. Değişince ekran yeniden çizilir. WPF'teki `INotifyPropertyChanged`'in yerini tutar.
- `useEffect(…, [bağımlılıklar])`: ekranın dışıyla iş. Döndürdüğü fonksiyon temizliktir; dinleyici kapatılmazsa sızar.
- `useRef`: değişince ekranı **çizdirmeyen** hafıza. Geç gelen bir olay en son değeri okusun diye kullanılır.
- `KEPT`: Bugün, İşler ve Vakalar kapanmaz, gizlenir. Yarım tur ya da yazdığın vaka cevabı sekme değişince kaybolmaz.
- Tema `<html data-theme="dark">` olarak yazılır; renk seçimini CSS yapar. `setTheme` pencere çubuğunu da değiştirir.
- "Başla" düğmesi yoktur: uygulama açılınca ilk soru masadadır.

## `load.ts`

İstekler numaralanır (`turn`). Yavaş gelen eski yanıt, yeni yanıtın üstüne yazmaz. Bu hataya **yarış durumu** denir; C#'ta eski isteği `CancellationToken` ile iptal ederek çözersin.

## `mentor/MentorContext.tsx`

Bağlanma akışı tek yerdedir; ilk ekran, Ayarlar ve pencere aynı durumu gösterir. `Flow` bir discriminated union'dır: `idle`, `confirm`, `running`, `failed`. "Hem çalışıyor hem hatalı" gibi saçma bir durum yazılamaz bile.

`withMentor(iş)`: mentor varsa işi yapar; yoksa bağlanma penceresini açar, bağlanınca kaldığı yerden sürdürür.

## `jobs/usePostings.ts`

Dosyalar sırayla okunur; biri bozuksa ötekiler sürer. Onaylayana kadar hiçbir şey kaydedilmez. Dosya Rust'a bayt olarak gider, arayüzün diske erişimi yoktur.

## `score/SortTable.tsx`

Ölçülmemiş (`null`) satırlar iki yönde de sonda kalır: ölçülmemiş, zayıf demek değildir.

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

`keys.ts` klavyeyi dinler: A-D şık seçer, Enter "Eminim", T "Tahmin". Odak bir metin kutusunda ya da başka bir düğmedeyse karışmaz.

`ChoiceQuestion.tsx` gerçek `<input type="radio">` kullanır, görünmez yapıp etiketi biçimlendirir. Böylece ok tuşları ve ekran okuyucu bedavaya çalışır. Yanıttan sonra gerekçeler her şıkkın altında açılır; `grid-template-rows: 0fr → 1fr` geçişi, yüksekliği bilmeden yumuşak açılma sağlar.

`OrderQuestion.tsx` sürükleme yerine sırayla seçme kullanır. Klavyeyle de çalışır, daha hızlıdır.

`RecallQuestion.tsx` önce sana cevap kurdurur, sonra beklenen noktaları gösterir. Yazdığın metin hiçbir yere gitmez.

`Explanation.tsx` açılınca odağı "Sonraki"ye verir; `preventScroll` sayfayı yerinde tutar. `role="status"` sonucu ekran okuyucuya duyurur.

`Summary.tsx` puanı kutlamaz; zorlandığın soruların açıklamasını yineler. Tur bitiminde bir kez daha görmek hatırlamayı güçlendirir.

## `styles/`

- **Fikir:** çalışma masası. Üç zemin tonu derinlik verir, gölge ve degrade yoktur. Sarı yalnızca eylemdedir, pembe yalnızca mentorun sözünde; göz onları öğrenir.
- Konu alanlarının (Kod, Mimari, Veri…) rengi vardır ama anlam hiçbir yerde yalnızca renkle verilmez.
- Renkler CSS değişkenidir. Koyu tema yalnızca değişkenleri değiştirir, tek bir kural bile tekrarlanmaz.
- "Sistem" seçiliyken `prefers-color-scheme` izlenir. Koyu renkler iki yerde yazılıdır, çünkü CSS'te "seçildiyse YA DA sistem koyuysa" tek seçiciyle yazılamaz.
- Yazı tipleri paketin içindedir, internet istemez. Gövde yazısı Atkinson Hyperlegible: benzer harfleri (I, l, 1 ve 0, O) ayırt etmek için tasarlanmıştır.
- `prefers-reduced-motion`: hareket istemeyen kullanıcıya geçiş gösterilmez.

## `App.test.tsx`

Gerçek bileşenler çalışır, yalnızca Rust taklit edilir (`mockIPC`). Test, kullanıcı gibi düğmenin **adını** arar (`getByRole("button", { name: "Eminim" })`). İç yapı değişse de davranış aynıysa test kırılmaz.
