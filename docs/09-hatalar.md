# Hatalar ve tamponlar

Bir şey ters gittiğinde ekranda üç şey yazar: ne oldu, verin ne durumda, şimdi ne yapmalı. Programların İngilizce sözü yalnızca "Teknik ayrıntı" açılınca görünür.

## Yol

1. **Rust türü seçer.** Claude Code ve Codex hata kodu vermez, bir satır yazı yazar. `crates/mentor/src/trouble.rs` o satırı tanıdığı kalıplarla karşılaştırır. Tanımazsa zorlamaz, `failed` der. Veritabanı hatalarını `crates/core/src/error.rs` ayırır.
2. **Kod arayüze gider.** `src-tauri/src/commands.rs` içindeki `Failure { code, message }`. ASP.NET Core'daki `ProblemDetails` gibi düşün: `code` makine için, `message` ayrıntı için.
3. **Arayüz metni ve düğmeyi seçer.** Metinler `src/i18n.ts` içindeki `errors`, düğmeler `src/ErrorNote.tsx`.

## Mentor hataları

| Kod | Neden | Uygulama kendisi ne yapar | Ana düğme | C# karşılığı |
|---|---|---|---|---|
| `limit` | Kullanım hakkı doldu | Hiçbir şey; yinelemek işe yaramaz | Öteki mentorla dene | `429` için Polly'de yineleme kapalı |
| `signed_out` | Oturum düştü | Hiçbir şey | Yeniden bağlan, sonra iş sürer | `401` gelince giriş sayfası |
| `model` | Program, hesabın kullanamadığı bir model seçti | Codex'in kişisel ayarı zaten okunmaz | Öteki mentorla dene | Yanlış `appsettings` değeri |
| `offline` | Bağlantı koptu ya da sunucu yoğun | 2 saniye sonra bir kez daha dener | Yeniden dene | Polly `WaitAndRetry` |
| `budget` | İş kendisine ayrılan token ya da adım sayısını aştı | Yeni istek göndermez, biten partiyi korur | Yeniden dene | `CancellationTokenSource` ile durdurma |
| `timeout` | Süre doldu | Programı durdurur | Yeniden dene | `CancellationTokenSource(timeout)` |
| `bad_output` | Yanıt istenen biçimde değil | Bir kez daha sorar | Yeniden dene | `JsonException` |
| `not_installed`, `no_mentor` | Program yok ya da giriş yapılmamış | Hiçbir şey | Mentor bağla | `Win32Exception` (program yok) |
| `sign_out_failed` | Program çıkış yapamadı | Çıkıştan sonra durum yeniden sorulur | Yeniden dene, hesap bağlı kalır | `Process.ExitCode != 0` |
| `failed` | Tanınmayan hata | Hiçbir şey | Yeniden dene | `catch (Exception)` |

Öteki mentora **kendiliğinden geçilmez**: metin başka bir şirkete gider. Düğmenin üstünde bu yazar, kararı kullanıcı verir.

## Uygulamanın kendi hataları

| Kod | Neden | Uygulama kendisi ne yapar | C# karşılığı |
|---|---|---|---|
| `db_locked` | Dosyayı başka bir program kullanıyor | 3 saniye bekler (`busy_timeout`) | `SqliteException`, kod 5 |
| `db_full` | Disk dolu | Yarım kayıt bırakmaz | `SqliteException`, kod 13 |
| `db_broken` | Dosya bozuk | Dosyayı **silmez, sıfırlamaz**; yerini yazar | `SqliteException`, kod 11 ya da 26 |
| `db_closed` | Dosya açılamadı ya da yazılamadı | Pencere yine açılır, "Yeniden dene" dosyayı baştan açar | `UnauthorizedAccessException` |
| `crashed` | Rust kodunda beklenmeyen `panic!` | `safely` yakalar, uygulama kapanmaz | Exception middleware |
| ekran açılamadı | React bileşeni çizilirken hata verdi | `src/Boundary.tsx` yakalar, menü çalışır | Blazor `<ErrorBoundary>` |
| `voice_missing`, `voice_broken` | Konuşma tanıma dosyası yok ya da özeti tutmuyor | Yazarak sürdürür, indirme düğmesini gösterir | `FileNotFoundException` |
| `voice_download` | İndirme yarıda kaldı | İnen kısmı saklar, kaldığı yerden sürer | `HttpRequestException` |
| `voice_silent` | Kayıtta konuşma yok | Motoru hiç çalıştırmaz, yeniden söylemeyi önerir | Doğrulama hatası |
| `voice_failed` | Motor çalışamadı | Yazarak sürdürür | `ExternalException` |
| `doc_*` | Belge parolalı, bozuk, taranmış, büyük | Öteki dosyalar okunmayı sürdürür | `InvalidDataException` |

## Kurallar

- **Veri kaybolmaz.** Bırakılan dosya, yazılan cevap ve egzersiz isteği hatadan sonra yerindedir.
- **Yinelenen iş çift kayıt açmaz.** Kayıt, yanıt denetimden geçtikten sonra bir kez yazılır.
- **Eksik sonuç başarı gibi gösterilmez.** "10 soru istendi, 7 tanesi denetimden geçti" yazar; mentor yerine kelime eşleşmesi kullanıldıysa o da yazar.
- **Ayrıntıda gizli bilgi olmaz.** `tidy` adresleri, e-postaları, `sk-` ile başlayanları ve 40 harften uzun kelimeleri çıkarır. Bozuk yanıtın kendisi hiç gösterilmez, çünkü içinde belgenden parça olabilir.

## Testler

- `crates/mentor/tests/mentor.rs`: her tür için sahte bir program çalışır ve kaç kez çağrıldığı sayılır.
- `crates/core/src/error.rs`: gerçek SQLite "disk dolu" yanıtı.
- `src-tauri/src/main.rs`: bozuk dosyaya dokunulmadığı.
- `src/App.test.tsx`: her kodun ekranda açıklandığı ve yazılanın silinmediği.

Yeni bir hata türü eklemek için: `Error` enum'una ekle, `code()` içinde adını ver, `src/api.ts` içindeki `ErrorCode`'a yaz. TypeScript, iki dilde de metin yazılana kadar derlemez.
