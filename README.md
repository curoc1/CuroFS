# CuroFS

**SSH ile bağlandığın sunucuları Windows Gezgini'nde disk olarak aç.** Her sunucuya bir sürücü harfi ver, aynı bağlantıdaki klasörleri o diskte bir araya getir.

[**CuroFS v1.0.0 indir · Windows x64**](https://github.com/curoc1/CuroFS/releases/download/v1.0.0/CuroFS-Setup-v1.0.0-x64.exe) · [Sürüm ve SHA-256](https://github.com/curoc1/CuroFS/releases/tag/v1.0.0)

## İlk bağlantı

1. Kurucuyu çalıştır. .NET ve rclone pakete dahildir. WinFsp eksikse onayından sonra resmi kurulum dosyası indirilir ve SHA-256 doğrulanır. Windows yönetici onayı veya yeniden başlatma isteyebilir.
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

Windows, .NET 10 veya üstü SDK (.NET 8 hedefi), PowerShell 7 ve NSIS 3 kullanılır.

```powershell
dotnet build CuroFS.slnx -c Release
dotnet test tests/CuroFS.Tests
./setup/build.ps1 -MakeNSIS "C:\Program Files (x86)\NSIS\makensis.exe"
```

Gerçek yerel SFTP ve disk testleri için WinFsp, OpenSSH istemcisi ve iki boş sürücü harfi gerekir. Testler geçici klasörlerle çalışır.

```powershell
$env:CUROFS_TEST_RCLONE = (Resolve-Path .\artifacts\publish\rclone.exe).Path
dotnet test tests/CuroFS.Tests -c Release
```

Çıktı `artifacts\CuroFS-Setup-v1.0.0-x64.exe`. Kurulum klasöründeki `CuroFS.Cli.exe doctor` bağımlılıkları, `status` kayıtları ve harf kullanımını gösterir.

[WinFsp – Windows File System Proxy, Copyright (C) Bill Zissimopoulos](https://github.com/winfsp/winfsp) · [rclone](https://rclone.org/) · [SSH.NET](https://github.com/sshnet/SSH.NET) · [Lisans bildirimleri](docs/licenses)
