# Ses ve görüntü: `crates/voice` ve `src/rehearsal`

Sesli provada akış şudur:

```
soru okunur ─► mikrofon ─► 16 kHz örnekler ─► whisper (bu bilgisayarda) ─► metin ─► kullanıcı düzeltir ─► mentor
```

Ses ve görüntü internete çıkmaz. Mentora giden tek şey kullanıcının onayladığı metindir.

## `crates/voice/src/model.rs`: büyük dosya indirmek

- **Ne:** whisper modelini indirir, doğrular, siler. `SPECS` iki boyu, adresi ve SHA-256 özetini tutar.
- `Shelf` dosyaların durduğu klasördür. `best` hazır olan en iyi modeli verir.
- `Source` bir **trait**'tir (C#'ta interface). Gerçeği `Online`; testte sahtesi verilir, test internete çıkmaz.
- Dosya 8 MB'lık parçalarla `.part` adıyla iner. İndirme kesilirse kaldığı bayttan sürer (HTTP `Range`).
- Özet tutmadan ad değişmez. Yani `.bin` adını taşıyan her dosya doğrulanmıştır. `File.Move` öncesi hash denetlemek gibi.

## `hear.rs`: sesi yazıya çevirmek

```rust
pub fn samples(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(2).map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32_768.0).collect()
}
```

- Arayüz sesi 16 bitlik tam sayılarla yollar, motor -1 ile 1 arası `f32` ister. `chunks_exact(2)` ikişer bayt gezer; LINQ'teki `Chunk(2).Select(…)`.
- `is_silent` motordan önce çalışır. Whisper sessizlikte ve uğultuda hiç söylenmemiş cümle yazar; denemede "İzlediğiniz için teşekkür ederim" yazdı. Eşik sabit değildir, kaydın kendi arka plan sesine göre belirlenir: vantilatörlü odada da çalışır.
- Başlangıç cümlesindeki "ııı", "um" gibi sesler, motor onları silmesin diyedir. Dolgu sözcük sayısı bunlardan hesaplanır.
- İptal için motora bir geri çağırma verilir; `AtomicBool` kalkınca durur. C#'taki `CancellationToken`.

## `recorder.ts`: mikrofon

- `getUserMedia` mikrofonu ister; izni işletim sistemi sorar. Mikrofon yalnızca "Cevaplamaya başla"dan "Cevabı bitir"e kadar açıktır.
- `public/listen.js` bir **AudioWorklet**'tir: ses kendi iş parçacığında toplanır, ekran takılsa da örnek kaybolmaz.
- Ekrandan çıkınca iz durdurulur (`track.stop()`), mikrofon ışığı söner. Söylenenler yine yazıya çevrilir ve taslak olur.

## `reading.ts`: soruyu okumak

Doğal ses indirildiyse o okur (aşağıda). Yoksa Mac'te okumayı Rust yapar (`crates/voice/src/speak.rs`, `AVSpeechSynthesizer`), öteki sistemlerde pencerenin `speechSynthesis`'i; ikisi de bilgisayarın kendi sesidir. Tarayıcıda yalnızca `localService` olan sesler kullanılır; ötekiler metni internete yollar. O dilde ses yoksa uygulama bunu yazar, soru ekranda kalır.

