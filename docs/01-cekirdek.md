# Çekirdek: `crates/core`

Uygulamanın beyni. Pencere, ağ ve yapay zekâ burada yoktur; o yüzden bütün kuralları milisaniyeler içinde test edilir.

Sıra: `model` → `error` → `content` → `grading` → `schedule` → `mastery` → `session` → `store` → `view` → `lib`.

---

## `model.rs`: veri tipleri

**Ne:** Sorunun, yanıtın ve sonucun biçimi. Davranış neredeyse yok.

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Topic {
    pub id: String,
    pub name: String,
}
```

- `#[derive(...)]` derleyiciye "bu yetenekleri sen yaz" der. `Debug` ekrana basılabilir yapar, `Clone` kopyalanabilir, `PartialEq` `==` ile karşılaştırılabilir. `Serialize` ve `Deserialize` JSON'a gidiş dönüştür (System.Text.Json source generator gibi).
- `pub` olmayan her şey özeldir. C#'taki `private` varsayılanıyla aynı fikir, ama birim sınıf değil modüldür.

```rust
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
```

- `Option<String>`: kod örneği olabilir de olmayabilir de. Kullanmadan önce kontrol etmeye derleyici zorlar; NullReferenceException diye bir şey kalmaz.
- `default`: JSON'da alan yoksa hata verme, `None` kabul et. `skip_serializing_if`: `None` ise JSON'a hiç yazma.

```rust
    #[serde(flatten)]
    pub body: Body,
```

- `flatten`: `body` diye iç içe nesne açma, alanları sorunun kendisine yay. JSON'da `"kind": "choice", "answer": …` sorunun içinde durur. Soru dosyaları böylece elle yazılabilir kalır.

```rust
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Body {
    Choice { answer: String, wrong: Vec<WrongOption> },
    Order { steps: Vec<String> },
    Recall { points: Vec<String> },
}
```

- **Ne:** Üç soru türü. Her birinin verisi farklı.
- **Neden enum:** C#'ta `Question` içinde `Answer`, `Steps`, `Points` alanlarının hepsini nullable tutmak zorunda kalırdın ve "sıralama sorusunun `Answer` alanı doluysa ne olacak?" gibi anlamsız durumlar doğardı. Burada geçersiz durum **yazılamaz**.
- `tag = "kind"`: hangi seçenek olduğu JSON'daki `kind` alanından anlaşılır.

`Answer` aynı fikrin kullanıcı tarafıdır. `Recall { covered: usize }` yalnızca sayı taşır; yazdığın metin çekirdeğe bile gelmez.

```rust
pub enum Outcome { Solid, Lucky, Wrong, Overconfident }
```

**Uygulamanın en önemli kararı bu dört kelimedir.** Doğru/yanlış yerine "emin miydin?" de sorulur:

| | Emindi | Tahmin etti |
|---|---|---|
| **Doğru** | `Solid`: biliyor | `Lucky`: tutturdu |
| **Yanlış** | `Overconfident`: en tehlikelisi | `Wrong`: bilmediğini biliyor |

Mülakatta seni yakan şey bilmediğin değil, bildiğini sandığındır.

```rust
impl Outcome {
    pub fn is_correct(self) -> bool {
        matches!(self, Outcome::Solid | Outcome::Lucky)
    }
```

- `impl`: metotlar veriden ayrı blokta yazılır.
- `self` burada `&self` değil. `Outcome` `Copy` olduğu için (küçük, sayı gibi) kopyalanarak geçer.
- `matches!` bir makrodur (ünlem işareti makro demektir): "bu kalıba uyuyor mu?" sorusunun `bool` hâli.

`as_str` ve `parse` veritabanına metin yazıp okumak içindir. `parse`, dört seçeneği dizi olarak gezip `as_str`'i eşit olanı bulur; böylece metinler tek yerde yazılıdır, ikisi birbirinden kopamaz.

---

## `error.rs`: hatalar

```rust
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Veritabanı hatası: {0}")]
    Database(#[from] rusqlite::Error),
```

- **Ne:** Çekirdekten çıkabilecek beş hatanın listesi. Exception yoktur; çağıran bütün olasılıkları tipte görür.
- `#[error("…")]`: `ToString()` metni. `{0}` içteki hatadır.
- `#[from]`: "rusqlite hatasını bu türe çevirmeyi biliyorum" der. Bu sayede `?` işareti dönüşümü kendisi yapar.

