# TUTOD

Başvurduğun işlerde aranan becerilere göre kısa quizler hazırlayan masaüstü uygulaması. Her yanıttan sonra bir mentor gibi açıklar, zayıf yerini bulur, unuttuğunu tam zamanında yeniden sorar. Mac ve Windows'ta çalışır.

## Nasıl çalışır

- **7 soruluk turlar.** Tekrar zamanı gelenler, zayıf konular, yeni sorular ve geçmişten bir soru karışık gelir.
- **"Eminim" ya da "Tahmin".** Emin olup yanıldığın soru yarım gün sonra, bildiğin soru 3 gün sonra ve giderek seyrekleşerek döner.
- **Mentor.** Bilgisayarındaki Claude Code ya da Codex, günde bir kez zayıf konularından yeni soru yazar. Kendi sorusunu yanıtı görmeden çözer; tutmayan soru eklenmez.
- **Sohbetten erişim.** MCP sunucusu sayesinde Claude'a "nerede zayıfım?" diye sorabilirsin.

İlerlemen, iş listen ve özgeçmişin yalnızca senin bilgisayarında durur. Mentor soru yazarken konu puanların, başvurduğun roller ve yazdığın kısa özgeçmiş, seçtiğin yapay zekâ hizmetine gider; şirket adları gitmez. İlan ekle bölümüne yapıştırdığın metin ise olduğu gibi gider.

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
