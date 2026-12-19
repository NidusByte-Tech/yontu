# YONTU Windows x64 kabul ve performans raporu

## Windows arayüz belleği

Windows x64 üzerinde aynı egui arayüzü varsayılan olarak softbuffer yüzeyine çiziliyor. Bu değişiklik FFmpeg kodlama ve çözme yollarından bağımsızdır. Sonraki [macOS ve Linux ölçümleri](RESULTS-UNIX.md) bu iki platformun da CPU çizimine geçişini kapsıyor.

| Ölçüm | OpenGL | Windows CPU çizimi |
|---|---:|---:|
| 60 saniye sonunda çalışma kümesi | 74,52 MB | 28,59 MB |
| 60 saniye CPU ortalaması | %0,1 | %0,0 (yuvarlanmış) |
| 5 ardışık başlangıç medyanı, ikinci çizim geçişi | 177 ms | 43 ms |
| 3 açılıştan 2 saniye sonraki medyan RSS | 76,14 MB | 28,69 MB |
| 3 açılıştan 2 saniye sonraki medyan USS | 43,65 MB | 11,84 MB |

Yeni çizim yolunda 60 saniyede beşer saniye aralıklarla alınan 12 RSS örneği 28,59–28,65 MB aralığında kaldı. Son USS 11,75 MB oldu. Bunlar boş pencere ölçümleridir. Video motoru ve alt süreçler dahil değildir.

Dosya alanının üzerine gelip ayrılma animasyonunu simüle eden 60 karelik release testinde çizim medyanları %100, %150 ve %200 ölçekte 1,17 / 1,90 / 2,85 ms, p95 süreleri 1,29 / 2,19 / 3,20 ms oldu. Pencere yöneticisine sunum süresi bu teste dahil değildir.

760 × 517 piksel koyu tema ekran görüntülerinde kanal başına ortalama mutlak fark 0,041/255 oldu. Türkçe ve İngilizce otomatik iş akışları Hakkında penceresini de kapsıyor. Windows pencere açma ve kapatma doğrulandı. Canlı oturumda test penceresi odak alamadığı için Hakkında tıklaması ayrıca doğrulanamadı.

## Motor ölçümleri ve ilk arayüz denemeleri

Windows 11 26300, 20 mantıksal işlemci (Intel Family 6 Model 191), 25,52 GB RAM, RTX 5060, sürücü 595.79, FFmpeg 9.1 Essentials, Rust release. Ölçüm yöntemi ve yeniden çalıştırma komutları [PERFORMANCE.md](PERFORMANCE.md) dosyasındadır. Başlangıç noktası 9014953. Ölçümler tek bilgisayara aittir.

| İş | Önce | Sonra | Doğrudan FFmpeg (son tur) |
|---|---:|---:|---:|
| 100 gerçek sıkıştırma | 47,694 sn | 10,387 sn | — |
| 320×180, 7 koşu medyanı | 442,5 ms | 287,9 ms | 45,1 ms |
| 1080p30 | 0,982 sn | 0,799 sn | 0,549 sn |
| 1080p60 | 1,184 sn | 1,049 sn | 0,801 sn |
| 4K30 | 2,370 sn | 2,289 sn | 1,894 sn |

Windows süreçleri tamamlandığında bekleme artık hemen sona eriyor. Her araç ilk kullanımda SHA-256 ile doğrulanıyor. Dosya yazma ve silmeye karşı açık tutuluyor. Dosya kimliği okunamıyorsa doğrulama her kullanımda tekrarlanıyor. Kilit uygulama kapanınca kalkıyor. Kuyruk ana sürecinin gözlenen tepe çalışma kümesi 7,04 MB'den 5,85 MB'ye indi. Tek seferlik CLI çalıştırmaları araçları yeniden doğruluyor.

| Klip | YONTU / FFmpeg FPS | Ana süreç / FFmpeg alt süreci / ağaç tepe MB | Bayt | SSIM |
|---|---:|---:|---:|---:|
| 1080p30 | 112,6 / 164,0 | 5,83 / 1048 / 1061 | 2274918 | 0,981656 |
| 1080p60 | 171,6 / 224,7 | 5,82 / 1122 / 1135 | 2942820 | 0,981574 |
| 4K30 | 39,3 / 47,5 | 5,83 / 3627 / 3640 | 8261993 | 0,986121 |

Boyut ve SSIM, üç örnekte de iki sürüm ve doğrudan FFmpeg arasında eşleşti. GPU örneklemesi açılan ayrı turda kuyruk 10,30 sn, 4K işlemi 2,88 sn sürdü. Büyük kliplerde tek ölçümle kalıcı hızlanma sonucu çıkarılamaz. Cihaz genelinde NVIDIA bellek kullanımı kuyrukta 1108 MiB, video turunda 992–1114 MiB idi. Bu değerler uygulamaya özel değildir.

Beş ardışık açılışta ikinci egui çizim geçişi medyanı 177 ms oldu. 60 saniyede CPU %0,1, son çalışma kümesi 74,52 MB ölçüldü. 50 MB üst hedefi aşıldı. Daha küçük logo denemesi geri alındı. GPU örneklemeli ek masaüstü turu erken kapandığı için dışarıda bırakıldı.

## Kabul kapsamı

- 182 dönüşüm, paket özetleriyle kayıpsız MKV → MP4, çakışma, geçersiz hedef, Türkçe ve özel karakterler, iptal ve temizlik geçti.
- 600 saniye 640×360 15 FPS AAC örneği hem normal hem üst sınır modunda 98.244.511 bayt oldu. İki çıktı da tamamen çözüldü.
- Sessiz dikey ve değişken kare hızlı örneklerin zaman damgaları korundu. 10 bit PQ, çok sesli ve bozuk girişler sıkıştırmada reddedildi.
- NVDEC ile çözme ve Intel QSV ile H.264 kodlama geçti. NVENC denemesi API 13.1 gerektiriyor. Sürücü 13.0 sağlıyor. Paketli FFmpeg en az 610.00 sürücüsü bildiriyor.
- Beş soğuk açılış, gerçek disk dolması, temiz çevrimdışı sistemde salt okunur dizin ve ağ izlemesi, uygulamaya özel GPU belleği, macOS ve Linux performans ölçümleri açık kaldı.