```rust
pub type Result<T> = std::result::Result<T, Error>;
```

- Takma ad. Her imzada `Error` yazmamak için.

---

## `content.rs`: soru bankası

**Ne:** 36 JSON dosyasını (18 konu × 2 dil) programın içine gömer, açılışta okur ve denetler.

```rust
macro_rules! topic_files {
    ($($name:literal),* $(,)?) => {
        &[$((
            include_str!(concat!("../content/tr/", $name, ".json")),
            include_str!(concat!("../content/en/", $name, ".json")),
        )),*]
    };
}
```

- **Ne:** `topic_files!["csharp", "sql"]` yazınca iki dilin dosyalarını okuyan listeyi üretir.
- **Nasıl:** `$( … ),*` "virgülle ayrılmış kaç tane varsa" demektir. Solda yakaladığı her adı sağdaki kalıba koyar.
- **Neden:** `include_str!` dosya adını derleme anında ister, döngüyle verilemez. Makro olmasa 36 satırı elle yazacaktık. Dosyalar programın içinde olduğu için kurulumda kaybolacak klasör yoktur.

```rust
pub struct Bank {
    pub topics: Vec<Topic>,
    pub questions: Vec<Question>,
    videos: HashMap<String, Vec<Video>>,
}
```

- `videos` `pub` değil; dışarıdan yalnızca `videos()` metoduyla okunur.

```rust
let mut bank = Bank { videos: serde_json::from_str(VIDEOS)?, ..Bank::default() };
```

- `mut`: Rust'ta değişkenler varsayılan olarak değişmezdir. Değişecekse söylersin.
- `..Bank::default()`: kalan alanları varsayılanla doldur. C#'taki `with` ifadesine benzer.
- `?`: JSON bozuksa fonksiyondan hemen hatayla çık.

```rust
pub fn question(&self, id: &str) -> Option<&Question>
```

- `&str`: ödünç alınmış metin. Çağıran kopya vermek zorunda kalmaz.
- `Option<&Question>`: "varsa, bankadaki sorunun kendisine bir bakış". Kopya yoktur. Derleyici, sen bu bakışı tutarken bankanın değişmesine izin vermez.

```rust
self.topics.iter().find(|topic| topic.id == id).map_or(id, |topic| &topic.name)
```

- `iter()` LINQ gibidir ve tembeldir. `|topic| …` lambdadır.
- `map_or(id, …)`: bulunduysa adını, bulunmadıysa kimliğin kendisini ver.
- İmzadaki `<'a>`, "dönen metin hem bankadan hem de `id`'den gelebilir, ikisi de o kadar yaşamalı" demektir.

`validate` her sorunun geçtiği kapıdır: kimlik tekil mi, konu var mı, her yanlış şıkkın gerekçesi var mı, aynı şık iki kez yazılmış mı. **Neden önemli:** Bu denetimden yalnızca bizim yazdıklarımız değil, yapay zekânın ürettikleri de geçer. Güvenilmeyen girdi tek kapıdan girer.

```rust
if !wrong.iter().all(|option| seen.insert(&option.t)) {
```

- `HashSet::insert`, öğe zaten varsa `false` döner. `all` ilk `false`'ta durur. Tekrarı tek satırda yakalar.

---

## `grading.rs`: değerlendirme

```rust
match (&question.body, answer) {
    (Body::Choice { answer: correct, .. }, Answer::Choice { text }) => …
    …
    _ => Err(Error::AnswerMismatch),
}
```

- **Ne:** Soru türü ile yanıt türünü birlikte eşler.
- **Nasıl:** İki değer tuple yapılır, `match` ikisine aynı anda bakar. `answer: correct` alanı yeniden adlandırır, `..` kalan alanları umursamaz.
- `_`: sıralama sorusuna şık yanıtı gelirse. Olmaması gerekir ama arayüzden gelene güvenilmez.

Açık uçlu soruda beklenen noktaların en az %70'ini söylediysen `Solid`, en az %40'ını söylediysen `Lucky` sayılır. `*covered as f64`: `*` ödünç alınanın değerine iner, `as` sayı türünü çevirir. Rust `int`'i kendiliğinden `double`'a çevirmez.

`from_correctness` yukarıdaki dört kutulu tablonun birebir kodudur.

---

## `schedule.rs`: ne zaman yeniden sorulacak

