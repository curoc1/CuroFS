# CuroFS

**SSH ile bağlandığın sunucuları Windows Gezgini'nde disk olarak aç.** Her sunucuya bir sürücü harfi ver, aynı bağlantıdaki klasörleri o diskte bir araya getir.

[**CuroFS v2.0.0 indir · Windows x64**](https://github.com/curoc1/CuroFS/releases/download/v2.0.0/CuroFS-Setup-v2.0.0-x64.exe) · [Sürüm ve SHA-256](https://github.com/curoc1/CuroFS/releases/tag/v2.0.0)

**v1 kullananlar** önce aktarımların bitmesini bekleyip uygulamadan çıkmalı. Aynı Windows hesabındaki kayıtlar v2 ile açılır. Eski .NET dosyalarının kalmaması için v1 kaldırılıp ardından v2 kurulabilir. [v1 sürümü](https://github.com/curoc1/CuroFS/releases/tag/v1.0.0) erişilebilir durumda.

## İlk bağlantı

1. Kurucuyu çalıştır. CuroFS Rust ile yazılmıştır ve .NET gerektirmez. rclone pakete dahildir. WinFsp eksikse onayından sonra resmi kurulum dosyası indirilir ve SHA-256 doğrulanır. Windows yönetici onayı veya yeniden başlatma isteyebilir.
2. Sunucu adresini, portunu (varsayılan 22) ve kullanıcı adını yaz. Parola gir veya SSH özel anahtar dosyanı seç. Anahtar dosyasını kalıcı bir konumda tut.
3. **Sunucudan seç** ile dizinleri gez. Çift tıklayarak klasöre gir, **Bu klasörü ekle** ile ekle. Alternatif olarak tam uzak yolu ve isteğe bağlı Windows adını yazıp **Ekle** düğmesini kullan. Klasör seçmezsen hesabın SFTP başlangıç dizini otomatik seçilir.
4. **Kaydet ve bağla** düğmesine bas. İlk bağlantıda gösterilen SSH parmak izini güvendiğin bir kanaldan doğrula. Değişen anahtarlar reddedilir.
5. **Diski aç** ile dosyalarını görüntüle. Başka bir VPS için **Yeni sunucu** düğmesini kullan.

| Sunucu | Uzak yol | Windows |
| --- | --- | --- |
| Sunucu 1 | `/home/demo/sites` | `V:\Siteler` |
| Sunucu 1 | `/srv/archive` | `V:\Arşiv` |
| Sunucu 2 | `/data` | `W:\Veri` |

Klasör sayısı için uygulamada sabit bir kota yok. Eşzamanlı disk sayısını boş sürücü harfleri, çok uzun eşleme listelerini de Windows ve rclone sınırları belirler. Aynı disk içindeki klasörlerin Windows adları farklı olmalıdır.

## Günlük kullanım

- Kurulum Başlat menüsüne **CuroFS** ekler. **Windows ile başlat** oturum açıldığında uygulamayı tepside çalıştırır. **Açılışta bağla** her sunucunun kendi ayarıdır.
- Pencereyi kapatınca diskler bağlı kalır. Çıkmak için tepsi menüsünden **Çıkış** seç. Bir bağlantıyı düzenlemek için önce **Bağlantıyı kes** düğmesine bas. Kayıtlı parolayı değiştirmeyeceksen alanı boş bırak.
- Yazma açıksa değişiklikler sunucuya aktarılır. Windows'tan sildiğin dosya sunucudan da silinebilir. Yalnızca görüntülemek için **Salt okunur** seç. Aktarım bitmeden bilgisayarı kapatma.
- Parolalar ve varsa anahtar parolaları Windows DPAPI ile kullanıcı hesabına bağlı olarak saklanır. Sunucu adresi, kullanıcı adı, klasörler ve anahtar yolu profil dosyasında okunabilir. Özel anahtar dosyasının kendisi kopyalanmaz. rclone alt sürecine kimlik bilgileri ortam değişkenleriyle iletilir. Aynı kullanıcı yetkisiyle çalışan yazılımlar bu bilgilere erişebilir.
- Ayarlar ve yerel yazma önbelleği `%LOCALAPPDATA%\CuroFS` altında tutulur. Kaldırıcı bu dizini ve ortak WinFsp kurulumunu korur. Kayıt silmek için uygulamadaki **Sunucuyu kaldır** düğmesini kullan.
- Windows x64 için hazırlanmıştır. SSH hesabında SFTP açık olmalı. Bazı şifreli OpenSSH anahtar biçimleri rclone tarafından desteklenmeyebilir. Kurucu kod imzası taşımıyor.

## Geliştirme

Windows x64, güncel kararlı Rust, Windows SDK ve C/C++ derleyicisi, PowerShell 7 ve NSIS 3 kullanılır. Depodaki Cargo.lock bağımlılıkları sabitler. Rust araç zincirini ve hedef platforma uygun kaynak derleyicisini (rc.exe veya windres) PATH'e ekle.

```powershell
cargo build --release --locked
cargo test --release --locked
./setup/build.ps1 -MakeNSIS "C:\Program Files (x86)\NSIS\makensis.exe"
```

Kurucu `artifacts\CuroFS-Setup-v2.0.0-x64.exe` olarak üretilir. Paket rclone ve üçüncü taraf lisans bildirimlerini içerir. CLI komutları `curofs-cli.exe doctor`, `curofs-cli.exe version` ve `curofs-cli.exe status` şeklindedir.

### İsteğe bağlı entegrasyon testleri

Gerçek disk testi için WinFsp, OpenSSH istemcisi, iki boş sürücü harfi ve paket içindeki rclone gerekir. Test geçici dizinlerde iki yerel SFTP sunucusu başlatır. Parola, Ed25519, anahtar değişikliği, eşzamanlı okuma-yazma, salt okunur erişim ve güvenli bağlantı kesme sınanır.

```powershell
$env:CUROFS_TEST_RCLONE = (Resolve-Path .\artifacts\publish-v2\rclone.exe).Path
cargo test --release --locked --test windows real_drives -- --ignored
```

V1 uyumluluk testi için aynı Windows kullanıcısında aşağıdaki betik ile sentetik bir kayıt oluştur. Betik, v1 paketinin bulunduğu dizini parametre olarak alır.

```powershell
$env:CUROFS_V1_FIXTURE = ./tests/v1-fixture.ps1 -V1Dir "C:\CuroFS-v1"
cargo test --release --locked --test windows read_v1 -- --ignored
```

[WinFsp – Windows File System Proxy, Copyright (C) Bill Zissimopoulos](https://github.com/winfsp/winfsp) · [rclone](https://rclone.org/) · [russh](https://github.com/warp-tech/russh) · [russh-sftp](https://github.com/AspectUnk/russh-sftp)
