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
| **Her işe ayrı model ve token sınırı** | Basit iş pahalı modelle yapılmaz, kontrolden çıkan iş durur | Codex model adları eskiyebilir; o zaman program kendisi seçer |
| **"Eminim / Tahmin"** | Tutturmak ile bilmeyi ayırır | Her soruda bir karar daha |
| **Turda en çok 2 birebir tekrar**, aynı gün hiç | Aynı soruyu görmek bıktırır, cevabı değil soruyu ezberletir | Bazı tekrarlar birkaç gün gecikir; kullanıcı isterse hepsini kendisi açar |
| **Tekrar kavrama bağlı**, soruya değil | Fikri yeni bir durumda hatırlamak ezberden güçlüdür | Her soruya etiket gerekir |
| **Yeni soru bitince tur kısa kalır** | Sessizce tekrar etmek, uygulama bozukmuş gibi görünür | Bazı turlar 7 sorudan az |
| **Arka planda günde en çok 2 parti** | Kullanım hakkı habersiz tükenmez | Çok çalışan, düğmeyle ek parti ister |
| **Prova puanı ayrı durur**, skora katılmaz | Az soruya ve mentorun yorumuna dayanır | Bakılacak iki sayı var |
| **Konuşma bilgisayarda yazıya çevrilir**, buluta gitmez | Ses kişisel veridir; internetsiz çalışır, ücreti yok | 547 MB dosya iner, derleme CMake ister |
| **Görüntü değerlendirilmez** | Yüzden duygu ya da özgüven okumak güvenilir değil, ayrımcılık riski taşır | Kendini izleyip kararı kullanıcı verir |
| **Kayıt bellekte durur**, istenirse yazılır | Unutulan video diskte kalmaz | Uygulama kapanınca saklanmayan kayıt gider |
| **Eğitimler hazır gelir**, anlık yazılmaz | Her ders denetlenmiş, internetsiz ve ücretsiz açılır | Alan değişince içerik yeni sürümle güncellenir, şimdilik yalnızca Türkçe |
| **Derste ekranda tek cümle durur** | Göz şemada kalır, okumak yormaz | Bütün anlatım bir bakışta görünmez |
| **Kapalı lisans** | Satışı düşünülüyor | Dışarıdan katkı gelmez |

## Bir cümlelik proje tanımı

> "Rust ve Tauri ile, yerel çalışan bir öğrenme uygulaması yazdım. Aralıklı tekrar ve eminlik ölçümü kullanıyor. Soruları kullanıcının kendi Claude ya da Codex'i üretiyor; üretilen her soru, cevabı gizlenerek ikinci kez çözdürülüyor. MCP sunucusu ile sohbetten de erişiliyor."

Kendi yazmadığın bölümü "yazdım" diye anlatma; [08-alistirmalar.md](08-alistirmalar.md) içindekileri yaptıkça sahiplenebilirsin. Mülakatçı mutlaka bir satırın nedenini sorar.
