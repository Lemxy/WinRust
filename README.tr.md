<p align="center"><img src="assets/logo.svg" alt="WinRust" width="140"></p>

<h1 align="center">WinRust</h1>

<p align="center"><b>Windows'un omuzundaki yükleri kaldırın</b><br>Görev çubuğu, Dosya Gezgini, Dosya Arama ve Görev Yöneticisi Rust ile yeniden geliştirildi: yerel, küçük ve hızlı.</p>

<p align="center">
  <a href="https://github.com/Lemxy/WinRust/releases/latest"><img src="https://img.shields.io/github/v/release/Lemxy/WinRust?style=for-the-badge&logo=github&label=release&color=B7410E" alt="Son sürüm"></a>
  <a href="https://github.com/Lemxy/WinRust/releases"><img src="https://img.shields.io/github/downloads/Lemxy/WinRust/total?style=for-the-badge&label=downloads&color=0078D4" alt="İndirmeler"></a>
  <a href="https://github.com/Lemxy/WinRust/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/Lemxy/WinRust/build.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=build" alt="Derleme"></a>
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-join-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord"></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?style=flat-square" alt="Windows 10 | 11 x64">
  <img src="https://img.shields.io/badge/made%20with-Rust-B7410E?style=flat-square&logo=rust&logoColor=white" alt="Rust ile geliştirildi">
  <img src="https://img.shields.io/badge/no-.NET%20%C2%B7%20Electron-6E5494?style=flat-square" alt=".NET veya Electron yok">
  <img src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-555?style=flat-square" alt="Lisans">
  <a href="https://github.com/Lemxy/WinRust/stargazers"><img src="https://img.shields.io/github/stars/Lemxy/WinRust?style=flat-square&logo=github&color=E3B341" alt="Yıldızlar"></a>
</p>

<p align="center">
  <a href="https://github.com/Lemxy/WinRust/releases/latest"><b>⬇ WinRust.exe dosyasını indir</b></a> ·
  <a href="#kurulum">Kurulum</a> ·
  <a href="#neler-kurulur">Bileşenler</a> ·
  <a href="#topluluk">Topluluk</a> ·
  <a href="https://discord.gg/5H4r7kBsxP">Discord</a>
</p>

<p align="center"><a href="README.md">English</a> | <a href="README.ru.md">Русский</a> | <a href="README.ja.md">日本語</a> | <a href="README.pt-BR.md">Português (Brasil)</a> | <a href="README.zh.md">简体中文</a> | <b>Türkçe</b></p>

![Ruby temasındaki WinRust görev çubuğu ve ayar menüsü](docs/screenshots/taskbar.webp)

> [!WARNING]
> **ÖNEMLİ UYARI.**
> WinRust, Windows Arama hizmetini kapatır, görev çubuğunu gizler ve Explorer'ın yerine kabuk olarak geçebilir. Çalıştırılabilir dosya kod imzalı değildir; bu nedenle SmartScreen uyarı gösterebilir. Kurulumdan önce bir geri yükleme noktası oluşturulur. Yine de önce yedek bir bilgisayarda veya sanal makinede deneyin.

## Neden WinRust?

| Hızlı | Hafif | Yerel |
|---|---|---|
| Bir klasör penceresi 420 ms yerine 60 ms'de açılır; tüm C: sürücüsünde arama 45 ms sürer ([ölçümler](#performans-ölçümleri)). | Tüm kabuk 46 MB bellek kullanırken `explorer.exe` 366 MB kullanmıştır. | Küçük Win32 programları; .NET veya Electron yok. |

