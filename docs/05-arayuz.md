# Arayüz: `src/`

React ve TypeScript. Ek bir arayüz kütüphanesi, yönlendirici ya da durum yöneticisi yok; bu boyutta bir uygulama için gerekmiyor.

## Dosyalar

| Dosya | İşi |
|---|---|
| `main.tsx` | Yazı tiplerini ve stilleri yükler, `App`'i ekrana koyar |
| `App.tsx` | Hangi ekran açık, hangi veri yüklü, hangi tur açık |
| `api.ts` | Rust ile tek temas noktası |
| `i18n.ts` | Türkçe ve İngilizce metinler |
| `load.ts` | Veri yükleme: bekliyor, geldi, hata |
| `TopBar.tsx`, `BrandMark.tsx` | Üst satır: logo, menü, mentorun durumu |
| `areas.ts`, `ui.tsx` | Konu alanları, ortak küçük parçalar |
| `fonts/` | Onest yazı tipi ve lisansı |
| `screens/` | İlk açılış, Bugün, Eğitimler ([11-egitimler.md](11-egitimler.md)), Konular, İşler, Vakalar, Prova, Skor, Ayarlar |
| `today/`, `quiz/` | Bugün'ün alt bandı; soru, açıklama, özet |
| `mentor/` | Bağlanma akışı ve penceresi |
| `rehearsal/recorder.ts`, `reading.ts`, `camera.ts` | Mikrofon, soruyu okuyan ses, kamera; anlatımı [10-ses.md](10-ses.md) |
| `jobs/`, `cases/`, `rehearsal/`, `exercise/`, `score/` | O ekranların parçaları |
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
- "Başla" düğmesi yoktur: uygulama açılınca ilk soru ekrandadır.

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

`keys.ts` klavyeyi dinler: A-D şık seçer, Enter "Eminim", T "Tahmin ediyorum". Odak bir metin kutusunda ya da başka bir düğmedeyse karışmaz.

`ChoiceQuestion.tsx` gerçek `<input type="radio">` kullanır, görünmez yapıp etiketi biçimlendirir. Böylece ok tuşları ve ekran okuyucu bedavaya çalışır. Sütun sayısı en uzun şıkka göredir: kısa şıklar dört, orta boylar iki, uzunlar tek sütun. Yanıttan sonra doğru şık ve senin seçimin renkle birlikte yazıyla da belirtilir.

`why.ts` sorunun neden geldiğini tek cümleyle söyler. Cümle yalnızca gerçek kayıttan kurulur: son yanıtın ya da konunun skoru. İkisi de yoksa bir şey yazılmaz.

`OrderQuestion.tsx` sürükleme yerine sırayla seçme kullanır. Klavyeyle de çalışır, daha hızlıdır.

`RecallQuestion.tsx` önce sana cevap kurdurur, sonra beklenen noktaları gösterir. Yazdığın metin hiçbir yere gitmez.

`Explanation.tsx` her soruda aynı sırayı izler: sonuç ve doğru cevap, öteki şıkların neden yanlış olduğu, mentorun notu, kaynak ve video, en altta düğmeler. Her bölüm tek yüzeydir. Şıklar ekrandaki harfleriyle yazılır, kullanıcının seçtiği yanlış en üstte durur. `Clamp.tsx` iki satırı aşan şıkkı kısaltır, düğmeyle açılır. Açılınca odağı "Sonraki"ye verir; `preventScroll` sayfayı yerinde tutar. `role="status"` sonucu ekran okuyucuya duyurur.

`Prose.tsx` açıklamayı ve mentorun cevabını paragraf, madde ve koda ayırır. Metin yapay zekâdan geldiği için HTML'e çevrilmez (`dangerouslySetInnerHTML` yok); içindeki etiketler yalnızca yazı olarak görünür. Razor'ın `@metin` yazınca kendiliğinden kodlaması gibi.

`Summary.tsx` puanı kutlamaz; zorlandığın soruların açıklamasını yineler. Tur bitiminde bir kez daha görmek hatırlamayı güçlendirir.

### `today/RoundEnd.tsx`

Turun sonu. 7'den kısa gelen tur yeni sorunun bittiğini gösterir: bunu söyler, "Mentora yeni soru yazdır" düğmesini öne çıkarır. "Yanlışlarımı yeniden çöz" ve "Zamanı gelen tekrarları çöz" düğmeleri burada ve Konular'da durur (`RoundLinks`).

## `styles/`

- **Fikir:** konular üç grup arasında yer değiştirir: Zayıf, Gelişiyor, Hazır. Bugün'ün alt bandı, Konular ve İşler aynı üç grubu kullanır. İlerleme çubuğu ve gün serisi yoktur; ilerleme, konunun yan gruba geçmesidir.
- Çizgi, gölge ve degrade yoktur; parçalar ton ve boşlukla ayrılır. Sarı, ana düğme ve Zayıf grubudur. Pembe yalnızca mentorun sözünde ve logodaki noktadadır.
- Anlam hiçbir yerde yalnızca renkle verilmez, yanında yazısı da vardır. Yazılar üstünde durduğu zeminde en az 4,5:1 kontrast verir.
- Renkler CSS değişkenidir. Koyu tema yalnızca değişkenleri değiştirir, tek bir kural bile tekrarlanmaz.
- "Sistem" seçiliyken `prefers-color-scheme` izlenir. Koyu renkler iki yerde yazılıdır, çünkü CSS'te "seçildiyse YA DA sistem koyuysa" tek seçiciyle yazılamaz.
- Yazı tipi Onest, kod JetBrains Mono. İkisi de paketin içindedir, internet istemez. Onest'in dosyaları ve açık lisansı (OFL) `src/fonts/` içindedir.
- `prefers-reduced-motion`: hareket istemeyen kullanıcıya geçiş gösterilmez.

## `App.test.tsx`

Gerçek bileşenler çalışır, yalnızca Rust taklit edilir (`mockIPC`). Test, kullanıcı gibi düğmenin **adını** arar (`getByRole("button", { name: "Eminim" })`). İç yapı değişse de davranış aynıysa test kırılmaz.