**Ne:** Aralıklı tekrar. Unutmaya yakınken hatırlamak hafızayı en çok güçlendirir; o anı tahmin etmeye çalışırız.

```rust
pub struct Card { pub interval: f64, pub ease: f64, pub due: i64, pub streak: u32 }
```

- `interval`: kaç gün sonra. `ease`: aralığın büyüme çarpanı; sana kolay gelen soruda yüksek. `due`: Unix saniyesi. `streak`: üst üste kaç kez sağlam bilindi.

```rust
let (interval, ease, streak) = match outcome {
    Outcome::Solid if streak == 0 => (FIRST_INTERVAL, ease, 1),
    Outcome::Solid => (interval * ease, ease + 0.05, streak + 1),
    Outcome::Lucky => (1.0, ease, 0),
    Outcome::Wrong => (1.0, ease - 0.15, 0),
    Outcome::Overconfident => (0.5, ease - 0.25, 0),
};
```

- `if streak == 0` bir **guard**'dır: kalıp uysa bile koşul da sağlanmalı.
- `_` kolu bilerek yok. Yarın `Outcome`'a yeni seçenek eklersen derleyici seni buraya getirir.
- **Örnek:** İlk kez bildin: 3 gün. Yine bildin: 3 × 2,3 = 6,9 gün. Yine: 6,9 × 2,35 ≈ 16 gün. Sonra emin olup yanıldın: yarım gün.
- `let (interval, …)` aynı adı ikinci kez tanımlar (**shadowing**). Eski değer artık gerekmediği için yeni ad uydurmaktan iyidir.
- `clamp(1.3, 2.8)`: çarpan bu aralıkta kalsın. Yoksa zor bir soru sonsuza dek her gün gelirdi.

---

## `mastery.rs`: konuya ne kadar hâkimsin

**Ne:** Son yanıtlardan 0 ile 1 arası puan. `MIN_ANSWERS` (4) altındaysa `None`: "bilmiyorum" demek, yanlış hüküm vermekten iyidir.

**Nasıl:** Son 12 yanıt alınır. En yenisinin ağırlığı 1'dir, geriye gittikçe her adımda 0,85 ile çarpılır. Böylece geçen hafta öğrendiğin şey, geçen ayki hatanı gölgeler. `Overconfident` eksi puandır (-0,25), bu yüzden sonuç `clamp` ile 0'ın altına düşmez.

**Durum:** `State::of(puan)` konuyu üç gruptan birine koyar: %50'nin altı Zayıf, %50-69 Gelişiyor, %70 ve üstü Hazır. Puan yoksa Ölçülmedi. Sınırlar yalnızca bu dosyadadır; arayüz sayıyı bilmez, `state` alanını okur. Yüzde önce yuvarlanır, sonra karşılaştırılır: 0,496 ekranda "%50" yazar, o yüzden Gelişiyor sayılır.

---

## `level.rs`: soru seviyesi

**Ne:** `Level` bir sorunun zorluğudur (Kolay, Orta, Zor). `LevelChoice` kullanıcının seçimidir; bunlara ek olarak `Auto` (Otomatik) vardır.

**Tanımlar:** Kolay tek ve açık bir fikirdir. Orta, çalışan bir geliştiricinin karşılaştığı gerçek bir tercihtir. Zor, birbirini etkileyen birkaç kısıt ya da fark edilmesi güç bir hatadır.

**Nasıl:** `resolve(state)` seçimi seviyeye çevirir. `Auto` için: Zayıf → Kolay, Gelişiyor ve Ölçülmedi → Orta, Hazır → Zor.

**Hazır soruların etiketi** `content/levels.json` içindedir, soru dosyalarında değil. İki dil aynı listeyi okur, bu yüzden Türkçe ve İngilizce soru farklı seviyede olamaz. Test, 108 sorunun her birinin tam bir kez geçtiğini denetler. Python, liderlik, ajanlar ve Rust konularında zor hazır soru yoktur.

**Eski mentor soruları** seviyesizdir (`None`), ekranda "seviyesi belirsiz" yazar. Tahminle etiketlenmez, silinmez.

**Nerede saklanır:** `settings` tablosunda. Genel seçim `level`, konuya özel seçim `level:<konu>` anahtarındadır. Satır yoksa konu genel seçimi izler, bu yüzden tablo değişikliği gerekmedi.

---

## `session.rs`: yedi soruyu seçmek

**Ne:** Bir turda hangi soruların, hangi sırayla geleceği.