- **Hangi ses?** Ayarlar'da seçilen; seçilmediyse kurulu en doğal ses. Her ses "Sesi dinle" ile denenir, sesli okuma kapatılabilir.
- **Siri'nin sesleri listede yoktur.** macOS onları yalnızca Apple'ın kendi programlarına açar. `swift` komutuyla denerken görünmeleri yanıltır, çünkü o komutu Apple imzalar.
- Sentezleyici **ana iş parçacığında** kurulur (`on_main`, WPF'teki `Dispatcher.Invoke`). Başka yerde olay döngüsü dönmediği için konuşmadan biter.
- Sentezleyici "konuşuyorum" demeye biraz geç başlar. `Ending` bitişi ancak konuşma başladıktan sonra sayar.
- Bu bilgisayardaki sesleri duyulmayacak kadar kısık denemek için: `cargo run -p coach-voice --example voices`

## `natural.rs`: doğal ses

Supertonic 3 modeli soruyu bu bilgisayarda seslendirir. Kuruluma konmaz; kullanıcı "Doğal sesi indir"e basınca 401 MB iner.

```
cümle ─► script.rs (okunuş, temizlik) ─► süre ─► metin kodu ─► 8 adımda gürültüden sese ─► dalga ─► hoparlör
```

- **Dosyalar:** `ITEMS` 17 dosyanın adını, boyunu ve özetini tutar. Adres tek bir commit'e sabittir. Büyüklerin SHA-256'sı, küçüklerin git dosya kimliği (SHA-1) denetlenir, çünkü kaynak küçükler için yalnızca onu yayımlıyor.
- **Motor:** `ort` paketi, ONNX Runtime 1.31'in Rust bağı. C#'taki `InferenceSession` ile aynı kütüphanedir. Derlerken hazır kitaplığı `cdn.pyke.io`'dan indirir (paketi yazanların sunucusu, Microsoft'un değil); SHA-256'sı paketin içinde sabittir. Kullanım bilgisi gönderimi kapatılır.
- **Intel Mac'te yoktur**, o işlemciye hazır kitaplık çıkmıyor. Kod `cfg` ile dışarıda kalır (C#'ta `#if`), düğme görünmez, sistemin sesi okur.
- **Beklememek için:** `read` bir cümleyi çalarken sonrakini ayrı iş parçacığında üretir. Aradaki `mpsc` kanalı C#'taki `Channel<T>`'dir.
- **Bozulursa:** doğal ses okuyamazsa aynı soruyu sistemin sesi okur, "Sesi dinle" bunu söyler.
- **Bellek:** model beş dakika okumayınca bellekten bırakılır.
- **Okunuş:** İngilizce sözcük kendi yazılışıyla bırakılır; model "deadlock" sözcüğünü böyle İngilizce okur, "dedlok" yazılırsa Türkçe okur. `script.rs` içindeki sözlük yalnızca modelin yanlış okuduğu sözcükler ("recall") ve kısaltmalar ("GPU" → "ci pi yu") içindir. Cümlenin ortasında `<en>` etiketi denendi, model cümleyi bozuyor. Seçim, sesi whisper'a geri yazdırarak yapıldı; kulakla denetlenmedi.
- **Lisans:** model OpenRAIL-M ile gelir. Yasakladığı kullanımlar ve metnin aslı düğmenin üstünde durur; sesin yapay olduğu Ayarlar'da ve provada yazar. Metinler `crates/voice/licenses/` içindedir ve kurulumla birlikte gelir.
- **Testler** gerçek modeli indirmez. `tests/natural.rs` dört minik ONNX modelini bayt bayt yazar ve gerçek motorda çalıştırır: ad ve boyut yanlışını yakalar, sesin güzelliğini ölçmez.

## `camera.ts` ve `Films.tsx`: görüntü

- `MediaRecorder` cevabı mp4 olarak **belleğe** yazar. "Sakla" denmezse yeni provada ya da uygulama kapanınca silinir.
- "Sakla" `keep_recording` komutuyla `Filmler/TUTOD` klasörüne yazar, var olan dosyanın üstüne asla yazmaz. Kullanıcıdan gelen ad `safe_name` ile temizlenir; `../` ile başka klasöre çıkılamaz (**path traversal**).
- Yüz, bakış ya da duygu puanlanmaz.

## Testler

Gerçek mikrofon ve kamera hiçbir testte açılmaz. Arayüz testleri sahte aygıtla, `tests/model.rs` sahte kaynakla çalışır. Motoru kendi ses dosyanla (ham örnekler: 16 kHz, tek kanal, 16 bit) denemek için:

```sh
cargo run --release -p coach-voice --example hear -- <model.bin> tr <ses.s16>
```