| Geri alınabilir | Özelleştirilebilir | Toplulukla birlikte |
|---|---|---|
| Değiştirilen her değer saklanır ve kaldırma sırasında geri yüklenir. | Sekiz görünüm, istediğiniz renk ve ekranın istediğiniz kenarında görev çubuğu. | Yardım ve fikirler için [Discord](https://discord.gg/5H4r7kBsxP). |

## Ekran görüntüleri

| Çalıştır (Win+R) | Dosya yöneticisi |
|---|---|
| ![Son komutları gösteren Çalıştır penceresi](docs/screenshots/run.webp) | ![Ruby temasındaki rust-explorer](docs/screenshots/explorer.webp) |

**Görev Yöneticisi**

![Görev Yöneticisi](docs/screenshots/task-manager.webp)

## Kurulum

1. [Son sürümden](https://github.com/Lemxy/WinRust/releases/latest) `WinRust.exe` dosyasını indirin (Windows 10/11, x64).
2. Yönetici olarak çalıştırın.
3. **Express (recommended)** seçeneğini seçip **Install** düğmesine basın. Arama, Görev Yöneticisi, görev çubuğu, Ayarlar, disk analizi ve fotoğraf görüntüleyici kurulur; hiçbir şey kaldırılmaz ve Explorer yerinde kalır. Bileşenleri kendiniz seçmek için **Custom (advanced)** kullanın. `rust-explorer`, Windows Explorer kabuğunun yerini alır; aynı seçenek görev çubuğu satırındaki dişlinin altındaki **Replace Explorer** anahtarında da bulunur. Bileşenler uygun sırayla kurulur. Biri başarısız olursa diğerleri devam eder ve sonuçlar son sayfada listelenir.

**Önce deneyin:** Henüz hiçbir bileşen kurulu değilken ilk sayfada **Try for 15 minutes without installing** seçeneği vardır; yüklemeden önce 15 dakika bi bak bakalım. Görev çubuğu, Başlat ve hızlı ayarlar geçici klasörden çalışır; süre dolunca kapanır ve Windows görev çubuğu geri gelir. Kurulum yapılmaz.

Windows Arama hizmeti bulunmayan sadeleştirilmiş bir Windows sürümünde bu adım uyarıyla atlanır; kurulumun tamamı başarısız olmaz.

UAC, **başka bir yöneticinin** parolasını isterse kullanıcıya özgü ayarlar (başlangıç girdileri, zamanlanmış görevler, PowerShell profili ve arama izinleri) yine oturum açmış kullanıcıya uygulanır. Kurucu bu kullanıcıyı belirleyemezse değişiklik yapmadan durur.

**Otomatik güncellemeler:** İlk kurulumdan sonra `WinRust-update` zamanlanmış görevi (SYSTEM olarak, UAC istemi olmadan) açılışta ve günde bir kez son sürümü denetler. Yeni `WinRust.exe` dosyasını ve sürümde ayrı sunulan programları indirir; proje anahtarıyla imzalanmış manifestoya göre doğrular. Değiştirilmiş veya imzasız sürümü reddeder. Yalnızca kurulu bileşenler güncellenir. Çalışan program yeni sürüme bir sonraki açılışında geçer. Günlük: `%ProgramData%\plugin-launcher\install.log` (`autoupdate:` satırları). Kapatmak için Görev Zamanlayıcı'da `WinRust-update` görevini devre dışı bırakın; **WinRust'u kaldır** programı siler.

**Elle güncelleme:** Son sürümün `WinRust.exe` dosyasını yönetici olarak açın ve Express kartındaki **Update** düğmesine basın veya Custom seçeneğini kullanın. Var olan `rust-explorer` seçimi korunur; ayarlarınız ve saklanan Windows değerleri yerinde kalır.

Kurucunun köşesindeki dil menüsünde English, Русский, 日本語, Português (Brasil), 简体中文, Čeština bulunur. Çekçe çevirisi olmayan metinler İngilizce gösterilir. Aynı dil seçimi çubuktaki dişlinin altında (**Bar settings → Language**) ve rust-settings uygulamasının Kişiselleştirme sayfasında (**Interface language**) yer alır. Seçim `%ProgramData%\WinRust\lang.txt` dosyasına (`en`, `ru`, `ja`, `pt`, `zh`, `cs`) yazılır. Çalışan WinRust programları yeniden başlatılmadan yaklaşık bir saniye içinde yeni dile geçer; açılışta oluşturulan menü ve sütun başlıkları gibi bazı metinler pencere yeniden açılınca güncellenir.

## Kaldırma

- Kurucunun ilk sayfasındaki **WinRust'u kaldır** tüm değişiklikleri geri alır; Windows Arama, görev çubuğu, Explorer ve hizmetler geri gelir.
- Kurucu yoksa (örneğin antivirüs sildiyse) **Ayarlar → Uygulamalar → Yüklü uygulamalar → WinRust → Kaldır** aynı işlemi yapar.
- Tek bileşen için `plugin-launcher uninstall <plugin>` komutunu kullanın ([Komut satırı](#komut-satırı)).
- **Görev çubuğu veya masaüstü görünmüyorsa:** Ctrl+Alt+Del → Görev Yöneticisi → Yeni görev çalıştır → `explorer.exe` yolunu izleyin; ardından kurucuda **WinRust'u kaldır** seçeneğini kullanın.

Kaldırma sırasında `rust-explorer`, kurulumdan önce saklanan hizmet başlangıç değerlerini ve svchost gruplama eşiğini geri yükler. Başlangıç ayarı değiştirilen hizmetler de değişiklik öncesinde çalışıyor veya durmuş olmalarına göre eski durumlarına döner. Eski kurulumlar yalnızca kaydetmiş oldukları değerleri geri yükleyebilir.

## Neler kurulur?

| Bileşen | Sağladıkları | Windows'ta değiştirdikleri |
|---|---|---|
| **rust-search** | Tüm NTFS sürücülerinde dosya arama (Alt+Space). topbar ile Win+R, komut geçmişi ve Tab ile klasör tamamlama içeren Çalıştır modunu açar; Ctrl+Shift+Enter yönetici olarak çalıştırır. Win+S de aramayı açar. Dosyaların üzerinde anlık sonuçlar görünür: hesap makinesi (`2+2*2`, Enter ile kopyalama), Windows araçları ve ayarları, `kill <ad>` ile program sonlandırma ve mod komutları. Başlat'ın üstüne sabitlenen **mod mağazası** (`mods` yazarak da açılır), WinRust mod dilindeki topluluk modlarını sunar: kısayollar, arama komutları, zamanlayıcılar, pencere/pil/pano olayları, çubuk araçları ve metin genişletmeleri. Modlar izinleri kurulum öncesinde gösterilen bir sandbox içinde çalışır; incelenip imzalananlar **✓ Checked by a moderator** etiketi taşır ([kendi modunuzu yapın](mods/README.md)). | Windows Arama hizmetini kapatır, SearchHost.exe'yi engeller ve görev çubuğundaki arama kutusunu gizler. |
| **rtaskmgr-win32** | Ctrl+Shift+Esc ile açılan Görev Yöneticisi ve **rs-du** disk temizleyici. **Speed** sayfasında isteğe bağlı, geri alınabilir seçenekler bulunur: Game/Work profilleri (arka plan hizmetlerini durdurma, başlatıcı ve eşitleme uygulamalarını kapatıp geri açma; Game sırasında CPU çekirdeğini meşgul eden arka plan programlarını verimlilik moduna alma), bellek standby önbelleğini elle veya topbar çalışırken otomatik temizleme, Windows Başlat/Widgets/Phone Link işlemlerini engelleme, üçüncü taraf güncelleyiciler yerine haftalık `winget upgrade`, derleme önbellekleri ve oyun kitaplıkları için Defender istisnaları, NTFS son erişim ve 8.3 adlarını kapatma, reklam engelleyen hosts dosyası, Store uygulamalarının arka plan çalışmasını ve eşler arası güncelleme paylaşımını kapatma, başlangıç gecikmesini kaldırma, sanallaştırma tabanlı güvenlik/bellek bütünlüğünü kapatma (oyunları hızlandırabilir fakat çekirdek korumasını zayıflatır; önce onay ister). **Startup**, oturum açma ve açılış görevlerini, üçüncü taraf otomatik hizmetleri ve Windows açılış günlüğüne göre gecikmelerini listeler. **What's slow** sürücü süresi (DPC/kesme), yanıt vermeyen pencereler, yavaş disk ve açılış sürelerini gösterir. | Sistem dosyasına dokunmadan `taskmgr.exe` çağrılarını bu uygulamaya yönlendirir. Kaldırma, etkinleştirilmiş değişiklikleri geri alır. |
| **topbar** | Windows 11 tarzı çubuk: pencereler, saat, ses, menüler ve Explorer olmadan açılır bildirimler. Arama, Görev Görünümü ve dişli gizlenebilir; geniş arama alanı, metin boyutu ve dokunmatik klavye düğmesi ayarlanabilir. Uygulama sırası ortalanabilir; her ekranın çubuğu yalnızca kendi pencerelerini gösterebilir; birden fazla pencere için tıklamayla önizleme, PrtSc ile bölge yakalama, Alt+Tab üzerine gelme ve mağaza afişini kapatma vardır. Bildirime tıklamak tam metni gösterir; ağ listesinde VPN düğmesi bulunur. | Windows görev çubuğunu gizler. **reshell** ile Win+Ctrl+1/2/3 ve Win+` masaüstleri değiştirir (Win+1..9 çubuktaki uygulamaları açar); Win+D masaüstünü, Win+I Ayarlar'ı, Win+E dosya yöneticisini açar; çubuk çökerse Windows görev çubuğunu geri getirir. **rs-du** ve PowerShell profiline `zoxide`, `grep`=rg, `ll`=eza, `cat`=bat bloğu kurulur (araçlar yoksa etkisizdir). Dişli veya sağ tık menüsündeki **Bar settings**, tema/renk/saydamlık, kayıtlı görünümler, konum/boyut/otomatik gizleme, düğmeler, pencereler/bildirimler, dil ve sıfırlama bölümlerini açar. Değişiklikler hemen uygulanır; oklar, Enter, Tab ve Esc ile gezinilebilir. Uygulama düğmeleri sürükleyerek sıralanır. Başlat uygulamaları klasörlerine göre gruplar, sabitlenenleri üstte tutar. Geniş arama alanına doğrudan yazılır. CPU/bellek araçları, diğer ekranların kendi tepsi simgeleri ve pencereyi orta fare tuşuyla sürükleyip sonraki ekrana taşıma da vardır. |
| **rust-explorer** | Sekmeli dosya yöneticisi. Sol panelde masaüstü Geri Dönüşüm Kutusu, WSL ve OneDrive; Terminal/VS Code ile açma, isteğe bağlı tek pencerede klasörler, telefonlara dosya kopyalama. SSD'lerde çoklu dosya kopyalayıcı (büyük dosyalarda tampon kullanmadan, durum satırında ilerleme), tüm çekirdekleri kullanan **Compress to ZIP** ve ZIP/7z için **Extract here**; kendi ZIP motoru sayesinde `.zip` klasör gibi açılır. Diğer uygulamalardaki “Klasörde göster”, İndirilenler/Belgeler/Masaüstü/Resimler/Müzik/Videolar ve sabitlenen klasörlerde dosyayı seçer (pencere açık olmasa da). Fare geri/ileri düğmeleri çalışır. Masaüstü sağ tık menüsünden simge ve metinleri gizleme/ölçekleme, Ekran ayarları/Kişiselleştirme; masaüstü ve klasör menülerinden o konumda yönetici olarak cmd/PowerShell; taşınabilir aygıtlar altında telefon/kamera dosyalarını görüntüleme. **topbar gerektirir.** | Klasörler ve sürücüler bu yöneticide açılır; **Explorer kabuk olmaktan çıkar** (topbar çalışmazsa kendiliğinden geri gelir). Yeni kurulumlarda, değerler yedeklenebiliyorsa InventorySvc ve DoSvc başlangıç ayarları ile svchost gruplama eşiği değiştirilir. |
| **rust-explorer-app** | Normal Windows görev çubuğuyla birlikte çalışan bağımsız dosya yöneticisi; Başlat'ta “WinRust Explorer” olarak görünür. topbar gerekmez. Custom → Extras bölümündedir. | Dosya ve kısayol dışında bir şey değiştirmez. |
| **wiztree** | Başlat'ta “WinRust Disk” adlı disk kullanım haritası. | Dosya ve kısayol dışında bir şey değiştirmez. |
| **photoview** | Şimşek McQueen'den bile hızlı fotoğraf görüntüleyici. | “Birlikte aç” listesine eklenir; varsayılan uygulama olmaz. |
| **rust-settings** | Rust ile Ayarlar: ekran çözünürlüğü/yenileme hızı ve sürükleyerek ekran yerleşimi, ses ve uygulama başına ses/aygıt, güç planı, sürücü alanı, gece ışığı, ağ bağdaştırıcıları, her bağdaştırıcıda Wi-Fi (parola veya 802.1X), VPN/proxy, mobil erişim noktası (ad/parola), Bluetooth ve dosya aktarımı, uygulamalar, Windows Update, disk temizleme, tema ve hakkında. **Right-click menu** sayfası programların eklediği sağ tık öğelerini geri alınabilir biçimde kapatır (dosya yöneticisi yeniden başlayınca uygulanır). Bağdaştırıcı başına gönderilen/alınan veri ve uygulama boyutu/kurulum tarihi de gösterilir. | Dosya ve kısayol dışında bir şey değiştirmez. Win+I ve çubuk menüleri Windows Ayarlar yerine bu pencereyi açar; birkaç nadir sayfa sistem ayarlarında açılır. |
| **debloat** | Telemetri, tanılama, Copilot, Recall, Başlat reklamları ve Edge'in arka plan çalışmasını kapatır. | Hizmetler ve kayıt defteri ilkeleri değişir; eski değerler kaydedilip kaldırma sırasında geri yüklenir. **Yalnızca komut satırı:** `install debloat --yes`. |
| **purge** | Tiny11 benzeri biçimde Clipchamp, Haberler, Hava Durumu, Xbox katmanları, Teams, Cortana, Widgets, Skype ve diğer paket uygulamaları ve telemetri görevlerini siler. | **GERİ ALINAMAZ.** Uygulamalar tüm kullanıcılardan ve Windows imajından kaldırılır; Store, Ayarlar, Başlat ve çalışma zamanı bileşenleri kalır. Önce yalnızca listeleyen `purge.exe` dosyasını çalıştırın. **Yalnızca komut satırı:** `install purge --yes` (OneDrive ve Edge için `purge.exe --apply --onedrive --edge`). |

`purge` dışındaki değişiklikler geri alınabilir; kaldırma önceki değerleri geri yükler.

## Görünümler

Çubuğun solundaki dişli **Bar ayarları** penceresini açar. **Temalar** sayfasında seçilen görünüm çubuğa, `rust-explorer` dosya yöneticisine ve Alt+Space arama penceresine hemen uygulanır.

| Görünüm | Görünüşü |
|---|---|
| **Normal** | Altta Windows 11 mavisi çubuk. |
| **Terminal** | Siyah üzerinde yeşil, Consolas yazı tipi ve köşeli çerçeve. |
| **Floating dock** | Ortada kapsül biçimli çubuk; tam ekran pencereye yer açmak için kaybolur, alt kenardan geri gelir. |
| **Tiling** | Üstte ince, amber vurgulu, yuvarlak çubuk. “Tile the windows” açık pencereleri yan yana dizer. |
| **White road** | Açık fildişi ve altın rengi; çubuk, panelleri ve rust-settings arkasında hafif geometrik üçgenler. |
| **Ruby** | Parlak yakut vurgulu koyu bordo; yukarıdan aşağıya yumuşak geçiş ve hafif parlaklık. |
| **Windows 98** (BETA) | Lacivert vurgulu klasik gri, köşeli çerçeve ve Tahoma. Şimdilik yalnızca renkler, köşeler ve yazı tipi; üç boyutlu kabartma yok. |
| **Windows 7** (BETA) | Beyaz metinli Aero benzeri cam mavisi. |

Ayarlar penceresinde çubuğun konumu (alt, üst, sol, sağ), simge boyutu ve otomatik gizlenmesi de ayarlanır. Yan çubuk yalnızca simgeleri gösterir, paneller yanında açılır. Ctrl+Alt+T açık pencereleri döşer. Seçim `%ProgramData%\WinRust\style.txt` dosyasında saklanır.

## Performans ölçümleri

Tek bir bilgisayarda birer kez yapılan ölçümler (Windows 11 IoT Enterprise 10.0.26300, RTX 4060 Laptop, NTFS). Bunları laboratuvar sonucu değil, yaklaşık büyüklük karşılaştırması olarak değerlendirin.

| İşlem | Windows | WinRust | Fark |
|---|---:|---:|---|
| Dosya arama (`rust-search` tüm C: / `dir /s` tek klasör) | 8.340 ms | 45 ms | **185×**, %99,5 hızlı |
| Aynı arama / `Get-ChildItem -Recurse` | 16.200–28.600 ms | 45 ms | **360–636×**, %99,7–99,8 hızlı |
| Klasör penceresi açma (5 denemenin ortancası) | 420 ms | 60 ms | **7×**, %86 hızlı |
| Kabuk belleği (topbar + rust-explorer + rs-shell + reshell / explorer.exe) | 366 MB | 46 MB | **8×**, %87 az |
| Arama indeksi (53 MB) dâhil bellek | 366 MB | 99 MB | **3,7×**, %73 az |
| Dosya yöneticisi ikili dosyası (ZIP ve 7z dâhil) | 3.280 KB | 1.179 KB | **2,8×**, %64 küçük |
| Görev Yöneticisi ikili dosyası | 5.791 KB | 954 KB | **6×**, %84 küçük |
| Çubuğun boşta CPU kullanımı (tek çekirdek yüzdesi) | %0,00–0,10 | %0,05–0,10 | Explorer ile benzer |
| 5.000 küçük dosya kopyalama (~160 MB; IFileOperation / kendi kopyalayıcısı) | 16,3 sn | 2,3 sn | **7×**, %86 hızlı |
| Tek 1 GB dosya kopyalama | 0,58 sn | 0,60 sn | Benzer |
| 5.000 dosyayı ZIP yapma (`Compress-Archive` / rust-explorer) | 48,4 sn | 0,75 sn | **64×**, %98 hızlı |

Özetle, bu boyut ve hız testlerinde **%64–99 daha hızlı veya küçük**; boşta CPU ve tek büyük dosya kopyalamada sonuçlar benzerdir. Karşılaştırmanın sınırları: `rs` hazır MFT indeksini arar ve bunun için 53 MB bellek kullanır; `dir` ile PowerShell diski baştan tarar. Test sırasında explorer.exe pencereleriyle birlikte çalıştığından bellek kazanımı biraz yüksek görünür. Windows Arama ve yerleşik Görev Yöneticisi karşılaştırılmadı. Kopyalama ve ZIP testleri (`cargo test -p rust-explorer --release bench -- --ignored`) yeni yazılan veriler üzerinde birer kez yapıldı; iki taraf da bellek önbelleğinden okudu. WinRust ZIP dosyası her dosyayı kendi çekirdeğinde sıkıştırdığı için biraz daha büyüktü (0,9 MB / 0,7 MB).

### Arka plan yükü

Aynı bilgisayarda v0.5.7 olay temelli düzenlemesinden önce ve sonra sürekli çalışan programlar: boşta duran masaüstünde 60 saniye boyunca CPU süresi (`TotalProcessorTime`), özel bellek ve açık tanıtıcılar. “Önce”, değişiklikten hemen önceki kurulu sürümdür.

| Program | Önce boşta CPU | Sonra boşta CPU | Önce özel bellek | Sonra | Önce tanıtıcı | Sonra |
|---|---:|---:|---:|---:|---:|---:|
| topbar | 6,3 ms/sn (çekirdeğin %0,63'ü) | 0,5 ms/sn (%0,05) | 9,2 MB | 7,7 MB | 459 | 426 |
| rs-launcher (gizli Alt+Space) | 6,3 ms/sn (%0,63) | 0 | 12,7 MB | 1,4 MB | 800 | 110 |
| rs-shell | 2,1 ms/sn (%0,21) | 0 | 1,2 MB | 1,3 MB | 95 | 102 |
| rs (arama indeksi hizmeti) | 0 | 0,26 ms/sn | 59,6 MB | 56,7 MB | 70 | 70 |

Değişiklikler: Çubuk, pencereleri saniyede iki kez listelemek yerine pencere olaylarını izler ve arka planı her karede yeniden çizmez. `rs-launcher` artık tüm işlem listesini iki saniyede bir yenilemez; `rs-shell` de `reg.exe` başlatıp işlem anlık görüntüleri almaz. Yukarıdaki boşta CPU satırı bu çalışmadan önce farklı bir yöntemle ölçülmüştü.

## Topluluk

<p align="center"><a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-WinRust%20community-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord" height="42"></a></p>
<p align="center">Sorular, destek, fikirler ve kurulumlarınız için geliştiriciyle ve diğer kullanıcılarla Discord'da İngilizce veya Rusça konuşabilirsiniz.</p>

- **Hata buldunuz veya özellik mi istiyorsunuz?** [Issue açın](https://github.com/Lemxy/WinRust/issues/new). Windows sürümünüzü ve kurulu bileşenleri belirtin; sorun kurucudaysa `%ProgramData%\plugin-launcher\install.log` dosyasının sonunu ekleyin. İngilizce veya Rusça yazabilirsiniz.
- **Pull request'ler kabul ediliyor.** PR başına tek düzeltme ya da özellik gönderin; derleyip `cargo test --workspace` ile test edin. Çok sayıda değişikliği karıştıran büyük PR'lerin incelenmesi zorlaşır ve kapatılabilir. *Katkı sağlamaktan korkmayın!*
- **Çeviriler** kodun içinde, `common/` altındaki `t!` / `tf!` makrolarında yer alır. Yeni bir dil eklemek, onu bu yapıya ve her metne eklemeyi gerektirir.

---

## Geliştiriciler için

### Proje yapısı

```text
src/            kurucu (plugin-launcher.exe)
  main.rs       PLUGINS tablosu: adlar, metinler, kurulum/kaldırma ikilisi, simgeler
  install/      her bileşenin yaptığı değişiklikler ve geri alma kodu
  cli.rs, ui.rs aynı kurulum işlevlerini kullanan komut satırı ve pencere
common/         winrust-common: dil seçimi (t!/tf!), UI temaları ve paletler,
                reg.exe çıktısı ayrıştırıcısı, NTFS MFT okuyucusu
plugins/        her bileşenin ayrı crate'i
ReShell/        reshell: masaüstü kısayolları ve topbar güvenlik ağı
payload.txt     kurucuya gömülen exe'ler ve derleme çıktılarının konumu
payload/        derlenince oluşan exe'ler (git'te yok)
scripts/        derleme, güncelleme ve sürüm betikleri
```

Hepsi tek bir Cargo workspace'idir (`Cargo.lock` ortak, exe'ler `target\release` altındadır). `plugins/rust-search` ve `plugins/chrome-rs`, `panic = "unwind"` gerektirdiği için ayrı derlenir (`Cargo.toml`).

### Dil ekleme

`t!("русский", "english", ja: "日本語", pt: "português", zh: "中文")` ve `tf!(...)` mevcut dile göre metin döndürür. `ja:`/`pt:`/`zh:` verilmezse bu diller İngilizce metni gösterir. Diller `common/src/lib.rs` içindeki `Lang` enum'unda tanımlıdır.

### Derleme

Windows x64 ve MSVC araç zincirli Rust stable (1.85+) gerekir.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```

Çıktı: tüm bileşenleri içeren `target\release\plugin-launcher.exe`. Önce çalışan kurucuyu kapatın. Testler: `cargo test --workspace` (ayrıca `plugins\rust-search` içinde `cargo test`). CI her push'ta aynı testleri çalıştırır (`.github/workflows/build.yml`).

| Betik | İşlevi |
|---|---|
| `build-all.ps1` | Tüm bileşenler → `payload\` → kurucu. |
| `build-plugins.ps1` | Yalnızca bileşenler → `payload\`; kurucuyu yeniden derlemez. |
| `update-plugin.ps1 <plugin>` | Kurucuyu derlemeden kurulu bir bileşeni derleyip yeniden yükler (UAC ile yönetici izni ister). |
| `user-mode.ps1`, `dev-update.ps1` | Geliştirici modu: topbar, rust-explorer, rs-shell ve reshell'i `%LOCALAPPDATA%` üzerinden Explorer ile birlikte yönetici izni olmadan çalıştırır ve değiştirir. |
| `bench.ps1` | Arama ve Görev Yöneticisi performans testi. |
| `publish.ps1`, `release.ps1` | Commit/push ve `WinRust.exe` içeren GitHub sürümü. |

### Komut satırı

**Yönetici yetkili** terminalde:

```text
plugin-launcher list
plugin-launcher install <plugin>... --yes (bir veya daha fazla ad; varsayılanlar için `all`; --yes olmadan yalnızca uyarıları gösterir)
plugin-launcher update <plugin>|all        (exe yanındaki payload\ konumundan yeniden yükler)
plugin-launcher uninstall <plugin>
plugin-launcher rollback --yes           (her şeyi kaldırır)
plugin-launcher try [minutes]            (çubuğu geçici klasörden 15 dakika çalıştırıp eski duruma döner)
plugin-launcher autoupdate               (WinRust-update görevinin yaptığı gibi bir kez güncellemeleri denetler)
```

Yeni toplu kurulumda `rust-explorer` eklemek için `plugin-launcher install all rust-explorer --yes` çalıştırın. topbar zaten kuruluysa `rust-explorer` tek başına kurulabilir. Tek komutta birden fazla bileşen tablodaki sırayla (topbar, ardından rust-explorer) kurulur; biri başarısız olursa diğerleri devam eder. Çıkış kodları: `0` başarı, `1` hata (en az bir bileşen), `2` geçersiz argüman veya eksik `--yes`. Argüman verilmezse pencere açılır. Kurulum günlüğü: `%ProgramData%\plugin-launcher\install.log`.

### Bileşen ekleme

1. `plugins/<name>` altında bir crate oluşturup kök `Cargo.toml` dosyasındaki `members` listesine ekleyin.
2. `payload.txt` dosyasına bir satır ekleyin.
3. `src/install/<name>.rs` içinde kurulum/kaldırma ikilisi yazın ve `src/install/mod.rs` dosyasına `mod` satırını ekleyin. Kaldırmanın geri yükleyebilmesi için değiştirmeden önce özgün değerleri kaydedin.
4. `src/main.rs` içindeki `PLUGINS` tablosuna ekleyin. Pencere, yüksekliği ve komut satırı onu kendiliğinden algılar.

## Lisans

Tercihinize göre [MIT](LICENSE-MIT) veya [Apache-2.0](LICENSE-APACHE) lisansı geçerlidir.

---

<p align="center"><img src="assets/logo.svg" alt="" width="42"><br><sub>Rust ile geliştirildi · <a href="https://discord.gg/5H4r7kBsxP">Discord</a> · <a href="https://github.com/Lemxy/WinRust/issues/new">Hata bildir</a> · WinRust'a destek vermek isterseniz tatlı parmaklarınız ile depoya yıldız verin <3 </sub></p>