```rust
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum Scope { Daily, Weak, Topics { ids: Vec<String> } }
```

- Arayüz `{ mode: "topics", ids: ["sql"] }` gönderir, serde bunu enum'a çevirir.

```rust
pub struct Input<'a> {
    pub questions: &'a [Question],
```

- **`'a` ne:** Yaşam süresi. "Bu struct ödünç aldığı verilerden uzun yaşayamaz." Struct referans tutuyorsa derleyici bunu bilmek ister. Çalışırken hiçbir maliyeti yoktur.
- `&[Question]`: dilim; `ReadOnlySpan<Question>` gibi.

`plan` fonksiyonu dört aday listesi kurar:

1. **due**: vakti gelmiş, en çok geciken önce.
2. **weak**: zayıf konulardan. Sıralama anahtarı `(daha önce görüldü mü, seviyeye uzaklık, puan)` üçlüsüdür; `false < true` olduğu için görülmemişler öne geçer.
3. **fresh**: hiç görülmemiş, istenen seviyeye en yakın olan önce. `spread_over_topics` her konudan birer tane, sonra ikinciler diye yayar; eşitlikte işlerinin çok istediği konu öne geçer.
4. **past**: vakti gelmemiş ama görülmüş.

Seviye yalnızca **weak** ve **fresh** listelerini etkiler. Vakti gelen soru, seviyesi ne olursa olsun gelir; gelmeseydi unutulurdu. İstenen seviyede soru kalmadıysa en yakını gelir ve `Planned::wanted` dolar; ekran bunu söyler, mentor bağlıysa o seviyede soru yazdırmayı önerir.

```rust
pool.shuffle(rng);
```

Önce karıştır, sonra sırala. Rust'ın `sort`'u kararlıdır (eşitlerin sırasını bozmaz), o yüzden eşit öncelikliler her turda farklı gelir.

```rust
picker.take(&due, MAX_DUE, Reason::Due);
picker.take(&weak, MAX_WEAK, Reason::Weak);
if picker.count(Reason::Due) == 0 {
    picker.take(&past, 1, Reason::Past);
}
picker.take(&fresh, SESSION_SIZE, Reason::New);
```

- **Neden sınır var:** 40 sorunun vakti geldiyse bile bir turda en çok 3 tanesi gelir. Tekrar yığını, bu tür uygulamaların bırakılma sebebidir. Yeni soru bitmişse kalan yerler yine tekrarla dolar.
- `Picker` aynı soruyu iki kez almaz ve 7'de durur.

`interleave` açgözlü bir yerleştirmedir: her adımda, bir öncekiyle konusu ve türü en az çakışan soruyu seçer. `cost` bir `(bool, bool)` döndürür; tuple karşılaştırması konu çakışmasını tür çakışmasından önemli sayar. Karışık çalışmak (interleaving) zor hissettirir ama kalıcılığı artırır.

---

## `store.rs`: SQLite

**Ne:** Kayıtlar. Beş tablo: `attempts` (her yanıt), `cards` (tekrar planı), `custom_questions`, `jobs`, `settings`.

```rust
db.pragma_update(None, "journal_mode", "WAL")?;
db.busy_timeout(Duration::from_secs(3))?;
```

- **Neden:** Uygulama açıkken MCP sunucusu da aynı dosyayı kullanabilir. WAL, biri yazarken diğerinin okumasına izin verir. `busy_timeout` iki yazan çakışırsa hemen hata vermek yerine 3 saniye bekletir.

`CREATE TABLE IF NOT EXISTS`: ilk açılışta kurar, sonrakilerde dokunmaz.

```rust
pub fn record(&mut self, attempt: &Attempt, card: Card, now: i64) -> Result<()> {
    let tx = self.db.transaction()?;
    tx.execute("INSERT INTO attempts …", params![…])?;
    tx.execute("INSERT INTO cards … ON CONFLICT (question_id) DO UPDATE …", params![…])?;
    tx.commit()?;
    Ok(())
}
```

- **Neden transaction:** Yanıt kaydedilip kart kaydedilemezse soru yanlış zamanda gelir. İkisi ya birlikte olur ya hiç.
- **Rollback nerede:** `commit`'e varmadan `?` ile çıkılırsa `tx` kapsamdan çıkar ve silinirken geri alır. `using` ile aynı fikir, ama unutulamaz.
- `&mut self`: transaction açmak bağlantıyı değiştirir. Aynı anda ikinci bir transaction açmayı derleyici engeller.
- `?1, ?2`: parametre. Metin birleştirme yok, SQL injection yok.

