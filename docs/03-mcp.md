# MCP sunucusu: `crates/mcp`

**Ne:** Claude ya da Codex ile sohbet ederken "nerede zayıfım, bana SQL sor" diyebilmen için bir köprü.

**MCP nedir:** Yapay zekâ uygulamalarının dış araçları çağırmak için kullandığı açık protokol. USB gibi düşün: aracı bir kez yazarsın, protokolü bilen her uygulama kullanır.

## Nasıl başlıyor

Ayrı bir program yok. Aynı uygulama `mcp` argümanıyla açılınca pencere yerine sunucu çalışır (`src-tauri/src/main.rs`). Böylece kullanıcı ikinci bir şey kurmaz.

Claude programı kendisi başlatır ve **stdin/stdout** üzerinden JSON satırlarıyla konuşur. Ağ kapısı açılmaz. Bu yüzden bu pakette `println!` kullanılamaz: ekrana yazılan her satır protokolü bozar.

## `lib.rs`

```rust
pub struct CoachServer { coach: Mutex<Coach> }
```

- **Neden `Mutex`:** Araçlar aynı anda çağrılabilir ama `Coach` metotları `&mut self` ister. Mutex sıraya sokar. C#'taki `lock`tan farkı, veriyi **içine alması**: kilidi almadan `Coach`'a ulaşmanın yolu yoktur, unutmak derlenmez.

```rust
#[derive(Debug, Deserialize, JsonSchema)]
pub struct NewQuestion {
    /// Topic id, exactly as returned by get_overview.
    topic: String,
```

- `JsonSchema` struct'tan araç şemasını üretir. `///` açıklamaları şemaya geçer: **bu açıklamaları insan değil model okur**. İyi yazılmış açıklama, iyi metot adından önemlidir.

```rust
#[tool(description = "Read the learner's interview preparation status: …")]
fn get_overview(&self) -> Result<String, String> {
    self.with_coach(|coach| to_json(&coach.overview(now()).map_err(text)?))
}
```

- `#[tool]` metodu araç olarak kaydeder.
- `Err(String)` modele hata metni olarak döner. Model "bilinmeyen konu: cobol" yazısını görüp düzeltip yeniden dener. Protokol hatası fırlatsak bunu yapamazdı.

`with_coach(|coach| …)`: kilidi al, işi yap, bırak. `impl FnOnce(&mut Coach) -> T` "bir kez çağrılacak herhangi bir lambda" demektir. `unwrap_or_else(PoisonError::into_inner)`: kilidi tutan iş çökmüşse bile kilidi kullanmaya devam et.

**Neden yalnızca 3 araç:** Her araç açıklaması modelin bağlamında yer kaplar ve seçim hatası ihtimalini artırır. Az ve net araç, çok araçtan iyi çalışır.

Kimlik nanosaniyeyle üretilir (`mcp-…`); art arda eklenen iki soru çakışmaz.

Soru ekleyen araç, var olan bir sorunun neredeyse aynısını kabul etmez ve nedenini söyler; bağlanan yapay zekâ başka bir durum yazabilsin diye.

## `serve`

```rust
tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(async { … })
```

- C#'ta `Task`'ları çalıştıran thread pool hazır gelir. Rust'ta async çalışma ortamını sen seçersin; burada `tokio`. Tek istemci olduğu için tek iş parçacığı yeter.
- `.await` sona yazılır: `server.serve(stdio()).await?`. Böylece `?` ile zincirlenir.
- `Box<dyn std::error::Error>`: "herhangi bir hata". Birkaç farklı kütüphanenin hatası aynı fonksiyondan çıktığında kullanılır.

## Test

`tests/protocol.rs` bellekte bir boru (`tokio::io::duplex`) açar ve sunucuyla gerçek bir istemci gibi JSON satırlarıyla konuşur: el sıkış, araçları listele, hatalı soru gönder, doğru soru gönder, sonucu gör.

## Bağlamak

Bu bölüm geliştirici içindir; uygulamanın ekranlarında terminal komutu gösterilmez. Uygulamanın programını `mcp` argümanıyla tanıt:

```sh
claude mcp add tutod -- "/Applications/TUTOD.app/Contents/MacOS/<program adı>" mcp
```
