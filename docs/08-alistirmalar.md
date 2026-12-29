# Alıştırmalar

Kolaydan zora. Her birini ayrı dalda yap: `git switch -c alistirma-1`. Takılırsan derleyicinin mesajını sonuna kadar oku; Rust derleyicisi çoğu zaman çözümü de yazar.

1. **Soru ekle.** `content/tr/sql.json` ve `content/en/sql.json` dosyalarına aynı kimlikle birer soru yaz, `cargo test` çalıştır. `both_languages_have_the_same_questions` 127 beklediği için kırılacak; sayıyı düzelt. *(içerik modeli, testler)*
2. **Eşiği değiştir.** `grading.rs`'te %70'i %80 yap. Hangi test kırıldı, hangisi kırılmalıydı? Eksik testi yaz. *(sınır değer testi)*
3. **Yeni sonuç türü.** `Outcome`'a `Skipped` ekle ve yalnızca derleyicinin gösterdiği yerleri düzelt. Kaç yer çıktı? *(match'in kapsayıcılığı)*
4. **Ayar ekle.** Turdaki soru sayısı ayarlanabilsin. Yol: `Settings` → `store` → `plan` → `api.ts` → `Settings.tsx`. *(uçtan uca değişiklik)*
5. **MCP aracı ekle.** `get_traps`: emin olup yanılınan soruları döndürsün. Protokol testine ekle. *(MCP)*
6. **Yeni konu.** Örneğin Go. İki JSON dosyası ve `topic_files!` listesine bir satır. *(makro)*
7. **Dışa aktar.** İlerlemeyi JSON olarak indir. *(serde, Tauri izinleri)*
8. **Yeni mentor.** API anahtarıyla çalışan üçüncü bir `Model` yaz. Anahtarı düz metin saklama; işletim sisteminin anahtar kasasını kullan (`keyring` paketi). *(trait, güvenlik)*

Bitirdiğin her alıştırma, CV'deki "Rust" satırının arkasını doldurur.
