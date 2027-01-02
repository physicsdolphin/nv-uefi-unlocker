# nv-uefi-unlocker: NVIDIA GPU için UEFI tabanlı kilit açma aracı

## UPDATE: 2027-01-02 Pascal TPC çekirdek kilidi açma başarılı — GeForce 10 serisi test edildi; GP104 tam GPC serbest bırakma; GP102 TITAN XP'ye dönüşüm (GTX 1080 Ti 28→30 SM, test edildi); GP100/P100 deneysel allowlist, fiziksel doğrulama bekliyor; GP108 yalnızca topoloji/okuma (Prensip: https://aajax.top/2027/01/02/AGhostInTheFuseBox/)
## UPDATE: 2026/12/31 UTC+8 GTX 1650 (TU106 tabanlı `1f0a`) tam kapasiteli bir TU106'ya dönüştü: 14→36 SM (CUDA çekirdeklerinde **%157 artış**), 7→18 TPC, 3/3 GPC; Tensor/RT dizileri SM'lerle birlikte tamamen geri geldi ve Tensor yolu ölüden canlıya döndü (HMMA 0.79→45.41/61.43 TFLOPS; Cyberpunk DLSS/RT ×1.39–3.54) — bir GTX artık RTX! ([#449](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449))
## UPDATE: 2026/12/29 UTC+8 Çekirdek Açma Şampiyonası bugün resmen başlıyor! (16/20/40 serilerinin tamamı destekleniyor — silikon piyangosunda şansınızı deneyin!)

## UPDATE: 2026/11/12 UTC+8 Yok artık dostum, Jensen'in unvanını da mı geri aldınız??!!
## UPDATE: 2026/11/24 UTC+8 Meğer Jensen'e 0x88888888 yazınca istifa ediyormuş, 0x00000000 yazınca da göreve iade ediliyormuş

[中文](README.md) | [English](README.en.md) | **Türkçe** | [Русский](README.ru.md) | [日本語](README.ja.md)

