# Derleme ve yayın

## `Cargo.toml` (kök)

- `[workspace]` bir Solution'dır; `members` projeler.
- `[workspace.dependencies]` sürümleri tek yerde tutar (Directory.Packages.props gibi). Alt projeler `serde.workspace = true` yazar.
- `default-members`: düz `cargo test` masaüstü kabuğunu derlemez, hızlı kalır.
- `license-file`: kapalı lisansın standart kodu olmadığı için dosya gösterilir. `publish = false` paketin yanlışlıkla crates.io'ya gönderilmesini engeller.
- `lto = "thin"`, `strip = true`: yayın sürümü daha küçük ve hızlı.

`whisper-rs` C++ kodu derler: **CMake** ve Clang gerekir. Mac'te Clang, Xcode araçlarıyla gelir; CMake gelmez. Başka yerde kurulu bir CMake'i göstermek için `export CMAKE=/yol/cmake` yeter. `crates/voice/build.rs` Mac'te Apple derleyicisinin `clang_rt.osx` kitaplığını bağlar: macOS 13.4'yi desteklerken Metal kodu sürüm sorar, cevabı orada durur. Bu hata yalnızca `tauri build` ile çıkar. Windows ve GitHub üzerindeki derleme bu paketle henüz denenmedi.

`Cargo.lock` ve `package-lock.json` depodadır: herkes aynı sürümleri derler.

## `.github/workflows/test.yml`

Her push'ta üç iş yan yana koşar:

1. **rust**: biçim (`fmt`), statik çözümleme (`clippy`, uyarı bile hata sayılır), testler.
2. **web**: tip denetimi, derleme, arayüz testleri. `npm ci`, `npm install`'dan farklı olarak kilit dosyasını değiştirmez.
3. **licenses**: aşağıda.

- `concurrency`: yeni push gelince eski çalışma durur.
- `permissions: contents: read`: iş akışı depoya yazamaz. Ele geçirilen bir bağımlılık bile kodu değiştiremez.
- `rust-cache`: bağımlılıkları saklar, ikinci çalışma çok daha kısa sürer.

## `.github/workflows/installers.yml`

- `matrix`: aynı adımlar iki işletim sisteminde.
- `universal-apple-darwin`: tek dosya hem Apple Silicon hem Intel'de çalışır.
- Mac dakikası private depoda 10 kat sayılır; bu yüzden yalnızca `package.json` değişince ya da elle çalışır.

- `publish` işi dosyaları Releases sayfasına koyar. Yazma izni yalnızca onda vardır; derleme sırasında çalışan binlerce satır yabancı kod depoya yazamaz.

Yeni sürüm: `package.json` içindeki `version`'ı artır ve `main`'e gönder.

**Dikkat:** `package.json` içindeki *her* değişiklik bu işi tetikler. Sürüm numarası aynı kaldıysa Releases sayfasındaki eski kurulum silinir, yerine yenisi konur. Bağımlılık değişikliğini sürüm artışıyla birlikte gönder.

## `deny.toml`

Uygulama satılabilsin diye bağımlılık lisansları her push'ta denetlenir. Listede olmayan bir lisans (örneğin GPL) gelirse derleme kırmızıya döner. Tek dikkat isteyen MPL-2.0: o paketlerin **kendi dosyalarını** değiştirip dağıtırsan o dosyaların kaynağını açman gerekir. Değiştirmiyoruz.

## Satıştan önce

1. Claude ve ChatGPT aboneliğinin ücretli uygulamada kullanımı için iki firmadan yazılı onay ya da müşterinin kendi API anahtarı.
2. Apple Developer hesabıyla imza ve onay (notarization), Windows için kod imzalama sertifikası. Olmazsa kullanıcı güvenlik uyarısı görür.
3. Kullanılan açık kaynak kütüphanelerin lisans metinlerini uygulamayla birlikte vermek. MIT ve Apache bunu şart koşar; `cargo about` üretebilir.
4. "TUTOD" için marka araştırması.
