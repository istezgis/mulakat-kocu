# Kararlar ve nedenleri

Mülakatta "neden bunu seçtiniz?" sorusunun cevapları. Her birinde bedelini de söyle; seçim yaptığını gösteren odur.

| Karar | Neden | Bedeli |
|---|---|---|
| **Rust** | Tek küçük program, çöp toplayıcı yok, derleyici veri yarışını engelliyor | Öğrenmesi zor, derlemesi yavaş |
| **Tauri**, Electron değil | Tarayıcı motorunu taşımaz: küçük kurulum, az bellek | Mac ve Windows farklı motor kullanır, ikisinde de denemek gerekir |
| **SQLite**, sunucu değil | Veri kullanıcıda kalır, internetsiz çalışır, kurulum yok | Cihazlar arası eşitleme yok |
| **Çekirdek ayrı paket** | Pencere açmadan test edilir; MCP aynı kuralları kullanır | Biraz daha çok dosya |
| **Soruların bir kısmı gömülü** | İlk açılışta, mentorsuz ve internetsiz çalışır | Yeni gömülü soru için yeni sürüm gerekir |
| **CLI üzerinden mentor**, API değil | Var olan abonelik kullanılır, anahtar saklanmaz | Programın kurulu olması gerekir; satışta izin konusu var |
| **`Model` trait'i** | Sağlayıcı değişince iş mantığı değişmez | |
| **Giriş sistem tarayıcısında**, uygulamanın içinde değil | Kullanıcı gerçek adresi görür, parola bizden geçmez | Kısa süre başka pencereye geçilir |
| **Belge yerelde okunur**, sonra metni gider | Dosyanın kendisi bilgisayardan çıkmaz, mentorsuz da çalışır | Taranmış (resim) PDF okunamaz |
| **Şart ancak alıntısıyla kabul edilir** | Model ilanda olmayanı ekleyemez | Farklı kelimelerle yazılan doğru şart da elenebilir |
| **Rubrik cevaptan önce** | Puan cevaba göre uydurulamaz | Beklenmedik iyi bir çözüm eksik puan alabilir |
| **Kör sınama** | Modelin kendinden emin hatasını yakalar | İki kat kullanım |
| **"Eminim / Tahmin"** | Tutturmak ile bilmeyi ayırır | Her soruda bir karar daha |
| **Turda en çok 3 tekrar** | Biriken tekrar insanı bıktırır | Bazı sorular biraz geç gelir |
| **Kapalı lisans** | Satışı düşünülüyor | Dışarıdan katkı gelmez |

## Bir cümlelik proje tanımı

> "Rust ve Tauri ile, yerel çalışan bir öğrenme uygulaması yazdım. Aralıklı tekrar ve eminlik ölçümü kullanıyor. Soruları kullanıcının kendi Claude ya da Codex'i üretiyor; üretilen her soru, cevabı gizlenerek ikinci kez çözdürülüyor. MCP sunucusu ile sohbetten de erişiliyor."

Kendi yazmadığın bölümü "yazdım" diye anlatma; [08-alistirmalar.md](08-alistirmalar.md) içindekileri yaptıkça sahiplenebilirsin. Mülakatçı mutlaka bir satırın nedenini sorar.
