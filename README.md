![YONTU](assets/brand/readme-header-light-1280x320.png)

# YONTU

NidusByte · Yerel video dönüştürme ve sıkıştırma · Masaüstü v1.1.0

Arşivi çıkarın. Windows'ta yontu-desktop.exe, macOS'ta YONTU.app veya Linux'ta yontu-desktop dosyasını açın. Videoyu bırakın ve Çıktı menüsünden hedefi seçin. Dönüştür, hedef profille eşleşen akışları kopyalar. Sıkıştır, görüntüyü yeniden kodlar. Boyut artabilir. Ek akışlar ve bölümler işlemi durdurur. Çıktılar kaynak yanındaki YONTU klasöründe sıra numarasıyla korunur. Sabit bağlantı destekleyen bir dosya sistemi gerekir.

| Girdi ve çıktı uzantıları | Hedef görüntü | Hedef ses |
|---|---|---|
| MP4, M4V, MOV, MKV, FLV, TS, 3GP | H.264 | AAC |
| MTS, M2TS | H.264 | AC-3 |
| WebM | VP9 | Opus |
| AVI | MPEG-4 Part 2 | MP3 |
| WMV | WMV2 | WMA2 |
| MPEG, MPG | MPEG-2 | MP2 |

M4V için MP4 kapsayıcısı kullanılır. Sessiz videoya ses eklenmez. MKV hedefinde HEVC görüntü kopyalanabilir. Yeniden kodlama seçili 8 bit SDR piksel biçimleriyle sınırlıdır. Çok kanallı ses yeniden kodlanmaz. Eski hedeflerde bazı kare hızları ve çözünürlükler kabul edilmeyebilir. 182 yön testi 320 × 180, 25 FPS, tek sesli kısa örneklerle yapılır.

## Dil seçimi

Masaüstü uygulaması ilk açılışta Türkçe çalışır. Sağ üstteki TR / EN düğmesiyle dili değiştirin. İngilizce için `yontu-desktop --lang en`, Türkçe için `yontu-desktop --lang tr` ile de başlatabilirsiniz. Tercih yazılabilir yapılandırma klasöründe korunur. Tema simgesine tıklayarak açık ve koyu mod arasında geçiş yapın. Sistem temasına dönmek için simgeye sağ tıklayın. CLI dilini her çağrıda ayrı seçebilirsiniz, örneğin `yontu --lang en probe "video.mp4" --json`. JSON alan adları değişmez. Sistem hata mesajları işletim sisteminin dilinde görünebilir.

## Dosyalar ve kuyruk

Dosya seçin, sürükleyin veya **Klasör ekle** ile bir klasördeki videoları alın. Alt klasörler taranmaz. Aynı dosya yolu bir kez listelenir. Arka planda analiz edilen videoların boyutu, süresi, çözünürlüğü ve kare hızı satırda gösterilir. Tam yol, kapsayıcı ve codec bilgileri için dosya adının üzerine gelin. Bilinmeyen değerler — ile belirtilir. Bir dosya okunamadığında diğer videolar işlenebilir.

**Başlat** hazır dosyaları sırayla işler. Oklarla bekleyen işleri sıralayabilir, tek işi veya tüm kuyruğu iptal edebilirsiniz. **Sonraki işi beklet** çalışan videoyu bitirir ve devam komutunu bekler. **Yinele** seçili dosyayı tekrar sıraya alır. **Yeniden sıraya al** başarısız ve iptal edilmiş işleri hazırlar. Tamamlananları temizlemek dosyaları silmez.

Alt bölümden ortak bir çıktı klasörü seçebilirsiniz. **Sıfırla** her kaynağın yanındaki YONTU klasörüne döner. Tema, işlem modu, hedef biçim, sıkıştırma profili, çözücü ve çıktı klasörü uygulamanın yanında `config/settings.json` dosyasına kaydedilir. Kaynak dosya yolları ve iş geçmişi kaydedilmez. Yazılamayan klasörlerde ayarlar bellekte tutulur. Okunamayan veya sürümü tanınmayan ayar dosyası korunur.

## Geliştirme

