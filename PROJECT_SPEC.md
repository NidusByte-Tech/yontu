# YONTU | Video dönüştürme ve sıkıştırma

NidusByte • Ürün ve mühendislik şartnamesi 1.0 • 18 Aralık 2026  
**Fazlalığı yont. Özü koru. Biçimi dönüştür.**  
Refine. Reduce. Transform.

Bu belge uygulamanın geliştirme hedeflerini tanımlar. Ölçülmüş performans veya yayımlanmış özellik listesi değildir. İlk doğrulama platformu olarak Windows x64 önerilir. Ortak çekirdek baştan Linux ve macOS ile uyumlu tasarlanır.

## 1. Kullanıcıya verilen söz

Kullanıcı yerel bir videoyu bırakır, hedef biçimi veya boyutu seçer ve sonucu ayrı dosyaya alır. Hesap, internet, kurulum, yönetici yetkisi, reklam, telemetri ve arka plan servisi gerekmez. Kaynak dosyaya yazılmaz. Kurulum sonrası indirme beklenmez. Basit düzenleme (süre kırpma, ses kapatma, döndürme ve yalnız sesi kaydetme) kapsamdadır. Oynatma, önizleme, zaman çizelgesi, indirme, efekt, ekran kaydı ve bulut hizmetleri kapsam dışıdır.

## 2. Tek ekranlı iş akışı

1. Dosya seç, klasör ekle veya sürükle. Varsayılan olarak alt dizinlere girme. Aynı dosyayı iki kez ekleme, bağlantı döngülerini izleme. Büyük klasörleri parçalı tara.
2. Her satırda dosya adı, boyut, süre, çözünürlük, FPS, kapsayıcı, video ve ses codec’lerini göster. Bilinmeyen alanı boş çizgiyle belirt. Hatalı girdiyi tek başına işaretle.
3. Dönüştür veya Sıkıştır seç. Varsayılan hedef MP4, profil Dengeli, çözünürlük ve kare hızı kaynakla aynı. Gelişmiş ayarlar kapalı başlasın. Çıktı klasörü varsayılan olarak kaynağın yanındaki YONTU klasörü olsun. Yazılamıyorsa seçim iste.
4. Başlatmadan önce özet göster. Örnek metinler “Görüntü aynen kopyalanacak”, “Ses AAC’ye dönüştürülecek” ve “2. altyazı MP4 ile uyumsuz”. Akış kaybı varsa açık seçim bekle. Hedef boyutu tahminden ayır.
5. Kuyrukta kaldır, yeniden sırala, iptal et ve başarısız işi yinele. Çalışan işin ayarlarını sabitle. Yüzde, hız, kalan süre ve etkin kodlayıcıyı göster. Süre bilinmiyorsa belirsiz ilerleme kullan. Başarılı sonuçta gerçek boyut, kazanım ve klasörü aç eylemi ver.
6. TR ve EN metinlerini anahtarlarla yönet. Sistem teması, açık ve koyu tema, klavye odağı, erişilebilir etiket ve yüksek DPI desteği sun. Hataları renk yanında metinle açıkla.

## 3. Mimari ve sınırlar

Rust stable, Cargo workspace ve kilitli bağımlılıklar kullan. Önerilen modül düzeni aşağıdadır.

| Yol | Sorumluluk |
|---|---|
| crates/core | MediaInfo, JobSpec, Plan, OutputPolicy, boyut hesabı, uyumluluk kuralları |
| crates/engine | FFprobe JSON, FFmpeg komut dizileri, donanım denemesi, ilerleme, iptal ve doğrulama |
| crates/queue | Tek aktif iş, sınırlı olay kanalı, geçici dosya sahipliği |
| apps/desktop | egui + eframe Glow, rfd, kullanıcı ayarları ve yerelleştirme |
| apps/cli | clap ile aynı planlayıcıya erişim, otomasyon için JSON |
| assets/brand, packaging, tests | Marka kaynakları, platform paketleri ve test örnekleri |

Çekirdek grafik arayüzden bağımsız olsun. std::process::Command ile her argümanı ayrı geçir. Kabuk komutu birleştirme. Yolları PathBuf ve OsString olarak taşı. Yalnız paket içindeki doğrulanmış araçları mutlak yolla çalıştır. FFmpeg ve FFprobe ayrı süreçlerdir. Her ikisinin de girdisini yerel normal dosyalarla sınırla. Ağ protokollerini, oynatma listelerini ve harici kaynak çağıran girdileri reddet. Çevrimdışı testi ağ trafiğini gözleyerek de yap.

