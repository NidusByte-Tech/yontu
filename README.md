![YONTU](assets/brand/readme-header-light-1280x320.png)

# YONTU

NidusByte · Yerel video dönüştürme ve sıkıştırma · 0.1.0 geliştirme sürümü

Windows x64 denemesinde yontu-desktop.exe dosyasını açın. Videoyu bırakın ve Çıktı menüsünden hedefi seçin. Dönüştür, hedef profille eşleşen akışları kopyalar. Sıkıştır, görüntüyü yeniden kodlar. Boyut artabilir. Ek akışlar ve bölümler işlemi durdurur. Çıktılar kaynak yanındaki YONTU klasöründe sıra numarasıyla korunur. Sabit bağlantı destekleyen bir dosya sistemi gerekir.

| Girdi ve çıktı uzantıları | Hedef görüntü | Hedef ses |
|---|---|---|
| MP4, M4V, MOV, MKV, FLV, TS, 3GP | H.264 | AAC |
| MTS, M2TS | H.264 | AC-3 |
| WebM | VP9 | Opus |
| AVI | MPEG-4 Part 2 | MP3 |
| WMV | WMV2 | WMA2 |
| MPEG, MPG | MPEG-2 | MP2 |

M4V için MP4 kapsayıcısı kullanılır. Sessiz videoya ses eklenmez. MKV hedefinde HEVC görüntü kopyalanabilir. Yeniden kodlama seçili 8 bit SDR piksel biçimleriyle sınırlıdır. Çok kanallı ses yeniden kodlanmaz. Eski hedeflerde bazı kare hızları ve çözünürlükler kabul edilmeyebilir. 182 yön testi 320 × 180, 25 FPS, tek sesli kısa örneklerle yapılır.

## Geliştirme

Rust stable, Python 3.11+ ve yerel derleme araçları gerekir. Depo kökünde çalıştırın.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
python packaging/stage.py
python tests/smoke.py
python tests/compression.py
python tests/formats.py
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

## Sınırlar

Yerel deneme içindir. Güvendiğiniz videoları kullanın. Özel profil, GPU ve İngilizce arayüz henüz yok. Ağ izolasyonu, taşınabilirlik, dağıtım lisansları, imzalama ve Windows dışı doğrulama tamamlanmadı. Paketi yayımlamayın.