Rust stable, Python 3.11+ ve yerel derleme araçları gerekir. Depo kökünde çalıştırın.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
python packaging/stage.py
python tests/desktop.py
python tests/smoke.py
python tests/compression.py
python tests/advanced.py
python tests/decoding.py
python tests/formats.py
python packaging/archive.py
```

Windows x64 için betik Gyan FFmpeg 9.1 essentials arşivini SHA-256 ile doğrular. Yerel arşiv yolu target/tools.zip. Araçların lisansı geliştirme klasöründe LICENSE dosyasındadır. Uygulama bin dizinindeki araçları çalıştırmadan önce özetlerini denetler.

Linux ve macOS için stage.py komutuna güvenilir FFmpeg ve FFprobe klasörünü argüman olarak ekleyin. YONTU_FFMPEG_SHA256 ve YONTU_FFPROBE_SHA256 ortam değişkenlerine doğrulanmış özetleri verin. CI sistem paketlerini yalnızca testte kullanır. Dinamik kütüphaneleri taşımaz.

```sh
target/YONTU-dev/yontu probe "örnek.mkv" --json
target/YONTU-dev/yontu convert "örnek.mkv" --copy-only
target/YONTU-dev/yontu convert "örnek.mov" --format webm
target/YONTU-dev/yontu compress "örnek.avi" --format mkv
target/YONTU-dev/yontu compress "örnek.mkv" --profile balanced
target/YONTU-dev/yontu compress "örnek.mov" --target-mb 100 --strict-max
```

## Sıkıştırma

H.264 hedeflerinde Maksimum kalite, Dengeli ve Maksimum sıkıştırma profilleri sırasıyla libx264 CRF 18, 23 ve 28 kullanır. CLI karşılıkları `quality`, `balanced` ve `small`. Diğer kodlayıcılar kendi varsayılan ayarlarını kullanır.

MP4, MKV ve MOV için Hedef boyut seçildiğinde her dosya ayrı ayrı iki geçişte kodlanır. 1 MB = 1.000.000 bayt. Varsa ses AAC 128 kb/sn olarak kodlanır. Normal hedef yaklaşık değerdir. Kesin üst sınır aşılırsa motor daha düşük bit hızıyla bir kez yeniden dener. Sınır yine aşılırsa çıktı kaydedilmez. Süre bilgisi olmayan veya bütçesi yetersiz işler durur.

Masaüstünde İptal et düğmesi etkin işi ve bekleyen kuyruğu iptal eder. Pencere kapatılırken temizliğin bitmesi beklenir. CLI'da Ctrl+C ile iptal çıkış kodu 130'dur.

## Özel profil ve donanım

Sıkıştır → Özel → Gelişmiş ayarlar yolunu izleyin. H.264 hedeflerinde ortalama video bit hızını veya CPU kalitesini (CRF) seçin. MKV için ayrıca CPU ile HEVC seçilebilir. En yüksek yükseklik kaynak görüntüyü büyütmez. Kare hızı 0 olduğunda kaynak zamanlaması korunur. Ses bit hızı seçilirse mevcut ses yeniden kodlanır. İş parçacığı ayarı FFmpeg'e iletilir, sistem genelinde CPU kullanımını sınırlamaz.

Otomatik mod H.264 bit hızıyla kodlamada kısa yerel denemeyi geçen ilk kodlayıcıyı kullanır. Kalite ve hedef boyut profillerinde kodlama CPU'da yapılır. Elle seçilen motor başarısız olursa işlem durur. Otomatik seçimde tanınan sürücü hatalarında bir kez CPU ile yeniden denenir.

Sıkıştırma sırasında çözme ve kodlama ayrı seçilir. Özel profilde Video çözücü menüsünü kullanın. Otomatik çözme H.264, HEVC, VP9, AV1 ve MPEG-2 girdilerinde önce kodlayıcıyla aynı aygıtı tercih eder. İlk dört kareyle yapılan kısa deneme başarısız olursa diğer uygun aygıtlar, ardından CPU denenir. Diğer codec'lerde otomatik çözme CPU'da kalır. Dönüştür modunda akış kopyalama çözme gerektirmez. Bu modda gereken yeniden kodlama CPU'da yapılır.

CLI için çözücü seçenekleri `auto`, `cpu`, `nvdec`, `qsv`, `vaapi` ve `videotoolbox`. `hardware` komutu H.264 örneğine ait sonuçları gösterir. NVENC kodlama başarısız olsa da NVDEC çözme çalışabilir.

```sh
target/YONTU-dev/yontu hardware
target/YONTU-dev/yontu compress "örnek.mkv" --decoder nvdec --engine qsv --video-kbps 3500
target/YONTU-dev/yontu compress "örnek.mkv" --decoder cpu --target-mb 100 --strict-max
target/YONTU-dev/yontu compress "örnek.mkv" --profile custom --engine auto --video-kbps 3500 --max-height 720 --fps 25 --audio-kbps 128 --threads 4
target/YONTU-dev/yontu compress "örnek.mp4" --format mkv --codec hevc --engine cpu --crf 26
```

Motor adları `auto`, `cpu`, `nvenc`, `qsv`, `amf`, `vaapi` ve `videotoolbox`. Gelişmiş parametreler özel profili etkinleştirir. Varsayılan özel profil 4000 kb/sn H.264 kullanır. Windows x64 üzerinde Intel QSV kodlaması doğrulandı. Diğer GPU yolları deneysel.

## Yerel deneme arşivi

`packaging/archive.py` mevcut platformun hazırlanmış dosyalarını doğrular ve `target` altında sürüm, mimari ve SHA-256 ile bir geliştirme arşivi üretir. Windows x64 için ZIP, Linux için tar.gz ve macOS için .app içeren ZIP hedeflenir. ZIP'i açtıktan sonra bin klasörünü çalıştırılabilir dosyaların yanında tutun. Linux ve macOS bağımlılıkları ayrıca kontrol edilmelidir.

Aynı komut her platform için tıklayıp çalıştırılan tek bir dosya da üretir. Windows'ta `YONTU-…-windows-x64.exe`, macOS'ta `YONTU-…-macos-….dmg`, Linux'ta `YONTU-…-linux-….AppImage` oluşur. Windows tek dosyası FFmpeg ve FFprobe'u sıkıştırılmış olarak içerir. İlk analizde bunları `%LOCALAPPDATA%\YONTU\tools` altına bir kez çıkarır ve her kullanımda SHA-256 ile denetler. Bozuk veya değişmiş araçlar yeniden çıkarılır. Ayarlar exe'nin yanındaki `config` klasörüne yazılır. DMG'deki uygulamayı Applications klasörüne sürükleyin. Bu durumda ayarlar `~/Library/Application Support/YONTU` altında tutulur. AppImage dosyasını çalıştırılabilir yapın. Ayarlar dosyanın yanındaki `config` klasörüne kaydedilir. AppImage aracı ve çalışma zamanı sabit sürüm ve SHA-256 ile indirilir.

Windows tek dosyasını elle derlemek için `YONTU_EMBED_TOOLS` değişkenine doğrulanmış araç klasörünü verin ve `cargo build --release -p yontu-desktop --features single` çalıştırın. Araç özetleri sabitlenen değerlerle eşleşmezse derleme durur.

## Release derlemesi

Arşivi açıp Windows'ta `yontu-desktop.exe`, Linux'ta `yontu-desktop`, macOS'ta `YONTU.app` dosyasını çalıştırın. Windows ve Linux'ta `bin` klasörünü uygulamanın yanında tutun. `BUILD.txt` sürümü, derleme profilini ve kaynak commit'ini içerir.

Sürüm hazırlamak için aynı revizyonun Build GPL media tools işinden platformunuza uygun media arşivini target/native-tools içine açın. YONTU_RELEASE=1 ve YONTU_BIN=target/YONTU-release ayarlarıyla önce `python packaging/native_tools.py`, sonra `python packaging/archive.py` çalıştırın. [Derleme tarifi](packaging/media/README.md).

## Public release iş akışı

Sürüm adayında GitHub Actions, üç platform (Windows x64, Linux x64, macOS Apple Silicon) için uygulama ve kaynak arşivlerini oluşturup temiz makinelerde çevrimdışı sınar.

Mevcut etiketi yeniden doğrulamak için **Verify packages and prepare draft** iş akışında ilgili etiketi seçin. Etiket ile uygulama sürümü eşleşmelidir.

## Güncellemeler

Uygulama açıldığında yayımlanmış sürümleri denetler ve bu bilgisayara uygun daha yeni paketi arka planda indirir. İndirme ve SHA-256 doğrulama durumu **Hakkında** bölümünde gösterilir. İndirme tamamlandığında **İndirilen paketi göster** düğmesi arşivin bulunduğu klasörü açar; YONTU'yu kapatıp arşivi elle çıkararak güncelleyin. Güncelleme denetimi ve indirmesi GitHub kullanır; video dosyaları gönderilmez.

## Sınırlar

YONTU kodu GPL-3.0-or-later kapsamındadır. Marka ve logolar hariçtir. [Lisans ve kaynak dağıtımı](LICENSING.md). Her uygulama arşivinin yanında aynı sürüm ve mimarinin Sources arşivini ve iki SHA-256 dosyasını sunun. Paketler imzasızdır. macOS ilk açılışta geliştirici doğrulamasıyla ilgili bir uyarı gösterebilir.

### Linux çalışma zamanı

Ubuntu 24.04 x64 ve ARM64 sürümlerinde FFmpeg için `libva2`, `libva-drm2` ve `libdrm2` sistem paketleri gereklidir. Çevrimdışı kullanımdan önce bunları kurun. GPU hızlandırması ayrıca uyumlu donanım ve üretici sürücüsü gerektirir.
