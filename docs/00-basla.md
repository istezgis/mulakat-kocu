# Buradan başla

Bu klasör, uygulamanın bütün kodunu **ne yapıyor, nasıl yapıyor, neden böyle yaptık** sırasıyla anlatır. C# bildiğini, Rust bilmediğini varsayar.

## Büyük resim

```
 React arayüzü (src/)
      │  invoke("answer", …)
      ▼
 Tauri kabuğu (src-tauri/)  ── arka planda ──►  mentor (crates/mentor)  ──►  claude / codex programı
      │                                               │
      ▼                                               ▼
 çekirdek (crates/core)  ◄─────────────────────  yeni sorular
      │
      ▼
 SQLite dosyası (coach.db)
      ▲
      │
 MCP sunucusu (crates/mcp)  ◄── Claude ya da Codex sohbeti
```

Kabuk ayrıca `crates/voice`'u çağırır: sesi bu bilgisayarda yazıya çevirir.

Oklar hep çekirdeğe bakar. Çekirdek pencereyi de yapay zekâyı da tanımaz. Clean Architecture'daki bağımlılık kuralı budur: iş kuralları dış dünyayı bilmez, dış dünya iş kurallarını bilir.

## Okuma sırası

| Sıra | Belge | Öğreneceğin şey |
|---|---|---|
| 1 | [01-cekirdek.md](01-cekirdek.md) | Rust'ın temelleri: enum, match, Result, ödünç alma, SQLite |
| 2 | [02-mentor.md](02-mentor.md) | trait, süreç çalıştırma, prompt tasarımı, LLM çıktısını denetleme |
| 3 | [03-mcp.md](03-mcp.md) | MCP sunucusu, async Rust |
| 4 | [04-kabuk.md](04-kabuk.md) | Tauri, paylaşılan durum, iş parçacıkları |
| 5 | [05-arayuz.md](05-arayuz.md) | React, TypeScript, tema, iki dil, erişilebilirlik |
| 6 | [06-derleme.md](06-derleme.md) | Cargo workspace, GitHub Actions, lisans denetimi |
| 7 | [07-kararlar.md](07-kararlar.md) | "Neden bunu seçtiniz?" sorularının cevapları |
| 8 | [08-alistirmalar.md](08-alistirmalar.md) | Kolaydan zora, koda kendin ekleyeceğin 8 parça |
| 9 | [09-hatalar.md](09-hatalar.md) | Her hatanın nedeni, uygulamanın ne yaptığı, C# karşılığı |
| 10 | [10-ses.md](10-ses.md) | Sesi bilgisayarda yazıya çevirmek, mikrofon ve kamera, büyük dosya indirmek |
| 11 | [11-egitimler.md](11-egitimler.md) | Hazır eğitimler: içerik dosyaları, sınavlar, sesli ve işaretli ders ekranı |

Bir yandan ilgili dosyayı aç. Uygulamadaki **Rust** konusu da bu koddan sorar.

## C# bilen için 10 satırlık Rust

| Rust | C# karşılığı | Fark |
|---|---|---|
| `struct` | `record` / `class` | Miras yok. Davranış `impl` bloğunda durur. |
| `enum Body { Choice { … }, Order { … } }` | Kapalı `abstract record` hiyerarşisi | Her seçenek kendi verisini taşır. |
| `match` | `switch` ifadesi | Bir seçeneği unutursan **derlenmez**. |
| `Option<T>` | `T?` | `null` yoktur; `Some` ya da `None`. |
| `Result<T, E>` | `try/catch` | Hata bir dönüş değeridir. |
| `?` | `throw` ile yukarı bırakmak | "Hata varsa hemen dön" demektir, yerini gösterir. |
| `trait` | `interface` | Var olan tiplere sonradan da uygulanabilir. |
| `&T` / `&mut T` | `in` / `ref` | Aynı anda ya çok okuyan ya tek yazan olur. |
| `Vec<T>`, `HashMap<K, V>` | `List<T>`, `Dictionary<K, V>` | |
| `#[derive(Debug, Clone)]` | Source generator | Derleyici kodu senin yerine yazar. |

Üç kural bütün kodu açıklar:

1. **Sahiplik.** Her değerin tek sahibi vardır. Sahibi kapsamdan çıkınca değer silinir. Çöp toplayıcı bu yüzden yoktur.
2. **Taşıma.** `let b = a;` değeri taşır; `a` artık kullanılamaz. Kopya istersen açıkça `a.clone()` yazarsın.
3. **Ödünç alma.** `&a` sahipliği almadan bakmaktır. Fonksiyon parametrelerinin çoğu bu yüzden `&` ile başlar.
