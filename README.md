![YONTU](assets/brand/readme-header-light-1280x320.png)

# YONTU

NidusByte · Yerel video dönüştürme ve sıkıştırma · 0.1.0 geliştirme sürümü

Windows x64 denemesinde yontu-desktop.exe dosyasını açın. MKV veya MP4 bırakın. Dönüştür, H.264 görüntüyü ve varsa tek AAC sesi MP4 içine kopyalar. Sıkıştır, uygun 8 bit görüntüyü libx264 medium CRF 23 ile kodlar. Boyut artabilir. Ek akışlar ve bölümler işlemi durdurur. Çıktılar kaynak yanındaki YONTU klasöründe sıra numarasıyla korunur. Sabit bağlantı destekleyen bir dosya sistemi gerekir.

## Geliştirme

Rust stable, Python 3.11+ ve yerel derleme araçları gerekir. Depo kökünde çalıştırın.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
python packaging/stage.py
python tests/smoke.py
```

Windows x64 için betik Gyan FFmpeg 9.1 essentials arşivini SHA-256 ile doğrular. Yerel arşiv yolu target/tools.zip. Araçların lisansı geliştirme klasöründe LICENSE dosyasındadır. Uygulama bin dizinindeki araçları çalıştırmadan önce özetlerini denetler.

Linux ve macOS için stage.py komutuna güvenilir FFmpeg ve FFprobe klasörünü argüman olarak ekleyin. YONTU_FFMPEG_SHA256 ve YONTU_FFPROBE_SHA256 ortam değişkenlerine doğrulanmış özetleri verin. CI sistem paketlerini yalnızca testte kullanır. Dinamik kütüphaneleri taşımaz.

```sh
target/YONTU-dev/yontu probe "örnek.mkv" --json
target/YONTU-dev/yontu convert "örnek.mkv" --copy-only
target/YONTU-dev/yontu compress "örnek.mkv" --profile balanced
```

## Sınırlar

Yerel deneme içindir. Güvendiğiniz videoları kullanın. İşlem sürerken pencereyi kapatmayın. İptal, ayrıntılı ilerleme, hedef boyut kodlaması, GPU, İngilizce arayüz ve geniş biçim desteği henüz yok. Ağ izolasyonu, taşınabilirlik, dağıtım lisansları, imzalama ve Windows dışı doğrulama tamamlanmadı. Paketi yayımlamayın.
