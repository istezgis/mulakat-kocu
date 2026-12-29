# TUTOD

Başvurduğun işlerde aranan becerilere göre kısa quizler hazırlayan masaüstü uygulaması. Her yanıttan sonra bir mentor gibi açıklar, zayıf yerini bulur, unuttuğunu tam zamanında yeniden sorar. Mac ve Windows'ta çalışır.

## Nasıl çalışır

- **7 soruluk turlar.** Tekrar zamanı gelenler, zayıf konular ve yeni sorular karışık gelir. Bugün çözdüğün soru bugün geri gelmez, bir turda daha önce gördüğün en çok 2 soru olur.
- **Seviye.** Otomatik, Kolay, Orta ya da Zor. Otomatik, zayıf konuda kolay, hazır olduğun konuda zor soru getirir. Konular ekranında her konuya ayrı seviye verebilirsin. Zamanı gelen tekrarlar seviyeye bakmaz.
- **"Eminim" ya da "Tahmin ediyorum".** Emin olup yanıldığın soru en erken ertesi gün, bildiğin soru 3 gün sonra ve giderek seyrekleşerek döner.
- **Mentor.** Bilgisayarındaki Claude Code ya da Codex, yeni soru azalınca arka planda yazar: günde en çok 2 parti, araları en az 5 saat; haftalık hakkının %20'sinden ya da biliniyorsa beş saatlik hakkının yarısından azı kaldıysa hiç. Ayarlar'dan kapatılır. Kendi sorusunu yanıtı görmeden çözer; tutmayan soru eklenmez.
- **İlana göre hazırlık.** İlanı PDF, DOCX ya da metin olarak ekle. Mentor şartları dayanak cümleleriyle çıkarır; her ilana ne kadar hazır olduğunu ve en büyük açığını görürsün.
- **Egzersiz.** Bir sektör ya da konu yaz, ona göre soru hazırlansın.
- **Vakalar.** Kurgu mülakat senaryosunu yazarak çöz; önceden belirlenmiş ölçütlerle puanlanır.
- **Mülakat provası.** İlana göre hazırlanan sorular, takip soruları ve soru soru değerlendirme; Türkçe ya da İngilizce; yazarak, konuşarak ya da kendi kameran açıkken. Sesin bu bilgisayarda yazıya çevrilir. İstersen soruları okuyan daha doğal bir ses indirirsin; onu yapay zekâ üretir ve internetsiz çalışır.
- **Terminalsiz bağlanma.** Claude ya da ChatGPT hesabını uygulamadaki düğmeyle bağlarsın. Onay tarayıcında verilir; uygulama parola ve oturum bilgisi görmez.
- **Hesap ve kullanım.** Hangi hesapla bağlı olduğunu, sınırının yüzde kaçının kaldığını ve TUTOD'un kaç token harcadığını görürsün. İstersen oradan çıkış yaparsın.
- **Sohbetten erişim.** MCP sunucusunu Claude'a tanıtırsan sohbette "nerede zayıfım?" diye sorabilirsin. Şimdilik elle kurulur: [docs/03-mcp.md](docs/03-mcp.md).

İlerlemen, iş listen, belgelerin ve özgeçmişin senin bilgisayarında durur. Mentor soru yazarken konu puanların, başvurduğun roller ve yazdığın kısa özgeçmiş, seçtiğin yapay zekâ hizmetine gider; iş listendeki şirket adları gitmez. Eklediğin belgelerin ve yapıştırdığın ilanların metni ise, içinde şirket adı olsa da, mentor onları okurken ve soru ya da vaka yazarken gider. Vaka cevapların puanlanırken, prova cevapların takip sorusu ve değerlendirme için gider. Sesli ve görüntülü provada ses ile görüntü bu bilgisayardan çıkmaz; mentora yalnızca düzelttiğin metin gider. Mentor bağlı değilse hiçbiri gitmez.

## Geliştirme

Gerekenler: [Rust](https://rustup.rs), [Node.js 22](https://nodejs.org) ve [Tauri'nin sistem gereksinimleri](https://v2.tauri.app/start/prerequisites/).

```sh
npm install
npm run tauri dev      # uygulamayı aç; kod değişince yenilenir
cargo test             # çekirdek, mentor ve MCP testleri
npm test               # arayüz testleri
npm run tauri build    # bu bilgisayar için kurulum dosyası üret
```

Mac ve Windows kurulumlarını GitHub Actions üretir: `package.json` içindeki `version` artıp `main`'e gönderilince çalışır, dosyalar Releases sayfasına düşer.

## Kodu anlamak

[docs/00-basla.md](docs/00-basla.md) dosyasından başla. Her dosya satır satır, C# karşılıklarıyla anlatılır.

## Lisans

Tüm hakları saklıdır. Bkz. [LICENSE](LICENSE).
