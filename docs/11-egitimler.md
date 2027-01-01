# Eğitimler: `courses.rs` ve `src/courses/`

Dört hazır eğitim: AI Engineer, Data Scientist - ML Engineer, Forward Deployed Engineer, AI Mimarileri. 30 modül, 72 ders, 217 slayt, 275 soru. Anlık üretilmez, programla birlikte gelir. Ek test isteyen, mentora yazdırır.

## İçerik: `crates/core/content/courses/tr/`

- `paths.json`: eğitimler, modül sırası ve bitirme sınavları (12'şer soru).
- Her modül bir dosya: dersler, uygulama, sınav (en az 5 soru), kaynaklar. Aynı modül birden çok eğitimde geçebilir; biten ders hepsinde biter.
- Slayt = şema + 3-5 cümle. Cümlenin `on` alanı şemada hangi parçanın işaretleneceğini söyler. Şema türleri: `flow`, `layers`, `compare`, `bars`, `code`, `table`, `curve`.
- **Yeni modül:** dosyayı koy, adını `courses.rs` içindeki `MODULES` listesine ve `paths.json`'a yaz. Açılışta denetlenir: olmayan parçayı işaretleyen cümle, boş gerekçe ya da tekrar eden kimlik testte kırılır.
- Sınav sorusunun kimliği sırasıdır (`exam:rag:3`). Yeni soruyu **sona** ekle; araya eklersen eski yanıtlar başka soruya kayar.
- Doğru şık en uzun şık olmasın. Test, doğru şıkkın en uzun olduğu soruların oranını %35'in altında tutar.

- `career.json`: seviyeler, projeler, meslekler, rol haritası. Rol haritasındaki `parts` mesleklerle aynı sıradadır.

## Seviyeler, meslekler, sertifika: `career.rs`

- **Seviyeler** dört eğitimi tek sıraya koyar: Temel, Kurmak, Canlıya almak, Derinleşmek, Müşteri ve mimari. Her modül tam bir seviyededir; yeni modülü buraya da yaz, yoksa test kırılır.
- **Projeler** programın dışında yapılır. Program denetleyemez, yapıldığını kullanıcı söyler (`course_marks` içinde `project:…`). Sertifika bu yüzden "yaptığını bildirdiği proje" der.
- **Sertifika** saklanmaz, hesaplanır: bütün modül sınavları, bitirme sınavı ve eğitimin projesi tamamsa vardır. Tarihi son koşulun tarihidir. Dördü de alınınca Full Stack AI Engineer açılır.
- Sertifikadaki ad `certificate_name` ayarındadır, yalnızca bu bilgisayarda durur ve mentora gönderilmez.
- Belgenin yazıları `i18n.ts` içindedir, çizimi `CertificateDocument.tsx`. Simgede her çizgi bir modül sınavı, nokta bitirme sınavıdır. Öne çıkan konuları yalnızca sınavı olan modüllerden yaz; modüller değişirse listeyi de güncelle.
- Yeni projeye `certificateProjectNames` içinde İngilizce ad ver.
- Belge resmî ya da akredite değildir, üzerinde de böyle yazar. Başka kuruluşun adını ve logosunu koyma.
- Yazdırmayı `print_certificate` komutu açar. Mac sayfa yönünü CSS'ten okumadığı için komut önce sayfayı yatay yapar.
- Meslek tanımları sayfadaki kaynaklardan ve derslerden derlenmiş bir özettir; resmî bir tanım yoktur.

## Kurallar

- Sınavı geçme notu %80. Geçilen sınav geçilmiş kalır. Cevaplar en sonda açılır.
- Derse eski bir soruyla başlanır: önce yanlış bilinen, sonra en eski. 8 saat içinde görülen soru gelmez.
- Ders ve sınav yarıda bırakılabilir. Yer `course_places` tablosunda durur, bitince silinir.

Tablolar: `course_marks` (biten ders, uygulama, geçilen sınav), `course_grades` (son not), `course_answers` (son yanıt), `course_places`.

## Ekran: `src/courses/`

- `LessonPlayer.tsx`: hatırlatma sorusu, slaytlar, ders sonu sorusu. Ekranda yalnızca o anki cümle durur.
- `useNarration.ts`: cümleyi provadaki sesle okur, bitince sonrakine geçer. Başka ekrana geçince susar.
- `Visual.tsx`: şemalar. Ders ekranında sarı yalnızca anlatılan parçadır.
- `items.ts`: soldaki listenin sırası, tek eğitim ya da seviye seviye hepsi.
- `Roles.tsx`, `ProjectDetail.tsx`, `Certificates.tsx`: meslekler, proje sayfası, sertifikalar.
- `CertificateDocument.tsx`, `Forest.tsx`: sertifika belgesi ve altındaki orman. Orman hesapla çizilir, her sertifikanınki ayrıdır. Yazı tipi Marcellus programın içindedir.
- `Exam.tsx`, `ModuleDetail.tsx`: sınav ve modül sayfası. "Mentora test yazdır" yalnızca kutuyu doldurur, yazdırmayı kullanıcı başlatır.

## Kapsam neye göre seçildi

Konular şu resmî sınav rehberleriyle karşılaştırıldı, eksik çıkanlar eklendi:

- [AWS Generative AI Developer Professional](https://docs.aws.amazon.com/aws-certification/latest/ai-professional-01/ai-professional-01.html)
- [Google Professional ML Engineer](https://cloud.google.com/learn/certification/machine-learning-engineer)
- [Microsoft AI-103](https://learn.microsoft.com/en-us/credentials/certifications/resources/study-guides/ai-103)
- [Databricks ML Professional](https://www.databricks.com/learn/certification/machine-learning-professional)
- [NVIDIA Agentic AI Professional](https://www.nvidia.com/en-us/learn/certification/agentic-ai-professional)

Metin, şema ve sorular özgündür, bu kuruluşlardan alıntı yoktur. Uygulamanın bu kuruluşlarla bağı yoktur ve TUTOD sertifikası onlarınkinin yerine geçmez. Gerçek sınavlar daha uzundur ve çok yanıtlı soru da sorar.