`attempts()` okurken `Outcome::parse` tanımadığı metni atlar (`filter_map`): ileride silinen bir sonuç türü eski kayıtları okunmaz hâle getirmesin.

`remove_custom_question` yalnızca `custom_questions` tablosunda olan soruyu siler ve kartını, yanıtlarını da götürür. Hatalı bir soru puanını bozmuş olmasın.

`read_json<T>` geneldir: `DeserializeOwned`, "JSON'dan kendi başına var olabilen bir T üretilebilsin" kısıtıdır. C#'taki `where T : …`.

---

## `view.rs`: dışarıya gösterilen biçim

DTO katmanı. **Neden ayrı:** `Question` doğru cevabı içerir. Arayüze `QuestionView` gider ve şıklar karışık, doğrusu işaretsizdir. Doğru cevap ancak yanıtladıktan sonra `Feedback` ile gelir.

- `while options == *steps { options.shuffle(rng); }`: karışım tesadüfen doğru sıraya gelirse yeniden karıştır.
- `Feedback::new` video kararını verir: sorunun kendi videosu varsa o, yoksa yalnızca zorlandığın soruda konu videoları. Bildiğin soruda video önermek oyalamaktır.
- `risk_order` bir `(grup, değer)` çifti döndürür: zayıflar 0, ölçülmemişler 1, güçlüler 2. Ölçülmemişlerde değer `-(iş sayısı)`; eksi olduğu için çok istenen öne geçer.
- `pub(crate)`: yalnızca bu paket görür. C#'taki `internal`.
- `BriefTopic` ve `Brief` mentora gidenlerdir. Şirket adı alanı yoktur; olmayan alan yanlışlıkla gönderilemez.

---

## `documents.rs`: belgeden metin

- **Ne:** PDF, DOCX, TXT ve MD dosyasından düz metin çıkarır. Her şey bu bilgisayarda olur.
- **Nasıl:** DOCX bir zip'tir; içindeki `word/document.xml` okunur, `<w:t>` etiketlerinin içi alınır. PDF için `pdf-extract` kütüphanesi kullanılır.
- **Neden bu kadar denetim var:** belge dışarıdan gelir.
  - `catch_unwind`: kütüphane panik yaparsa yalnızca bu okuma başarısız olur. C#'ta dış kütüphaneyi `try/catch` ile sarmak gibi.
  - `endless`: kendini çağıran bir PDF yığını taşırır. Yığın taşması yakalanamaz (`StackOverflowException` gibi), bu yüzden okumadan önce bakılır.
  - `spell_out_widths`: PDF'te boşluk çoğu zaman yazılmaz, harflerin arasındaki açıklıktan anlaşılır. Kütüphane bazı PDF'lerin harf genişliklerini yanlış okuyup "Fındıklı"yı "Fın dıklı" yapıyordu; genişlikler okumadan önce düzeltilir.
  - `MAX_BYTES`, `MAX_XML`: 20 MB'lık küçük görünen bir zip açılınca gigabaytlara çıkabilir (**zip bombası**).
- `Problem` enum'u her sorunu ayrı tutar: parolalı, bozuk, taranmış, çok büyük, desteklenmiyor. Ekran her birine ayrı çözüm yazar.

## `keywords.rs`: mentorsuz konu bulma

Metinde "PostgreSQL", "Kafka" gibi kelimeleri arayıp 18 konuya eşler. Tam kelime aranır: "Java", "JavaScript" içinde sayılmaz. Ekranda "kelime eşleşmesiyle bulundu" yazar, çünkü bu bir tahmindir.

## `requirements.rs`: uydurma şarta karşı

```rust
!texts.iter().any(|text| has_words(text, quote))
```

- **Ne:** Mentorun çıkardığı her şartın dayanak cümlesini belgede arar. Bulamazsa şartı atar.
- **Neden:** Dil modeli ilanda olmayan bir şartı kendinden emin biçimde yazabilir. İsteme "uydurma" yazmak yetmez, kod denetlemelidir.
- Yıl da denetlenir: "3 yıl" diyorsa cümlede 3 geçmelidir.

## `readiness.rs`: ilana göre skor

