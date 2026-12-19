# Kabul ve performans ölçümleri

Python 3.12 ve psutil 7.2.2 kullanıldı. Komutları depo kökünde çalıştırın. Windows x64 için doğrulanmış geliştirme paketinin bin klasörünü target/release/bin altına kopyalayın. Diğer mimarilerde paketleme iş akışındaki YONTU_FFMPEG_SHA256 ve YONTU_FFPROBE_SHA256 değerlerini derlemeden önce tanımlayın. YONTU_BIN ayarı, CLI ve bin klasörünü içeren dizini seçer.

```powershell
python -m pip install psutil==7.2.2
cargo build --release --locked --workspace --features yontu-desktop/benchmark
cargo build --release --locked --example queue_stress
Copy-Item target/release/examples/queue_stress.exe target/release/
$env:YONTU_BIN = 'target/release'
python tests/acceptance.py
python tests/acceptance.py --size
python tests/compression.py
python tests/smoke.py
python tests/advanced.py
python tests/decoding.py cpu auto
python tests/formats.py
python tests/benchmark.py target/video.json --repeat 7
python tests/benchmark.py target/queue.json --queue target/release/queue_stress.exe
python tests/benchmark.py target/desktop.json --desktop warm
```

- Her rapora ayrı dosya adı verin. Önce ve sonra aynı diski, güç profilini, sürücüyü ve örnekleri kullanın. Arka planda başka test çalıştırmayın.
- Windows varsayılan çizimi ile OpenGL'i aynı derlemede karşılaştırmak için ilk sıcak ölçümü ortam değişkeni olmadan çalıştırın. İkinci turda yalnız test kabuğunda `$env:YONTU_RENDERER = 'gl'` ayarlayın. Sonrasında `Remove-Item Env:YONTU_RENDERER` ile varsayılana dönün. JSON raporunda rss_5s beş saniyelik çalışma kümesi örneklerini, uss yalnız sürece ait yerleşik baytları gösterir.
- Windows çizim süresini ölçmek için `cargo test --release --locked -p yontu-desktop render_cost -- --ignored --nocapture` çalıştırın. Bu test ekran ölçeğini simüle eder ve masaüstü ayarlarını değiştirmez.
- Soğuk açılış için beş ayrı sistem başlangıcında ilk iş olarak `python tests/benchmark.py target/cold-1.json --desktop cold` çalıştırıp dosya numarasını değiştirin. Beş sürenin medyanını alın. Sıcak turda uygulamayı önce bir kez açıp kapatın. Ölçüm özelliği ikinci egui çizim geçişini işaretler. Ekranda görüntülenme ve ilk tıklama gecikmesi ayrı doğrulanmalıdır.
- Beşinci sıcak açılışta 60 saniyelik süreç CPU ortalaması ve son RSS ölçülür. %100 bir mantıksal çekirdektir. RSS Windows çalışma kümesidir. 25 ms aralıklı örnekler kısa tepe noktalarını kaçırabilir. Ağaç toplamında paylaşılan sayfalar tekrar sayılabilir.
- NVIDIA sistemlerinde isteğe bağlı `--gpu-memory` ile ayrı CSV dosyasına 250 ms aralıklarla cihaz genelinde kullanılan MiB yazılır. Diğer uygulamalar dahildir. Ölçüm yükü nedeniyle süre karşılaştırmasını ayrıca örnekleyici kapalıyken yapın.
- Testsrc2 klipleri sessizdir. Kısa klip 1 saniye, HD ve 4K klipler 3 saniyedir. CPU çözme, libx264 medium, CRF 23, yuv420p ve kaynak zaman damgaları kullanılır. FPS tüm komut süresini kapsar. SSIM ölçümü zamanlamanın dışındadır. Tekrar sayısı yalnız kısa klibe uygulanır. Diğer kliplerde tek koşu eğilim gösterir.
- Kuyruk örneği aynı yarım saniyelik klibi 100 farklı dizine işler. İş sırasını, çıktıların oluşmasını, örneklerde aynı anda en fazla bir FFmpeg çalışmasını ve ana sürecin RSS serisini kontrol eder. Örnekleme tek başına sızıntı olmadığını kanıtlamaz.
- Çevrimdışı kabul için temiz bir sanal makinede sistem FFmpeg olmadan, ağ kapalı ve uygulama dizini salt okunurken yazılabilir hedefe dönüştürün. Ağ girişimlerini işletim sistemi izleyicisiyle kontrol edin. Disk dolması için yalnızca kotası sınırlı geçici birim kullanın. Hata ve iptal sonrası kaynak ve mevcut hedef SHA-256 özetlerini karşılaştırın.
