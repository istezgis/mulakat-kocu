# Masaüstü kabuğu: `src-tauri`

**Tauri ne yapar:** Pencereyi açar, içine arayüzü (HTML) yerleştirir, JavaScript ile Rust arasında köprü kurar. Electron'dan farkı: tarayıcı motorunu yanında taşımaz, işletim sistemininkini kullanır (Mac'te WebKit, Windows'ta WebView2). Kurulum dosyası bu yüzden küçüktür.

## `main.rs`

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
```

Yayın sürümünde Windows'a "ben pencereli uygulamayım" der; arkada konsol açılmaz.

```rust
pub struct AppState {
    coach: Mutex<Coach>,
    writing: AtomicBool,
    works: work::Works,
    connecting: Mutex<Option<Arc<Session>>>,
}
```

- Bütün komutların paylaştığı durum; ASP.NET Core'daki singleton servis.
- `AtomicBool`: "şu an soru yazılıyor mu?" bayrağı. Tek bir `bool` için kilit açmaya gerek yoktur.

`fn coach(&self) -> MutexGuard<'_, Coach>`: dönen değer kilidin kendisidir. Kapsamdan çıkınca kilit bırakılır; `Monitor.Exit` yazmayı unutamazsın.

`main` sırasıyla:

1. Veritabanı yolunu bul. Klasör adı görünen ad değil, değişmeyen kimliktir (`APP_ID`). Uygulamanın adı değişse de kayıtların kaybolmaz.
2. İlk argüman `mcp` ise sunucuyu çalıştır ve çık.
3. Çekirdeği aç. İlk açılışsa bilgisayarın dilini kullan.
4. Tauri'yi kur: `manage` durumu kaydeder (DI'a ekler), `invoke_handler` JavaScript'in çağırabileceği fonksiyonları listeler, `setup` arka plan işini başlatır.

`generate_context!()` `tauri.conf.json`'u derleme anında okur.

## `commands.rs`

Controller katmanı. İş kuralı yoktur, yalnızca iletir.

```rust
#[tauri::command(async)]
pub fn answer(state: State<AppState>, id: String, answer: Answer, confident: bool, exercise: Option<i64>) -> CommandResult<Feedback> {
    Ok(state.coach().answer(&id, &answer, confident, exercise, now())?)
}
```

- Parametreler JSON'dan kendiliğinden çevrilir (model binding). `State<AppState>` ise istemciden değil Tauri'den gelir (`[FromServices]`).
- `(async)`: komut arayüz iş parçacığında değil arka planda koşar. Yazmasaydık `ask_mentor` sürerken pencere donardı.
- `Ok(…?)`: `?` çekirdek hatasını `Failure`'a çevirir. Bunu `impl From<…> for Failure` sağlar.

`ask_mentor`, `read_jobs`, `create_exercise` ve `grade_case` içindeki blok önemlidir:

```rust
let (settings, question) = {
    let coach = state.coach();
    …
};  // kilit burada bırakılır
let mentor = cli::choose(&settings.mentor)?;
```

Mentor dakikalarca sürebilir. Kilit elde tutulsaydı uygulama o süre boyunca donmuş gibi olurdu. Kural: **kilitliyken yavaş iş yapma**.

### Dosya almak

`read_jobs` ve `attach_document` JSON değil ham bayt alır (`tauri::ipc::Request`). Bir PDF'i JSON sayı dizisine çevirmek onu birkaç kat büyütürdü. Dosya adı başlıkta gider; başlıklar yalnızca ASCII taşıdığı için adı arayüz kodlar, burada çözülür. Arayüzün dosya okuma izni yoktur: kullanıcı dosyayı kendisi bırakır ya da seçer.

## `work.rs`: iptal edilebilen işler

- **Ne:** Süren mentor işlerinin kaydı. "İptal" düğmesi buradan işareti kaldırır.
- `needs_mentor`: dosya indirmek ve sesi yazıya çevirmek mentoru kullanmaz; mentor hesabı değişince onlar durmaz.
- `Working` kapsamdan çıkınca `Drop` kaydı siler. C#'taki `using` + `IDisposable`.
- Aynı türde yeni iş başlarsa eskisi durdurulur. Eski iş biterken yenisinin kaydını silmesin diye `ptr_eq` ile "bu benim kaydım mı?" diye bakılır (`ReferenceEquals`).

## `background.rs`

`start_refill` açılıştan 5 saniye sonra ve her yarım saatte bir bakar. Çekirdek "sırası geldi" derse (`refill_is_due`) mentorun kalan hakkı sorulur. Haftalık hakkın %20'sinden ya da beş saatlik hakkın yarısından azı kaldıysa yazılmaz; beş saatlik hakkı bildirmeyen hesapta (Claude çoğu zaman böyle) yalnızca haftalığa bakılır, haftalık da okunamıyorsa yazılmaz (`why_wait`). İkinci konudan önce yeniden bakılır. Neden Ayarlar'da görünür. Kullanıcının kendi başlattığı iş bu eşiğe takılmaz. Bir parti iki konuya beşer sorudur.

```rust
if state.writing.swap(true, Ordering::SeqCst) {
    return;
}
```

- `swap`: `true` yaz, eskisini ver. Tek adımda olduğu için iki iş parçacığı aynı anda "boşmuş" diyemez. Önce okuyup sonra yazsaydık diyebilirdi (**race condition**).

`write_batch` üç bölümdür: kilitle ve özeti al, kilitsiz üret, kilitle ve kaydet. Konular tek tek yazılır; ikincisi hata verirse ilkinin soruları kalır. Kendiliğinden başlayan parti hata verirse ekranda uyarı açılmaz (`Stopped`).

`app.emit("writing", …)` arayüze olay gönderir. SignalR ile istemciye haber vermek gibi.

## `tauri.conf.json`

- `identifier`: işletim sisteminin tanıdığı değişmez kimlik.
- `csp`: sayfa yalnızca kendi dosyalarını yükleyebilir, internete çıkamaz. Arayüzde bir açık olsa bile dışarıya veri gönderemez.
- `media-src 'self' blob:`: görüntülü provanın kaydı bellektedir, oynatıcı onu `blob:` adresinden açar.
- `Info.plist` ve `lang/`: mikrofon ve kamera izni istenirken görünen cümle, Türkçe ve İngilizce. Yoksa macOS uygulamayı izin sormadan kapatır.
- `Entitlements.plist`: imzalı uygulamanın mikrofon ve kamera isteyebilmesi için gereken bildirim. İzni yine kullanıcı verir.
- `signingIdentity: "-"`: geçici imza. Apple Silicon imzasız programı hiç çalıştırmaz. Bu, Apple onayı **değildir**; satış için Apple Developer hesabı gerekir.

## `capabilities/default.json`

Arayüzün izin listesi. Yalnızca pencere temasını değiştirebilir ve `https://` bağlantısı açabilir. Dosya okuma izni yoktur. **Least privilege.**