1. Teknik şartın skoru: quiz %70, vaka %30. Quizin cevabı kesindir, vaka puanı yorum içerir.
2. İşin skoru: ağırlıklı ortalama. Zorunlu şart 3, tercih 1 ağırlığındadır.
3. Aynı konu üç cümlede geçse de bir kez sayılır; yoksa ilanın yazım biçimi skoru değiştirirdi.
4. Ölçülmemiş şart sıfır sayılmaz. Oranı ayrıca yazılır (`unmeasured`).
5. Dil, diploma, deneyim yılı skora girmez; kullanıcı kendisi işaretler.

Bu sayı "işe alınma ihtimali" değildir ve ekranda öyle sunulmaz.

## `score.rs` ve `cases.rs`

- `score.rs`: konu tablosu. Yeterli yanıt yoksa `None` döner, ekranda "ölçülmedi" yazar. `Option<f64>`, C#'taki `double?`.
- `cases.rs`: dört hazır vaka ve kendini puanlama. Hazır vakalar `content/cases/` içindeki JSON'dan derleme anında programa gömülür.

## Yeni tablolar

`documents`, `topics`, `exercises`, `exercise_answers`, `requirements`, `cases`, `case_results`. Hepsi `CREATE TABLE IF NOT EXISTS` ile eklenir; var olan tablo değişmez. `tests/migration.rs` eski bir veritabanı kurup hiçbir satırın kaybolmadığını kanıtlar.

---

## `lib.rs`: tek kapı, `Coach`

**Ne:** Yukarıdakileri birleştirir. Dışarısı (kabuk, MCP) yalnızca bunu kullanır. Facade kalıbı.

```rust
pub fn answer(&mut self, question_id: &str, answer: &Answer, confident: bool, now: i64) -> Result<Feedback> {
    let question = self.bank.question(question_id).ok_or_else(|| Error::UnknownQuestion(…))?;
    let outcome = grading::grade(question, answer, confident)?;
    let card = schedule::next(self.store.cards()?.get(question_id).copied(), outcome, now);
    let feedback = Feedback::new(question, outcome, card.interval, self.bank.videos(&question.topic));
    let attempt = Attempt { … };
    self.store.record(&attempt, card, now)?;
    Ok(feedback)
}
```

Satır satır:

1. Soruyu bul. `ok_or_else`, `Option`'ı `Result`'a çevirir; `?` yoksa hatayla çıkar.
2. Değerlendir.
3. Eski kartı al (yoksa `None`), sonraki tekrarı hesapla. `.copied()` haritadaki kartın kopyasını verir.
4. Açıklamayı hazırla.
5. Kaydet. Kayıt başarısızsa açıklama da dönmez; ekranda görünüp kaydolmamış yanıt olmaz.

**`now` neden parametre:** Çekirdek saate bakmaz. Testler "4 gün sonra" diyebilmek için zamanı kendisi verir. `TimeProvider` enjekte etmekle aynı sebep.

`add_question` önce belleğe, sonra diske yazar; disk hata verirse bellekten geri alır.

`take_daily_batch` hakkı **üretimden önce** harcar. Üretim hata verirse uygulama her açılışta yeniden deneyip abonelik kotanı yakmasın diye.

`mastery_by_topic`, `HashMap::entry(..).or_default().push(..)` kullanır: anahtar yoksa boş liste oluştur, sonra ekle. C#'taki `TryGetValue` + `Add` ikilisinin tek satırı.

`start` sorulara son yanıtını da ekler (`QuestionView.last`): ne zaman ve hangi sonuçla. Arayüz "3 gün önce emin olup yanılmıştın" cümlesini bu kayıttan kurar, kayıt yoksa hiçbir şey yazmaz.

---

## `tests/coach.rs`

`tests/` klasörü ayrı bir proje gibi derlenir ve yalnızca `pub` olanı görür. Yani testler, uygulamanın kullandığı kapıdan girer. Rastgelelik sabit tohumla (`StdRng::seed_from_u64(7)`) verilir; test bir gün geçip bir gün kalmaz.

Okumaya değer üç test:

- `both_languages_have_the_same_questions`: iki dilde aynı kimlikler var mı? Çeviri unutulursa burası kırılır.
- `brief_never_contains_company_names`: iş listesindeki şirket adları özete girmez. Eklediğin belgenin metni ise girer; içinde şirket adı geçebilir. README ve ekran bunu açıkça söyler.
- `everything_survives_a_restart`: dosyayı kapatıp yeniden açar.
