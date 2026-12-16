# CuroFS

**Windows veya Linux’taki klasörlerini Dosya Gezgini’nde disk olarak aç.** CuroFS, Windows x64 için Rust ile geliştirilen bir SSH/SFTP istemcisidir.

[**CuroFS v3.2.0 indir · Windows x64**](https://github.com/curoc1/CuroFS/releases/download/v3.2.0/CuroFS-Setup-v3.2.0-x64.exe) · [Sürüm ve SHA-256](https://github.com/curoc1/CuroFS/releases/tag/v3.2.0) · [Klasör görünümü](docs/RELEASE-v3.2.md)

## İlk bağlantı

1. Kurucuyu çalıştır. Güncelliyorsan önce dosyaların aktarılmasını bekle ve açık CuroFS’te **Çıkış**’ı seç. Eski kayıtlar aynı Windows hesabında kalır.
2. Sunucu adresi, kullanıcı adı ve SSH parolasını gir. Örneğin `ada@sunucu:2027` yapıştırırsan kullanıcı ve port otomatik doldurulur. `ssh -p 2027 ada@sunucu` biçimi de tanınır. Yapıştırılan komut çalıştırılmaz. Adrese parola yazma.
3. **Bağlan ve klasörleri göster** ile SSH bağlantısını doğrula. İlk kullanımda sunucunun SHA-256 parmak izini yöneticinden veya kendi sunucu panelinden doğrula. Eşleşmiyorsa onaylama. Bu aşamada sürücü oluşmaz.
4. **Klasör ve harf seç** ekranında kullanmak istediğin boş sürücü harfini seç. Klasör adına tıklayarak içine gir veya yanındaki **＋** ile ekle. Açık dizinin tamamını bağlamak için **Bu klasörü seç**’i kullan. Tek klasör seçersen içindekiler doğrudan diskte açılır. Örneğin `/home/deniz` içindeki `rapor.pdf` dosyasını `V:\rapor.pdf` yolunda görürsün. Bir ara klasör istiyorsan **İçeriği bir alt klasörde göster** kutusunu işaretle ve adını yaz. İstersen disk adını belirleyip **Salt okunur bağla**’yı işaretle.
5. **Seçimleri kontrol et** ile sunucu, harf, klasörler ve erişim biçimini gözden geçir. **Geri** ile düzeltebilir, ilk bağlantıdaysan **Sıfırla** ile kaydetmeden başa dönebilirsin. Son düğmede seçtiğin harfi göreceksin. Örneğin **Z: diskini bağla**.
6. Disk bağlanınca **Dosyaları aç** ile Dosya Gezgini’ne git. Disk yerel sürücü olarak listelenir. Dosyalar hâlâ uzaktaki sunucudadır.

**Ön koşul** — Uzak bilgisayarda erişilebilir SSH ve SFTP gerekir. CuroFS port belirtilmediyse 22’yi kullanır. Farklı bir port varsa adresle birlikte paylaşılmalı veya **Özel SSH portu ve başlangıç yolu** bölümünde girilmeli. Uzak sisteme CuroFS, sürücü veya ek servis kurmak gerekmez. SSH kurulumu için [Windows](https://learn.microsoft.com/en-us/windows-server/administration/openssh/openssh_install_firstuse) ve [Ubuntu](https://ubuntu.com/server/docs/how-to/security/openssh-server/) belgelerine bak.

## Günlük kullanım

- **Pencereyi kapat** — Diskler açık kalır. Uygulamayı Başlat’tan veya sistem tepsisinden tekrar açabilirsin.
- **Ayır** — Disk çıkar. Uygulamayı tekrar açsan veya bilgisayarı yeniden başlatsan da kendiliğinden bağlanmaz. **Bağla** ile geri getirebilirsin.
- **Çıkış** — Bağlı diskler güvenle ayrılır. Uygulama yeniden açıldığında veya Windows’ta oturum açtığında bu diskler geri gelir. V1 ve v2’de otomatik bağlantısı kapalı kayıtlar ayrılmış olarak gelir.
- **Düzenle** — Önce diski ayır. Parola değişmediyse alanı boş bırak. Sunucu, port, kullanıcı veya giriş yöntemi değişirse kimlik bilgisini yeniden gir.
- **Mevcut diskler** — Kayıtlı klasör adları güncellemede korunur. Eski bir diskte doğrudan görünüm için **Ayır → Düzenle** yolunu izle ve tek klasör seçiliyken **İçeriği bir alt klasörde göster** işaretini kaldır.
- **Birden çok klasör** — İlk bağlantıda veya düzenlerken **Klasör ve harf seç** ekranında her klasörün yanındaki **＋** düğmesini kullan. **Yol yazarak ekle** ile `/srv/web` ya da `C:\Veri` gibi bir yol girebilirsin.
- **Aynı sunucuda ikinci disk** — Kartın altındaki **Klasörler ve yeni disk → Aynı sunucudan disk ekle**’yi seç. Yeni kayıt ilk kaydın o andaki giriş bilgilerini kullanır. Daha sonra değişen parolayı her kayıtta ayrı güncelle.
- **Başka sunucu** — **Disk ekle**’yi seç. Parola yerine SSH anahtarı kullanacaksan dosyayı kalıcı konumundan seç.
- **Kaydı kaldır** — Ayrılmış diskin bu hesaptaki bağlantı kaydını kaldırır. Uzak dosyalara dokunmaz.

| Sunucu | Uzak yol | Windows |
| --- | --- | --- |
| Sunucu 1 | `/home/demo/sites` | `V:\Siteler` |
| Sunucu 1 | `/srv/archive` | `V:\Arşiv` |
| Sunucu 2 | `/data` | `W:\` |

Klasör sayısı için uygulamada sabit bir kota yok. Eşzamanlı disk sayısını boş sürücü harfleri, çok uzun eşleme listelerini de Windows ve rclone sınırları belirler. Aynı disk içindeki klasörlerin Windows adları farklı olmalıdır.

## Kurulum ve veri güvenliği

- Kurulum Başlat kısayolu ve oturum açılış kaydı oluşturur. WebView2 eksikse Microsoft yükleyicisi çalışır. WinFsp eksikse onayla indirilir ve SHA-256 kontrol edilir. İnternet, Windows yönetici onayı veya yeniden başlatma gerekebilir. Kurucu kod imzası taşımıyor.
- Ağ kesildiğinde dosyalar hemen erişilebilir olmayabilir. Aktarım sürerken bilgisayarı kapatma. Çevrimdışı bir diskte dosya değiştirmeden önce bağlantının geri gelmesini bekle.
- Yazma açıksa değişiklikler sunucuya aktarılır. Windows'tan sildiğin dosya sunucudan da silinebilir. Yalnızca görüntülemek için **Salt okunur bağla** seç. Aktarım bitmeden bilgisayarı kapatma.
- Parolalar ve varsa anahtar parolaları Windows DPAPI ile kullanıcı hesabına bağlı olarak saklanır. Sunucu adresi, kullanıcı adı, klasörler ve anahtar yolu profil dosyasında okunabilir. Özel anahtar dosyasının kendisi kopyalanmaz. rclone alt sürecine kimlik bilgileri ortam değişkenleriyle iletilir. Aynı kullanıcı yetkisiyle çalışan yazılımlar bu bilgilere erişebilir.
- Ayarlar ve yerel yazma önbelleği `%LOCALAPPDATA%\CuroFS` altında tutulur. Kaldırıcı bu dizini ve ortak WinFsp kurulumunu korur. Kayıt silmek için uygulamadaki **Kaydı kaldır** düğmesini kullan.
- Windows x64 için hazırlanmıştır. SSH hesabında SFTP açık olmalı. Bazı şifreli OpenSSH anahtar biçimleri rclone tarafından desteklenmeyebilir.

## Geliştirme

Windows x64, güncel kararlı Rust, Windows SDK ve C/C++ derleyicisi, PowerShell 7 ve NSIS 3 kullanılır. Depodaki Cargo.lock bağımlılıkları sabitler. Rust araç zincirini ve hedef platforma uygun kaynak derleyicisini (rc.exe veya windres) PATH'e ekle.

```powershell
cargo build --release --locked
cargo test --release --locked
./setup/build.ps1 -MakeNSIS "C:\Program Files (x86)\NSIS\makensis.exe"
```

Kurucu `artifacts\CuroFS-Setup-v3.2.0-x64.exe` olarak üretilir. Paket rclone ve üçüncü taraf lisans bildirimlerini içerir. CLI komutları `curofs-cli.exe doctor`, `curofs-cli.exe version` ve `curofs-cli.exe status` şeklindedir.

### İsteğe bağlı entegrasyon testleri

Gerçek disk testi için WinFsp, OpenSSH istemcisi, iki boş sürücü harfi ve paket içindeki rclone gerekir. Test geçici dizinlerde iki yerel SFTP sunucusu başlatır. Parola, Ed25519, anahtar değişikliği, eşzamanlı okuma-yazma, salt okunur erişim ve güvenli bağlantı kesme sınanır.

```powershell
$env:CUROFS_TEST_RCLONE = (Resolve-Path .\artifacts\publish-v32\rclone.exe).Path
cargo test --release --locked --test windows real_drives -- --ignored
```

V1 uyumluluk testi için aynı Windows kullanıcısında aşağıdaki betik ile sentetik bir kayıt oluştur. Betik, v1 paketinin bulunduğu dizini parametre olarak alır.

```powershell
$env:CUROFS_V1_FIXTURE = ./tests/v1-fixture.ps1 -V1Dir "C:\CuroFS-v1"
cargo test --release --locked --test windows read_v1 -- --ignored
```

[WinFsp – Windows File System Proxy, Copyright (C) Bill Zissimopoulos](https://github.com/winfsp/winfsp) · [rclone](https://rclone.org/) · [russh](https://github.com/warp-tech/russh) · [russh-sftp](https://github.com/AspectUnk/russh-sftp)
