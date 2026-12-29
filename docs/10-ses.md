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

`speechSynthesis` cihazın kendi sesidir. Yalnızca `localService` olan sesler kullanılır; ötekiler metni internete yollar. O dilde ses yoksa uygulama bunu yazar, soru ekranda kalır.

## `camera.ts` ve `Films.tsx`: görüntü

- `MediaRecorder` cevabı mp4 olarak **belleğe** yazar. "Sakla" denmezse yeni provada ya da uygulama kapanınca silinir.
- "Sakla" `keep_recording` komutuyla `Filmler/TUTOD` klasörüne yazar, var olan dosyanın üstüne asla yazmaz. Kullanıcıdan gelen ad `safe_name` ile temizlenir; `../` ile başka klasöre çıkılamaz (**path traversal**).
- Yüz, bakış ya da duygu puanlanmaz.

## Testler

Gerçek mikrofon ve kamera hiçbir testte açılmaz. Arayüz testleri sahte aygıtla, `tests/model.rs` sahte kaynakla çalışır. Motoru kendi ses dosyanla (ham örnekler: 16 kHz, tek kanal, 16 bit) denemek için:

```sh
cargo run --release -p coach-voice --example hear -- <model.bin> tr <ses.s16>
```
