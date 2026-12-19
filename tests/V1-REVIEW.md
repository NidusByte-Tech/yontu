# YONTU 1.0.0 çevrimdışı test ve dağıtım incelemesi

**Yayın kararı beklemede.** [Kaynak etiketi](https://github.com/NidusByte-Tech/yontu/tree/v1.0.0) 51cf1ea61c2908c62e4dfe183c626792621ef07b. [Test çalıştırması](https://github.com/NidusByte-Tech/yontu/actions/runs/50491225325) beş arşivi [sabit SHA-256 değerleriyle](v1.0.0.sha256) doğruladı. Sonrasında Apple Silicon arşivi geri çekildi. İş akışı varsayılan dala alındığında, GitHub Actions arşivleri saklandığı sürece kalan dört hedef için elle çalıştırılabilir. Bu belge teknik incelemedir. Hak sahipliği, patent kapsamı ve lisans uyumluluğu konusunda kesin hukuki görüş içermez.

## Çevrimdışı çalışma

| Ortam | İzolasyon | Kayıpsız dönüştürme ve sıkıştırma | FFmpeg ve FFprobe | Dağıtım |
| --- | --- | --- | --- | --- |
| Windows x64 | Süreç bazlı giden güvenlik duvarı kuralları | Geçti | 9.1 Essentials, GPL-3.0-or-later | Beklemede |
| Linux x64 | Ayrı ağ ad alanı, Xvfb | Geçti | n8.1.4-43-gfc652537fd-20261218, GPL-3.0-or-later | Beklemede |
| Linux ARM64 | Ayrı ağ ad alanı, Xvfb | Geçti | 7.0.2-static, GPL-3.0-or-later | Beklemede |
| macOS Intel | sandbox-exec ağ yasağı | Geçti | 6.1.1-tessus, GPL-3.0-or-later | Tam GPL metni de eksik |
| macOS Apple Silicon | sandbox-exec ağ yasağı | Geçti | 6.0, --enable-nonfree | Yeniden dağıtılamaz, taslaktan kaldırıldı |

Her geçici GitHub makinesinde önce GitHub adresine TCP 443 bağlantısı kuruldu. İzolasyondan sonra aynı adrese bağlantı başarısız oldu. Yükleme dizinine test yazımı reddedildi. PATH içinde sistem FFmpeg ve FFprobe bulunmadığı doğrulandı. Paket içindeki araçlarla 3 saniyelik 480×270 H.264/AAC MKV oluşturuldu. Masaüstü süreci açıkken CLI ile iki ayrı MP4 üretildi. Her dosyada iki akış, tam çözme, kaynağın SHA-256 değeri ve kurulum bütünlüğü kontrol edildi.

Temiz CI imajı kullanıldı. Fiziksel ağ kablosu çıkarılmadı. Sistem medya araçları PATH dışına alındı. Masaüstü sürecinin açık kaldığı doğrulandı. Arayüzden tıklayarak dönüşüm, ilk kurulumda Gatekeeper güveni ve internet döndükten sonra güncelleyicinin davranışı bu teste dahil değil.

**Ağ isteği yok koşulu karşılanmadı.** [Güncelleme kodu](../apps/desktop/src/updates.rs) açılışta GitHub API çağrısı yapar. Linux x64 ve ARM64 bağlantı izlerinde testin 443 kontrolünden ayrı olarak 53 numaralı bağlantı noktasına başarısız DNS girişimleri görüldü. Windows ve macOS için tüm ağ çağrıları izlenmedi. Tam sessiz çalışma gerekiyorsa güncelleme denetimi açık kullanıcı tercihi veya elle kontrol ile başlamalı. Sonraki testte yalnızca uygulama süreçlerinin bağlantı sayısı ayrıca ölçülmeli.

## Paket kanıtları

İki araç için ayrı ayrı -version, -buildconf, -L ve -codecs çıktıları alındı. [CI kayıtları](https://github.com/NidusByte-Tech/yontu/actions/runs/50491225325) evidence-* dosyalarını yedi gün saklar. Tüm hedeflerde libx264, libx265, GPL ve version3 seçenekleri var. H.264, HEVC, AAC, AV1, VP9 ve Opus codec listesinde kodlama ve çözme yeteneği bildiriliyor. Bu sayım her codec ve donanım birleşiminin denendiği anlamına gelmez.

- Apple Silicon üzerinde iki aracın da -L çıktısı yeniden dağıtımı reddediyor. [FFmpeg lisans belgesi](https://ffmpeg.org/doxygen/trunk/md_LICENSE.html) --enable-nonfree sonucunu açıklıyor. Yalnızca lisans dosyasını değiştirmek yeterli olmayacaktır. Yeni araçlar lisans açısından uygun kaynaklardan yeniden derlenmeli, özetleri sabitlenmeli ve testler yeniden yapılmalı.
- Windows ve iki Linux arşivinde tam GPLv3 metni bulunuyor. İki macOS arşivindeki LICENSE dosyası FFmpeg lisans özeti. Intel Mac paketinde GPLv3 metni de sunulmalı.
- [Gyan](https://www.gyan.dev/ffmpeg/builds/), [BtbN](https://github.com/BtbN/FFmpeg-Builds/releases/tag/autobuild-2026-12-18-12-47) ve [ffmpeg-static](https://github.com/eugeneware/ffmpeg-static/releases/tag/b6.1.1) bağlantıları sürüm envanterinde var. ffmpeg-static etiketinden üç farklı araç sürümü geldi. Sağlayıcının darwin-x64.README dosyası 8.0 derken pakette 6.1.1-tessus çalıştı. Sağlayıcı etiketini tek başına kaynak eşlemesi için kullanmayın.
- [GPLv3 §1, §4 ve §6(d)](https://spdx.org/licenses/GPL-3.0-only.html) uyarınca indirmeyle dağıtım için her ikiliye karşılık gelen kaynakları, gerekli bağlı bileşenleri, yamaları ve derleme betiklerini belirleyin. Kaynak erişimini indirmelerin yanında açıkça gösterin ve ücretsiz erişilebilir tutun. Başka sunucu kullanılırsa kaynak erişiminin sürekliliği yine dağıtanın sorumluluğundadır. Mevcut paketlerde bu eşleme doğrulanamadı. -buildconf tek başına kaynak değildir.
- [FFmpeg hukuki notları](https://ffmpeg.org/legal.html) ışığında sürüme, pazara ve kullanım şekline göre codec patentlerini ayrıca değerlendirin.

## YONTU ve bağımlılıklar

Kök lisans dosyası ve çalışma alanındaki YONTU paketlerinde lisans beyanı yok. Hakkında ekranı da lisansın seçilmediğini söylüyor. [GitHub lisans açıklaması](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository) uyarınca deponun görünürlüğü tek başına genel dağıtım izni sağlamaz. Hak sahibi uygulamanın kullanım koşullarını seçmeli, katkılar ve marka varlıkları üzerindeki hakları kontrol etmeli. Uygulama lisansı, FFmpeg lisansı ve marka izinleri ayrı belgelenmeli.

[Motor](../crates/engine/src/lib.rs) harici araçlarla süreç ve komut satırı üzerinden çalışıyor. [GPLv3 §5](https://spdx.org/licenses/GPL-3.0-only.html) kapsamındaki bağımsız eserler değerlendirmesi ayrıntılara bağlıdır. Ayrı süreç yapısı tek başına kesin karar verdirmez. Kapalı dağıtım düşünülüyorsa sabit araç özetleri ve entegrasyon biçimi hukuk danışmanıyla incelenmeli. Haklar uygunsa uygulama için GPL-3.0-or-later seçeneği ayrıca değerlendirilebilir. Lisans seçilmedi.

Beş THIRD_PARTY.txt içinde derleme bağımlılıkları dahil 363 farklı paket/sürüm satırı bulundu. Envanter, gerekli telif ve izin metinlerini içermiyor. Dağıtılan bileşenler ile yalnızca derleme aşamasındakiler ayrıştırılmalı. [MIT](https://opensource.org/license/mit), [Apache-2.0 §4](https://www.apache.org/licenses/LICENSE-2.0), BSD, ISC, Unicode, CDLA ve gömülü epaint_default_fonts için [OFL](https://openfontlicense.org/open-font-license-official-text/) ile [Ubuntu Font License](https://spdx.org/licenses/Ubuntu-font-1.0.html) metinleri ve gerekli bildirimler kontrol edilmeli.

## Yeniden yayından önce

1. Apple Silicon araçlarını değiştirin. Otomatik yüklemeden önce her iki araç için nonfree kontrolü koyun. Eski v1.0.0 etiketini yeniden paketlemek aynı sorunu geri getirir.
2. Her platform için doğrulanmış kaynak eşlemesi, tam lisans metinleri ve üçüncü taraf bildirimleri hazırlayın. Uygulama lisansını hak sahibiyle kararlaştırın.
3. Yeni kaynak ve araçlarla yeni sürümü derleyin. Ağ girişimlerini, imzalama ve macOS noter onayını ayrıca doğrulayın. Mevcut taslağı otomatik yayımlamayın.
