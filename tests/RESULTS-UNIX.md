# macOS ve Linux performans sonuçları

GitHub Actions release derlemeleriyle iki tur ölçüm yapıldı. [İlk turda](https://github.com/berksemerci/yontu/actions/runs/50465002751) OpenGL önce, [ikinci turda](https://github.com/berksemerci/yontu/actions/runs/50466009383) CPU çizimi önce çalıştı. İkinci tur 2fe5680 sürümüne ait. Her satır aynı makinede karşılaştırılan iki çizim yolunu gösterir. Turlar farklı sanal makinelerde çalışabildiği için değişikliklerin tek tek katkısı ayrıştırılamaz.

## Boşta bellek ve açılış

RSS, boş pencerenin 60 saniye sonundaki yerleşik belleğidir. MB ondalıktır. CPU yüzdesi bir mantıksal çekirdeğe göredir. Açılış, beş ardışık çalıştırmada ikinci egui çizim geçişine kadar geçen sürenin medyanıdır. Linux testleri Xvfb üzerinde çalıştı.

| Tur | Hedef | OpenGL MB | CPU çizimi MB | RSS azalışı | Açılış ms GL / CPU | Boşta % GL / CPU |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | macOS Apple Silicon | 82,64 | 61,47 | 25,6% | 357 / 147 | 0,4 / 0,2 |
| 1 | macOS Intel | 57,01 | 52,29 | 8,3% | 1097 / 427 | 1,1 / 1,1 |
| 1 | Linux x64 | 118,20 | 18,67 | 84,2% | 108 / 44 | 0,1 / 0,0 |
| 1 | Linux ARM64 | 121,07 | 17,54 | 85,5% | 72 / 27 | 0,1 / 0,0 |
| 2 | macOS Apple Silicon | 79,04 | 75,76 | 4,1% | 449 / 282 | 0,6 / 0,3 |
| 2 | macOS Intel | 55,77 | 47,80 | 14,3% | 526 / 224 | 0,6 / 0,2 |
| 2 | Linux x64 | 117,59 | 17,47 | 85,1% | 71 / 31 | 0,0 / 0,0 |
| 2 | Linux ARM64 | 119,72 | 16,25 | 86,4% | 91 / 36 | 0,1 / 0,0 |

## İkinci tur ayrıntıları

Son turda Intel Mac ve iki Linux hedefi 50 MB RSS üst sınırını karşıladı. Apple Silicon 75,76 MB ile hedefin üzerinde kaldı. İlk turda aynı mimaride CPU çizimi 61,47 MB kullanmıştı. Her iki turda da aynı makinedeki OpenGL ölçümü daha yüksekti.

USS yalnızca sürece ait yerleşik belleği gösterir. macOS fiziksel bellek değeri vmmap çıktısıdır ve RSS ile aynı ölçüt değildir. Ölçülemeyen değerler çizgiyle gösterildi.

| Hedef | CPU çizimi RSS aralığı MB | USS MB | macOS fiziksel bellek GL / CPU | İş parçacığı | FFmpeg |
| --- | --- | --- | --- | --- | --- |
| macOS Apple Silicon | 75,76 – 76,12 | — | 23.2M / 17.0M | 3 | 6.0 |
| macOS Intel | 47,80 – 47,86 | — | 24.3M / 17.9M | 4 | 6.1.1-tessus |
| Linux x64 | 17,47 – 17,47 | 12,77 | — / — | 4 | n8.1.4-43-gfc652537fd-20261218 |
| Linux ARM64 | 16,25 – 16,25 | 12,21 | — / — | 4 | 7.0.2-static |

## Video işlemleri

Intel Mac üzerinde YONTU 4K işlemi ilk turda 10,51 sn, ikinci turda 22,70 sn sürdü. Doğrudan FFmpeg süreleri 12,68 ve 12,05 sn idi. Performans farkının nedeni bu iki ölçümden belirlenemiyor. İkinci turda 12 karşılaştırmanın tümünde çıktı boyutu ve SSIM eşleşti.

Üç saniyelik sessiz testsrc2 örnekleri CPU üzerinde libx264 medium CRF 23 ile işlendi. Süreler tüm komutu kapsar. Her satır tek karşılaştırmadır. Bellek sütunu sırasıyla CLI, FFmpeg alt süreci ve süreç ağacının örneklenen tepe RSS değerleridir. Alt süreç ve masaüstü ölçümleri farklıdır.

| Hedef | Klip | Doğrudan sn | YONTU sn | YONTU FPS | Tepe MB | Çıktı MB | SSIM | Boyut ve SSIM aynı |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| macOS Apple Silicon | 1920x1080@30 | 3,61 | 3,80 | 23,7 | 3,96 / 483,15 / 487,03 | 2,15 | 0,981690 | Evet |
| macOS Apple Silicon | 1920x1080@60 | 4,04 | 4,94 | 36,5 | 3,90 / 481,69 / 485,59 | 2,82 | 0,981580 | Evet |
| macOS Apple Silicon | 3840x2160@30 | 11,49 | 11,39 | 7,9 | 3,90 / 1718,91 / 1722,30 | 8,01 | 0,986030 | Evet |
| macOS Intel | 1920x1080@30 | 3,84 | 4,51 | 19,9 | 2,56 / 523,33 / 525,89 | 2,16 | 0,981682 | Evet |
| macOS Intel | 1920x1080@60 | 5,60 | 6,11 | 29,4 | 2,55 / 523,74 / 526,28 | 2,82 | 0,981560 | Evet |
| macOS Intel | 3840x2160@30 | 12,05 | 22,70 | 4,0 | 2,62 / 1920,50 / 1923,11 | 8,02 | 0,986035 | Evet |
| Linux x64 | 1920x1080@30 | 1,09 | 1,46 | 61,6 | 3,42 / 617,00 / 620,41 | 2,16 | 0,981682 | Evet |
| Linux x64 | 1920x1080@60 | 1,81 | 2,17 | 83,1 | 3,47 / 618,47 / 621,94 | 2,82 | 0,981560 | Evet |
| Linux x64 | 3840x2160@30 | 4,60 | 4,35 | 20,7 | 3,42 / 2121,74 / 2125,16 | 8,01 | 0,986034 | Evet |
| Linux ARM64 | 1920x1080@30 | 1,56 | 2,05 | 43,9 | 2,79 / 576,47 / 579,26 | 2,15 | 0,981690 | Evet |
| Linux ARM64 | 1920x1080@60 | 2,51 | 2,95 | 60,9 | 2,79 / 577,36 / 580,15 | 2,82 | 0,981590 | Evet |
| Linux ARM64 | 3840x2160@30 | 5,59 | 6,12 | 14,7 | 2,80 / 2130,08 / 2132,87 | 8,01 | 0,986030 | Evet |

Yeniden ölçmek için Build iş akışını benchmark seçeneğiyle çalıştırın. Her mimarinin JSON kayıtlarında komutlar, sürüm bilgileri ve ham örnekler bulunur. Fiziksel GPU, Wayland ve soğuk açılış bu testin kapsamı dışındadır. Varsayılan CPU çizimi yalnız arayüzü etkiler. OpenGL için YONTU_RENDERER=gl kullanılabilir.