FFprobe için -v error -show_format -show_streams -show_chapters -of json kullan. JSON boyutunu ve süreyi sınırla. Kapağı birincil video sayma. Yön, SAR, renk aktarımı, bit derinliği, dil ve varsayılan iz bilgisini kaydet. Süre, bitrate ve kare hızı eksik veya kesirli olabilir. Analiz hatasını kullanıcıya açıklanabilir nedene çevir.

İş durumları: Bekliyor → Analiz → Seçim bekliyor (gerekirse) → Hazır → İşleniyor → Doğrulanıyor → Tamamlandı. Hata ve İptal ayrı son durumlardır. Her olay iş kimliği taşır. GUI iş parçacığında disk taraması veya süreç bekleme yapma.

## 4. Dönüşüm planlayıcısı

| Durum | Karar |
|---|---|
| Yalnız kapsayıcı değişiyor ve tüm seçili akışlar uyumlu | Remux, açık -map listesi ve -c copy |
| Yalnız ses uyumsuz | Videoyu kopyala, onaylanan ses izlerini dönüştür |
| Sıkıştırma, ölçekleme, FPS veya codec değişikliği | Videoyu yeniden kodla, uyumlu sesi mümkünse kopyala |
| HDR, alfa, altyazı, bölüm veya çoklu ses korunamıyor | Kaybedilecek özellikleri listele, alternatif sun veya dur |
| Kaynak ve hedef zaten eşdeğer | Gereksiz işi atla ve nedenini bildir |
| Süre kırpma | Tam kesimde görüntüyü yeniden kodla, uyumlu sesi kopyala. Hızlı kesimde önceki anahtar kareden başlayarak kopyala |
| Ses kapatma | Tüm ses izlerini çıkar, kayıp olarak sorma, uyumlu görüntüyü kopyala |
| Döndürme | Görüntüyü yeniden kodla |
| Yalnız ses (MP3, M4A) | İlk ses izini kaydet, diğer ses izleri için onay iste |

İlk çıktı profilleri MP4/H.264/AAC, MKV/H.264 veya HEVC ve WebM/VP9/Opus. MOV, AV1 ve ek profiller doğrulandıkça açılır. Girdi ve genişletilmiş çıktı test matrisi MP4, MKV, MOV, AVI, WebM, WMV, FLV, MPEG/MPG, M4V, TS/MTS/M2TS ve 3GP’yi kapsar. Her yönü ayrı doğrula. Uzantıya bakarak destek vaat etme. Paketlenmiş muxer, encoder ve gerçek örnek testi birlikte geçmeden çıktı seçeneğini açma.

Varsayılan olarak yükseltme yapma. En boy oranını ve yönü koru. Gerektiğinde çift piksel ölçüsüne yuvarla. VFR kaynağı açık istek olmadan sabit FPS’ye zorlama. HDR kaynağı sessizce SDR’ye çevirme. Ses olmayan videoya ses ekleme.

## 5. Sıkıştırma ve boyut hesabı

Kalite profilleri Maksimum kalite, Dengeli, Maksimum sıkıştırma, Hedef boyut ve Özel. Başlangıç deneyi olarak yalnız libx264 için CRF 18 / 23 / 28 ve medium kullan. Bu sayıları diğer kodlayıcılara taşıma. Her motorun kalite ve hız tablosunu ayrı ölç. Özel modda codec, kalite veya ortalama bitrate, FPS, çözünürlük, ses ve işlemci sınırı bulunur. Çelişkili seçenekleri aynı anda etkinleştirme.

Hedef boyut için MB = 1.000.000 bayt, GB = 1.000 MB. D pozitif saniye, B hedef bayt, A tüm seslerin toplam bit/s değeri ve S diğer akışların tahmini bayt miktarıdır. Başlangıçta kapsayıcı için %2 pay ayır.

    video_bps = floor(8 × (0.98 × B − S) / D − A)

Örnek: 100 MB, 600 saniye, 128.000 bit/s ses ve S=0 için 1.178.666 bit/s video. Süre bilinmiyorsa hedef boyutu devre dışı bırak. Ses boyutu belirsizse ölç veya kullanıcıya sabit bitrate sun. Bütçe yetersizse daha büyük hedef ya da daha düşük ses bitrate’i öner. Düşük çözünürlük kaliteyi iyileştirebilir ancak negatif bütçeyi düzeltmez.