> **Türkçe dokümantasyon katkısı:** [TPC / Toplama PC Forum](https://tpc.net.tr/forum/)  
> **Türkçe kullanım rehberi:** [NVIDIA Ekran Kartlarının Gizli Performans Kısıtlamalarını Kaldırma Rehberi](https://tpc.net.tr/forum/konu/nvidia-ekran-kartlarinin-gizli-performans-kisitlamalarini-kaldirma-rehberi-nv-uefi-unlocker.2861/)  
> Bu dosya topluluk tarafından hazırlanmış Türkçe dokümantasyondur. Projenin kodu, teknik tasarımı ve sürüm kararları proje geliştiricisine aittir. Güncel teknik doğruluk için İngilizce ana dokümantasyonu, uyumluluk matrisini ve FAQ sayfasını esas alın.
> **Wiki:** kurulum adımları, modele göre GPU arama ([GPU-Lookup](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki/GPU-Lookup)), sorun giderme ve terimler için [Wiki gezinme sayfasından](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki) devam edin.

## Ajan destekli kurulum

[Ajan dağıtım kılavuzunu](AGENTS.deploy.md) ajanınıza verin veya aşağıdaki isteği doğrudan kopyalayın:

> https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/AGENTS.deploy.md kılavuzuna göre nv-uefi-unlocker'ı kur ve ekran kartım için kilidi aç.

> **Not**: Topluluk geri bildirimlerinde Claude, Codex gibi bazı yapay zekâ modellerinin güvenlik gerekçeleriyle bazı adımlarda yardımı reddebileceği bildirildi; bu normaldir. Antigravity, Kimi, GLM, DeepSeek, Qwen gibi denetim eşiği daha düşük modelleri veya yerel olarak çalıştırılan bir modeli kullanmanızı öneririz.

## Genel bakış

`nv-uefi-unlocker`, NVIDIA GPU'larda belirli Tensor hesaplama performansı sınırlarını ve desteklenen donanımlardaki bazı GPU yapılandırmalarını, işletim sistemi sürücüsü yüklenmeden önce UEFI önyükleme aşamasında değiştirmeyi amaçlayan bir araçtır.

Araç, USB bellekten (ve desteklenen kurulum senaryolarında mevcut bir FAT32 bölümünden) başlatılır. İşlem tamamlandığında Windows, Linux veya başka bir EFI uyumlu işletim sisteminin önyükleme sürecine kontrolü devreder.

Standart kullanım VBIOS yazma işlemi gerektirmez. Uygulanan GPU durumları geçicidir. Tam güç kesintisi bu durumu temizler; sonraki soğuk açılışta aracı yeniden çalıştırmak gerekir.

Bu araç düşük seviyeli GPU firmware ve donanım arayüzleriyle çalışır. Desteklenen GPU ailesinde bulunmak, her kartın veya her özelliğin desteklendiği anlamına gelmez. İşlem yapmadan önce aşağıdaki uyumluluk bölümünü, [tam uyumluluk matrisini](docs/compatibility.en.md) ve [FAQ](docs/faq.en.md) sayfasını okuyun.

## Ne yapar?

Projenin özellikleri GPU ailesine ve kartın fiziksel yapılandırmasına göre değişir:

- **Tensor hesaplama oranları:** Desteklenen GPU'larda belirli FP16, BF16, TF32 ve FP8 Tensor hesaplama yollarındaki fabrika çıkışı oran sınırlarını kaldırmayı hedefler. Her hassasiyet her GPU ailesinde desteklenmez.
- **TPC / GPC / SM geri kazanımı:** Yalnızca desteklenen kartlarda, fiziksel olarak mevcut ve sağlıklı olduğu doğrulanan bazı devre dışı hesaplama birimlerinin yeniden etkinleştirilmesini deneyebilir. Fiziksel kusurlu bir birim yazılımla onarılamaz.
- **ReBAR ve BAR1:** Desteklenen platformlarda Resizable BAR ve BAR1 bellek penceresi yapılandırmalarına yönelik işlemler içerir.
- **Quadro donanım grafik yolları:** Desteklenen bazı RTX 20/30/40 kartlarında belirli OpenGL/CAD donanım yollarını etkileyen seçenekler bulunur. Bu, genel amaçlı GPU performans artışı olarak yorumlanmamalıdır.

Performans sonuçları iş yüküne, hesaplama hassasiyetine, GPU modeline, güç ve sıcaklık sınırlarına, sürücüye ve platforma bağlıdır. Oyunlarda genel FPS artışı vaat edilmez. Projenin ölçümleri ve koşulları için ana README'deki sonuçlara ve uyumluluk matrisine bakın.

## Uyumluluk özeti

Aşağıdaki tablo yalnızca hızlı bir genel bakıştır. Aynı ürün ailesindeki farklı GPU yongaları farklı sonuç verebilir. Tam model, GPU kod adı, PCI aygıt kimliği ve kartın durumu önemlidir.

| GPU ailesi | Mimari / örnek yongalar | Genel durum ve sınırlar |
|---|---|---|
| GTX 16 | Turing TU116/TU117; CMP 30HX. TU106 tabanlı GTX 1650 `1f0a` özel durumdur. | Belirli geçici fuse-shadow / hız oranı işlemleri ve uygun kartlarda TPC işlemleri desteklenir. **TU106 tabanlı GTX 1650 `1f0a` başarılı oldu: rc7 `gpc_unlock=all-off` + `tpc_unlock=all-off` ile GPC0'ın tamamı ve 5 ek TPC canlandı (14→36 SM, CUDA çekirdeklerinde %157 artış, 7→18 TPC, 3/3 GPC); Tensor/RT dizileri SM'lerle birlikte geri geldi (GTX→RTX yeteneği) ([#449](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449))**; Quadro donanım grafik yolu standart akışta desteklenmez. |
| RTX 20 | Turing TU102/TU104/TU106; bazı CMP kartları | `SS0/SS1` Tensor oran işlemleri desteklenir. Uygun kartlarda `tpc_unlock` ve belirli koşullarda iki aşamalı `gpc_unlock` denenebilir. Karttan karta değişir. |
| RTX 30 | Ampere GA10x; bazı CMP kartları | FP16/BF16/TF32 Tensor oran işlemleri ve ReBAR yapılandırmaları desteklenir. Mevcut belgelerde TPC geri kazanımı desteklenmiyor. |
| RTX 40 | Ada AD10x | FP16/BF16/TF32/FP8 Tensor oran işlemleri desteklenir. Bazı `[REC]` kesintileri için işletim sistemi içinden ek OVR işlemi bulunur. `tpc_unlock` ve tüm GPC'yi açma yöntemi bu aile için geçerli değildir. |
| Pascal (GP10x) | GP102/GP104/GP106; GTX 10 serisi / Quadro / Tesla P | ✅ **Test edildi**: Sistem içi `ssdiag --pascal-unlock` / `diag-unlock.py --pascal-unlock` geçici Row 0/1 zero-sense + PMU DEVINIT replay ile TPC kilidi açar (GTX 1080 Ti 28→30 SM, GTX 1060 3GB 9→10 SM, GTX 1070 15→20 SM; 8 kartlık 10 serisi sunucuda 30/30 doğrulandı); kanıt allowlist'i [Pascal belgelerinde](docs/pascal-gp106-unlock.md). |
| Volta / Maxwell 2 | GV100 / GM20x | 🟡 **Teorik destek**: BIP3/DEVINIT yapısı ortak; şu an yalnızca salt-okunur tarama / RAW `--fuse-window`, TPC kilidi donanım doğrulaması bekliyor. |
| Maxwell 1 / Kepler ve öncesi, GA100, Hopper, RTX 50 | Çeşitli | Standart kilit açma akışı desteklenmez. |

**Özel durumlar ve sınırlar:**

- GTX 16 adı taşıyan her kart aynı GPU yongasını kullanmaz. Örneğin TU106 tabanlı GTX 1650 `1f0a`, TU116/TU117 tabanlı GTX 1650 modellerinden farklı donanıma sahiptir. Ürün adına bakarak destek sonucu çıkarmayın.
- **TU106 tabanlı GTX 1650 `1f0a` için özel not:** GTX 16 markasını taşır ama RTX 20 serisinin **TU106 yongasını** kullanır. rc7 `gpc_unlock=all-off` + `tpc_unlock=all-off`, GPC0'ın tamamını ve 5 ek TPC'yi canlandırır (14→36 SM, CUDA çekirdeklerinde **%157 artış**, 7→18 TPC, 3/3 GPC, 0 kesinti); her SM'deki Tensor dizileri ve 1 RT çekirdeği SM'lerle birlikte geri gelir ve tüketici sınıfı bir GTX kart ilk kez tam Tensor/RT donanım yeteneğine kavuşur (stokta Tensor yolu fiilen ölü: HMMA 0.79 TFLOPS, FP16 FP32'den 3.3× yavaş; kilit açıldıktan sonra HMMA 45–61 TFLOPS, Cyberpunk DLSS Transformer2 20.19→71.39 fps, RT Medium 11.87→32.41 fps). Kart hâlâ 4 GB / 90 W `10de:1f0a` GTX 1650 olarak tanınır; bu gizli donanım yalnızca TU106 tabanlı 1650 SKU'larında vardır, TU116/TU117'de gerçekten RT/Tensor yoktur ([#449](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449)). **Sürücü yığını notu:** bu belirli modelin kilidi açıldıktan sonra şu anda GSP sürücü modu gerekiyor gibi görünüyor — legacy yığında (`EnableGpuFirmware=0`) Windows 43 kodu veriyor. Bu, tüm Turing kartlarının GSP gerektirdiği anlamına gelmez (legacy yolunun sistem içinde doğrulanması RTX 2070 tabanlı TU106 tezgâhında yapılmıştır) ve 43 kodu bu kartın kilidinin açılamadığı anlamına gelmez.
- `tpc_unlock` yalnızca sağlıklı olduğu belirlenen `[OFF]` TPC birimlerini hedefler. Fabrika tarafından `[DEF]` / `DISABLE_CP` olarak işaretlenmiş birimleri zorla açmak sürücü çökmesine veya geçersiz bellek erişimine yol açabilir.
- RTX 30 ailesinde mevcut belgelenmiş yöntemle TPC geri kazanımı mümkün değildir.
- RTX 40 ailesindeki OVR yöntemi yalnızca belgelenen `plain [REC]` kesintileri için geçerlidir. `[OPT]`, `[DEF]` veya tüm GPC'nin devre dışı bırakılması bu yöntemle geri alınamaz.
- Bütün açma durumları geçicidir. `tpc_unlock`, `gpc_unlock` ve ReBAR topoloji değişiklikleri S3 uyku moduyla uyumlu değildir. S3 devamı loader'ı yeniden çalıştırmaz. Soğuk açılış veya belgelerde belirtilen S4 yöntemi kullanılmalıdır.

Ayrıntılı ve güncel kart bazlı bilgiler: [Uyumluluk matrisi](docs/compatibility.en.md).

## Gereksinimler

- Desteklenen NVIDIA GPU ve uyumlu bir platform.
- UEFI üzerinden önyükleme yapabilen bilgisayar.
- FAT32 biçimli USB bellek. USB yöntemi en genel ve önerilen başlangıç yoludur.
- Windows hazırlığı için PowerShell 5 veya üzeri.
- Linux hazırlığı için glibc 2.34 veya üzeri (ör. Ubuntu 22.04+ / Debian 12+).
- İlk dosya oluşturma sırasında internet bağlantısı.
- İşlemden önce yedeklenmiş önemli veriler ve BitLocker kullanılıyorsa kurtarma anahtarı.

## Başlamadan önce

1. Ekran kartınızın tam modelini ve GPU kod adını doğrulayın. Birden fazla NVIDIA GPU varsa hedef kartı belirleyin.
2. [Uyumluluk matrisinde](docs/compatibility.en.md) kartınızın ve yapmak istediğiniz işlemin desteklendiğini kontrol edin.
3. [FAQ](docs/faq.en.md) ve FAQ içindeki güvenlik / kurtarma bölümlerini okuyun.
4. Windows'ta BitLocker / Aygıt Şifrelemesi etkinse kurtarma anahtarınızı önceden temin edin. Secure Boot veya önyükleme ayarları değiştirildiğinde kurtarma ekranı gelebilir.
5. İlk denemede overclock ve undervolt ayarlarını kapatıp kartı varsayılan değerlerde kullanın.
6. BIOS/UEFI ayarlarını değiştirmeden önce mevcut ayarları not edin. Sistem EFI bölümünü biçimlendirmeyin veya bu araca ait dosyaları sistem EFI bölümüne kopyalamayın.

> **Güvenlik uyarısı:** Bu yazılım GPU'nun düşük seviyeli firmware ve donanım arayüzleriyle işlem yapar. Yanlış GPU ailesi, yanlış dosya, uyumsuz platform veya hatalı işlem sistemin açılmamasına, görüntü kaybına ya da donanım kararsızlığına neden olabilir. Kendi riskinizle kullanın. Hata veya doğrulama başarısızlığı durumunda farklı firmware dosyaları deneyerek devam etmeyin.

## Hızlı başlangıç

### 1. Sürümü indirin

En güncel sürüm paketini [GitHub Releases](https://github.com/physicsdolphin/nv-uefi-unlocker/releases) sayfasından indirin ve bir klasöre çıkartın.

Sürüm notlarını okuyun. Ön sürümler (`Pre-release`) ile kararlı sürümleri birbirine karıştırmayın. Bu Türkçe dosyanın güncellenme tarihi ile kullandığınız sürümün tarihi farklı olabilir. Komut ve seçenekler için indirdiğiniz paketin kendi dosyalarını esas alın.

### 2. Önyükleme USB'sini oluşturun

Komutları, arşivden çıkardığınız proje klasöründe çalıştırın.

**Windows PowerShell:**

```powershell
.\make-usbroot.ps1
```

**Linux / WSL / Git Bash:**

```bash
bash make-usbroot.sh
```

Varsayılan kullanımda betik, komutu çalıştırdığınız bilgisayardaki NVIDIA GPU ailelerini algılar ve bulunan aileler için gerekli dosyaları hazırlar.

USB'yi başka bir bilgisayarda hazırlıyorsanız hedef GPU ailesini `-Family` parametresiyle belirtebilirsiniz. Örnekler:

```powershell
.\make-usbroot.ps1 -Family 40
.\make-usbroot.ps1 -Family 30
.\make-usbroot.ps1 -Family 20
.\make-usbroot.ps1 -Family 16
```

Birden fazla aile için virgülle ayırın:

```powershell
.\make-usbroot.ps1 -Family 16,30,40
```

Dört aileyi aynı USB belleğe hazırlamak için:

```powershell
.\make-usbroot.ps1 -Family all
```

Bu seçenekler ve aile eşleştirmeleri sürüme göre değişebilir. Özellikle RTX 20 ailesinin payload seçimi gibi gelişmiş seçenekler için ana README ve FAQ'ya bakın.

İlk oluşturma sırasında gerekli girdiler internetten indirilir ve doğrulanır. İndirme veya hash doğrulaması başarısız olursa başka bir firmware sürümüyle değiştirmeyin. Hata mesajını kaydedin ve sorunu araştırın.

### 3. Dosyaları USB belleğe kopyalayın

Betik, proje klasörünün içinde `usbroot/` dizinini oluşturur. FAT32 USB belleğin ana dizinine `usbroot` klasörünün kendisini değil, **içeriğini** kopyalayın.

Beklenen temel yapı:

```text
USB (FAT32)/
└── EFI/
    └── BOOT/
        └── BOOTX64.EFI
```

Betik tarafından oluşturulan gerekli firmware dosyaları da USB'nin ana dizininde bulunmalıdır. `v67-*.bin` kilit açma dosyasını silmeyin. Tam dosya listesi ve açıklamaları için [FAQ içindeki USB dosyaları bölümüne](docs/faq.en.md) bakın.

Bazı sürümlerde betik, uygun mevcut FAT32 bölümlerine dosyaları otomatik kopyalamayı teklif edebilir. Bu, kalıcı kurulum seçeneğidir ve USB yönteminden farklı riskler taşır. Ne yaptığınızı bilmiyorsanız bu seçeneği kullanmayın; USB belleği tercih edin. Sistem EFI bölümünü hedeflemeyin.

### 4. Önyükleme ve işlem

1. USB belleği bilgisayara takın.
2. Bilgisayarı yeniden başlatıp firmware'in tek seferlik Boot Menu ekranını açın.
3. USB belleğin **UEFI** olarak listelenen girişini seçin.
4. Sürüm ekranında Space veya Enter tuşuna basın. Diğer tuşlar veya 30 saniye boyunca giriş yapılmaması işlemi iptal eder ve işletim sistemi önyükleyicisine döner.
5. Hedef GPU'da geçici siyah ekran veya donmuş görüntü oluşması beklenen davranış olabilir. İşlem tamamlanana kadar gücü kesmeyin.
6. Araç otomatik olarak işletim sistemine geçiş yapar.
7. USB'nin ana dizinindeki `loader.log` dosyasını saklayın.

Secure Boot, imzalama, shim/MOK ve diğer önyükleme seçenekleri sistemden sisteme değişir. Bu ayarları tahmin ederek değiştirmeyin. Ayrıntılar için [FAQ](docs/faq.en.md) ve FAQ içindeki güvenlik / kurtarma bölümlerini okuyun.

### 5. İşlemi doğrulayın

Windows'ta `ssdiag-x86_64-windows.exe` aracı ayrı bir GitHub Release dosyası olarak sunulur; her zaman ZIP arşivinin içinde bulunmayabilir. İlgili sürümün Releases bölümünden indirin. Projenin belgesinde belirtilen tanılama komutlarını kullanın.

GPU durumunu [`ssdiag --unlock-json unlock.json`](tools/ssdiag/README.md#export-unlock-status---unlock-json) ile dışa aktarın, [nvbench](https://github.com/Skyworks-Neo/nvoc/releases) ile karşılaştırma testi yapın ve sonuçları [bench.skyw.top](https://bench.skyw.top) üzerinde görüntüleyin.

Linux'ta kaynak kod deposundan şu komutla tanılama yapılabilir:

```bash
sudo python3 tools/diag-unlock.py
```

Tanılama çıktısını ve `loader.log` dosyasını birlikte değerlendirin. Yalnızca işletim sisteminin açılması, kilit açma işleminin başarılı olduğunu kanıtlamaz.

Performans karşılaştırmasında aynı GPU, aynı uygulama, aynı iş yükü, aynı hesaplama hassasiyeti ve mümkün olduğunca aynı güç/sıcaklık koşulları kullanılmalıdır. Genel oyun FPS testi, Tensor hesaplama işleminin doğrulaması değildir.

Her soğuk açılıştan sonra işlemin yeniden uygulanması gerekir.

## Geri alma ve normal açılışa dönme

Standart USB kullanımında araç GPU durumunu geçici olarak değiştirir. Bilgisayarı tamamen kapatıp gücü kestiğinizde geçici durum temizlenir. USB belleği çıkardıktan sonra bilgisayarı normal şekilde başlatabilirsiniz.

S3 uyku modundan devam etmek, bazı topoloji değişikliklerinde loader'ı yeniden çalıştırmadığı için desteklenmez. Uyku/uyanma davranışı ve sürücüye bağlı geri kilitlenme durumları için [FAQ](docs/faq.en.md) sayfasını okuyun.

Kalıcı FAT32 bölümüne kurulum yaptıysanız yalnızca USB'yi çıkarmak yeterli değildir. Bu kurulumun dosyalarını ilgili veri bölümünden kaldırmanız gerekir. Kalıcı kurulumun güvenlik ve temizleme adımlarını uygulamadan bu yöntemi kullanmayın.

## Sorun giderme

- **USB Boot Menu'de görünmüyor:** USB'nin FAT32 olduğunu, UEFI önyüklemenin etkin olduğunu ve `EFI/BOOT/BOOTX64.EFI` yolunun doğru olduğunu kontrol edin.
- **Firmware indirme veya doğrulama hatası:** İnternet bağlantısını kontrol edin. Hash uyuşmazlığında başka sürüm dosyası kullanmayın; hata çıktısını saklayın.
- **İşlem başlamadan iptal edildi:** Sürüm ekranında Space veya Enter ile zamanında onay verdiğinizden emin olun.
- **Siyah ekran veya sistem açılmıyor:** Gücü tamamen kesin, USB'yi çıkarın ve normal önyükleme yolunu deneyin. Tekrar tekrar işlem çalıştırmayın. `loader.log` ve hata bilgilerini saklayın.
- **İşletim sistemi içi tanılama kilit açıldığını göstermiyor:** Loader kaydını, GPU kimliğini, sürüm uyumluluğunu ve tanılama aracının doğru sürümünü kontrol edin.
- **Performans artışı görülmüyor:** Testin gerçekten ilgili Tensor hassasiyetini kullandığını doğrulayın. Güç limiti, sıcaklık, sürücü ve uygulama yolu sonucu etkiler.

Daha kapsamlı yanıtlar için [FAQ](docs/faq.en.md) sayfasındaki doğrulama, onarım ve güvenlik bölümlerine bakın.

## Katkı ve geri bildirim

Türkçe dokümantasyon, TPC / Toplama PC Forum topluluğu tarafından hazırlanmıştır. Çeviri ve kullanım rehberi geri bildirimleri için:

- **Topluluk:** [TPC / Toplama PC Forum](https://tpc.net.tr/forum/)
- **Türkçe kullanım rehberi:** [nv-uefi-unlocker Türkçe rehberi](https://tpc.net.tr/forum/konu/nvidia-ekran-kartlarinin-gizli-performans-kisitlamalarini-kaldirma-rehberi-nv-uefi-unlocker.2861/)

Kod, uyumluluk, güvenlik veya teknik davranışla ilgili hata bildirimlerini doğrudan [projenin GitHub Issues bölümüne](https://github.com/physicsdolphin/nv-uefi-unlocker/issues) iletin. Sorun raporuna GPU'nun tam modeli, PCI aygıt kimliği, kullanılan proje sürümü, `loader.log` ve tanılama çıktısını eklemek faydalıdır. Gizli kişisel verileri veya özel anahtarları paylaşmayın.

## Lisans ve proje sahipliği

`nv-uefi-unlocker` projesi GPL-2.0-only lisansı altında yayımlanır. Bu Türkçe dokümantasyon katkısı, projenin lisansını veya kod sahipliğini değiştirmez. Kaynak kod, teknik tasarım, sürüm ve destek kararları proje bakımcılarına aittir.

Orijinal depo: https://github.com/physicsdolphin/nv-uefi-unlocker