Destekli yazılım kodlayıcısında iki geçiş yap, geçiş kayıtlarını işe özel dizinde tut. İlk geçişte video ayarlarını sabitle, ikinci geçişte seçilen ses ve diğer akışları ekle. Normal hedefte önerilen tolerans ±%5. Kesin üst sınır seçilmişse aşan çıktıyı başarılı sayma. Ölçüme göre bir kez azaltarak yeniden dene, yine aşarsa sonucu bildir. Kalite modunda sabit küçülme yüzdesi vaat etme. Daha büyük sonuçta kullanıcıya saklama veya silme seçimi ver.

## 6. Kaynak yönetimi ve güvenli çıktı

- Bir defada bir dosya işle. Kuyrukta video kareleri saklama. Önizleme ve sürekli yeniden çizim kullanma. İlerlemeyi saniyede en fazla dört kez güncelle. stderr ve stdout akışlarını eşzamanlı boşalt, hata kuyruğunu 64 KiB ile sınırla.
- FFmpeg için -nostdin -nostats -progress pipe:1 ve üzerine yazmayı önleyen -n kullan. out_time_us değerini süreye bölmeden önce birimleri eşitle. İki geçişte toplam ilerlemeyi ayrı hesapla. %100 için işlem çıkışını ve doğrulamayı bekle.
- Otomatik modda NVENC/NVDEC, Intel QSV, AMD AMF, VAAPI ve VideoToolbox seçeneklerini platforma göre kısa yerel denemeyle doğrula. Çözme ve kodlama yeteneklerini ayrı kontrol et. Sürücü hatasında otomatik modda bir kez CPU ile yeniden başlat ve bildir. Manuel seçimde kullanıcıya sor. Disk ve bozuk girdi hatasında motor değiştirme.
- Çıktıyı aynı hedef dizinde benzersiz geçici adla üret. Örnek: .yontu-UUID.part.mp4. Yeterli alan ve yazma iznini kontrol et. Aynı adlı hedefte sıra numarası ekle. Son adımda var olan dosyayı ezmeyen atomik taşıma kullan. Kaynakla aynı dosyaya işaret eden yolları engelle.
- Başarı için sıfır süreç kodu, boş olmayan dosya, FFprobe ile beklenen codec ve akışlar, biliniyorsa süre farkı en fazla 1 saniye veya iki kareden büyük olanı ve boyut politikası aranır. Testlerde tam çözme kontrolü de yap.
- İptalde süreç ağacını durdur, sonlanmasını bekle, yalnız bu işe ait geçici dosyaları sil. Çökme sonrası sahipsiz kayıtları doğrula. Kullanıcı dosyalarını joker karakterle temizleme. Kaynak yolunu kalıcı loglara yazma.
- Ayarlar kullanıcı klasöründeki settings.json içinde sürümlü ve atomik kaydedilir: Windows %APPDATA%\Yontu, macOS ~/Library/Application Support/Yontu, Linux ~/.config/yontu. Uygulamanın yanına yazma. Klasör yazılamıyorsa bellekte çalış ve uyar.

## 7. Marka entegrasyonu

Kaynak YONTU_Tum_Marka_Paketi.zip içindeki YONTU_Marka_Kimligi_Paketi dizinidir. 01_Logo_Paketi altından temaya uygun yatay logo, 02_Uygulama_Ikonlari altından Windows/yontu.ico, macOS/yontu.icns ve Linux/yontu.svg kullan. 03_Favicon_Seti web ikonları, 04 GitHub görselleri, 05 renk tanımları içindir. SVG canlı metnini dağıtım öncesi doğrula. Ekran görüntüsünden logo kesme.

Ana renkler #202428 ve #F0ECE4, vurgu #BB6B45, yardımcı #555D64. Bakırı küçük vurgularda kullan. Okunabilirliği kontrast testiyle doğrula. Logonun çevresinde amblem yüksekliğinin %15’i kadar boşluk bırak. Yazılı logo 110 px altına düşerse amblem kullan. TR ve EN karakterleri için yerel fontları lisanslarıyla paketle.

## 8. CLI hedef sözleşmesi

Aşağıdaki komutlar geliştirme hedefidir.

    yontu probe "örnek.mov" --json
    yontu convert "örnek.mkv" --format mp4 --copy-only --out-dir ./out
    yontu compress "örnek.mov" --profile balanced --engine auto --out-dir ./out
    yontu compress "örnek.mp4" --target-mb 100 --strict-max --out-dir ./out
    yontu convert "örnek.mp4" --start 1:30 --end 2:45 --mute --rotate 90
    yontu convert "örnek.mp4" --format mp3

--copy-only uyumsuzlukta hata verir. Etkileşimsiz modda kayıp onayı gerektiren planı reddet. JSON çıktısını stdout, tanı mesajlarını stderr üzerinden ver. Çıkış kodları 0 başarı, 2 geçersiz istek, 3 desteklenmeyen medya, 4 işleme hatası, 5 doğrulama hatası, 130 iptal.

## 9. Codex için uygulama sırası

1. Mevcut depoyu ve AGENTS.md talimatlarını incele. Değişiklikleri koru. Workspace, veri modelleri, sahte motor ve birim testleriyle başla.
2. Probe, uyumluluk planı ve CLI üzerinden gerçek bir kayıpsız kapsayıcı değişimini tamamla. Paket akışlarını karşılaştır.
3. CPU sıkıştırma, iki geçiş, kuyruk ve hatadan kurtarma ekle. Ardından aynı çekirdeğe masaüstü ekranını bağla.
4. GPU yollarını gerçek donanımda tek tek aç. Test edilemeyen kombinasyonları deneysel olarak işaretle.
5. Windows ZIP, Linux AppImage veya tar.gz ve macOS .app ZIP üret. x64 ve ARM64 başarılarını ayrı raporla. Temiz ve internetsiz makinede sistem FFmpeg’i olmadan çalıştır.
6. Her adımda cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings ve cargo test --workspace çalıştır. Değişen dosyaları, geçen ve yapılamayan testleri yaz. Test edilmeyen platformu destekleniyor diye işaretleme.

## 10. Kabul ve yayın kontrolü

| Test | Beklenen sonuç |
|---|---|
| H.264/AAC MKV → MP4 | Yeniden kodlama yok, görüntü ve ses korunur |
| 10 dakikalık klip → 100 MB | Normal mod 95–105 MB, üst sınır modunda en çok 100 MB |
| Sessiz, dikey, VFR, HDR ve çok sesli örnekler | Akış kaybı veya renk değişimi sessiz gerçekleşmez |
| Türkçe, boşluk ve özel karakter içeren yollar | Dosya adları değişmeden okunur, ek komut çalışmaz |
| İptal, disk dolması, bozuk dosya, aynı adlı hedef | Kaynak ve mevcut hedef SHA-256 değerleri değişmez |
| 100 dosyalık kuyruk | Tek etkin kodlama, işlerin sonunda büyüyen kare tamponu yok |
| Ağ kapalı ve salt okunur uygulama dizini | Çıktı yazılabilir hedefte oluşur, ağ isteği yok |

Performans hedefleri ölçüm öncesi varsayımdır. Release sürümünü aynı SSD sistemde beş soğuk ve beş sıcak açılışla ölç. İlk kullanılabilir pencereye kadar medyan hedef 1 saniyenin altı. 60 saniye boşta ana süreç RAM hedefi 20–50 MB, CPU ortalaması %1 altı. İşlem sırasında ana uygulama, FFmpeg, toplam süreç ağacı ve GPU belleğini ayrı raporla. 1080p30, 1080p60 ve 4K örneklerde aynı ayarlarla doğrudan FFmpeg süresi, tepe bellek, FPS, boyut ve görsel kaliteyi karşılaştır. İşletim sistemi, bellek ölçütü, donanım, sürücü, derleme ve komutları kaydet. Sonuçları örnek klip türüne göre ayır.

Yayımdan önce dağıtılan FFmpeg derlemesinin yapılandırmasını, codec listesini, lisanslarını ve gerekli kaynak erişimini doğrula. Uygulama lisansı ve imzalama anahtarları henüz belirlenmedi. Dağıtım yetkisi belirsiz bileşeni pakete ekleme. Arşivlere sürüm, mimari, SHA-256, üçüncü taraf bildirimleri ve bilinen sınırlamaları ekle. 
