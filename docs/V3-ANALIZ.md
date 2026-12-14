# CuroFS v3 · Gereksinimler, kullanım ve riskler

> Bu belge 3.0 sürümünün ilk tasarımını ve testlerini kaydeder. [3.1 güncellemesinde](RELEASE-v3.1.md) kullanıcı geri bildirimi üzerine otomatik klasör ve harf seçimi kaldırıldı. Artık kullanıcı seçim yapıp özeti onaylar. Önceden kaydedilmiş disklerin açılış davranışı korunur.

## Kullanıcının yapmak istediği iş

Bir Windows kullanıcısı, uzaktaki dosyasını her gün Dosya Gezgini’nde bulmak istiyor. İlk bağlantıda adresi ve kimlik bilgisini bilmesi yeterli olmalı. Günlük kullanımda önceki tercihi korunmalı. Aynı sunucudaki çalışma klasörlerini farklı adlarla veya ayrı sürücülerde açabilmeli. Bu değerlendirme ürün talebi ve v2 akışı üzerinden yapıldı. Bağımsız kullanıcılarla bir kullanılabilirlik araştırması yapılmadı.

| İhtiyaç | v3 kararı | Kabul ölçütü |
| --- | --- | --- |
| İlk kurulum | Tek x64 kurucu, Başlat kısayolu, oturum açılış kaydı, rclone ve WebView2 yükleyicisi | Kurulu bileşenler yeniden yüklenmez. WinFsp eksikse onay ve bütünlük kontrolü gerekir. |
| İlk disk | Adres, kullanıcı, parola ve tek ana eylem | Port verilmezse 22 kullanılır. Harf otomatik seçilir. Başlangıç yolu SFTP üzerinden alınır. |
| Farklı port | Adres, SSH URL’si veya basit SSH komutu yapıştırılabilir | Kullanıcı ve port okunur. Metin kabuğa iletilmez. |
| İkinci disk | Kayıtlı sunucudan kopyalama | Yeni kimlik ve harf atanır. Sunucu kimliği korunur. Yeniden parola istenmez. |
| Çoklu klasör | Sunucudan gezinme ve doğrudan yol girişi | Linux ve Windows yolları desteklenir. Çakışan klasör adları reddedilir. |
| Otomatik erişim | Uygulama oturum açıldığında çalışır | Açık diskler geri gelir. Ayır ile kapatılan disk kapalı kalır. Çıkış tercihi değiştirmez. |
| Dosya güvenliği | Otomatik yeniden bağlanma ve elle ayırma farklı işlemler | Aktarım sürerken zorla kapatma yapılmaz. Bağlantı durumu ekranda yazıyla gösterilir. |

## Arayüz kararları

- v2’deki iki kutu uygulamanın ve tek tek disklerin başlangıç davranışını ayrı yönetiyordu. v3’te **Ayır** ve **Bağla** doğrudan eylemleri sunulur. [Windows düğme rehberi](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/buttons) doğrudan eylemler için düğme kullanımını açıklar.
- Adres, kullanıcı ve parola etiketleri her zaman görünür. Yardım, doğrulama ve giriş örneği ayrı metinlerdir. [Fluent 2 alan rehberi](https://fluent2.microsoft.design/components/web/react/core/field/usage) temel bilgiyi alanın içine gizlememeyi önerir.
- İsteğe bağlı klasör, port, sürücü ve salt okunur ayarları tek bir bölümde toplanır. [Windows Expander rehberi](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/expander) ikincil seçenekleri gerektiğinde açmayı destekler.
- **Bağlı**, **Ayrıldı**, **Bekliyor** ve **Erişim kesildi** metinleri renkleri görmeden de anlaşılır. Dar pencerede tanıtım alanı küçülür. Arayüz uygulamanın içine gömülüdür. Harici sayfa geçişleri, yeni pencereler ve tarayıcı parola kaydı kapatılır. [WebView2 güvenlik rehberi](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/security) ile [çalışma zamanı dağıtımı](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution) temel alındı.

## Başlıca riskler ve sınırlar

| Risk | Önlem ve kalan sınır |
| --- | --- |
| Yanlış sunucuya bağlanma | İlk bağlantıda SHA-256 parmak izi kullanıcıya sorulur. Kayıtlı anahtar değişirse giriş durur. Kimlik doğrulanmadan parola gönderilmez. |
| Kapalı SSH, özel port veya NAT | Varsayılan 22, adresten port alma ve elle giriş desteklenir. Port taraması yapılmaz. Kullanıcı adına modem, SSH hizmeti veya güvenlik duvarı değiştirilmez. [Microsoft OpenSSH](https://learn.microsoft.com/en-us/windows-server/administration/openssh/openssh_install_firstuse) ve [Ubuntu OpenSSH](https://ubuntu.com/server/docs/how-to/security/openssh-server/) uzak sunucu kurulumunu açıklar. |
| Ağ kopması | İlk bağlantıda geçici SSH hataları bir dakika sonra yeniden denenir. Bağlı diskin uzak klasörleri yaklaşık 30 saniyede bir kontrol edilir. Ağ kesildiğinde rclone bağlantıyı tekrar kullanmayı dener. Kapanan disk işlemi için yeniden bağlanma planlanır. Windows oturumu, çalışan uygulama ve ağ gerekir. |
| Yanlış parola | Açık giriş reddi tekrar döngüsüne girmez. Yeni bilgileri Düzenle ile gir. Profil parolaları Windows DPAPI ile korunur. Aynı kullanıcı hesabında çalışan zararlı yazılımlara karşı tam yalıtım sağlamaz. |
| Bağlantı değişikliği | Sunucu veya port değişirse eski parmak izi ve kayıtlı parola yeniden kullanılmaz. Kullanıcı veya anahtar değişirse kayıtlı parola temizlenir. İkinci disk bağımsız bir kayıttır. |
| Aktarım sırasında ayırma | rclone aktarım ve yazma kuyruğu denetlenir. Kısa yazmaların bitmesi beklenir. Güvenli durum doğrulanamazsa ayırma reddedilir. Elektrik kesilmesi ve işletim sisteminin zorla kapatılması veri kaybına neden olabilir. [rclone VFS](https://rclone.org/commands/rclone_mount/#vfs-file-caching) ve [SFTP](https://rclone.org/sftp/) davranışı önemlidir. |
| Veri silme | Dosya Gezgini’ndeki değişiklikler sunucuya yansıyabilir. Sadece bakmak için salt okunur erişim seç. Kaydı kaldırmak uzak dosyaları silmez. |
| Harf çakışması | Yeni disk boş harf seçer. Kayıtlı harf başka bir diskteyse üzerine yazılmaz. Kullanıcı harfi değiştirir. |
| Eksik çalışma zamanı | WebView2 için Microsoft imzası derleme sırasında kontrol edilir. WinFsp için sabit SHA-256 doğrulanır. Eksik bileşenler için internet ve gerektiğinde yönetici onayı gerekir. Kurucu imzasızdır. |

## Doğrulama kapsamı

- Windows x64’te 11 test geçti. V1 profil uyumluluğu, DPAPI, kayıt kalıcılığı, geçersiz adres ve yollar, port ayrıştırma, yazma koruması ve gerçek WinFsp diskleri kontrol edildi. İki yerel SFTP sunucusunda parola ve Ed25519, anahtar değişikliği, yanlış parola, birden fazla klasör, okuma, yazma ve salt okunur erişim denendi.
- Ayrı bir yerel SSH test düzeneğinde Windows OpenSSH ve WSL Ubuntu 24.04 OpenSSH `sftp-server` süreçleri kullanıldı. Geçici klasörde listeleme, SFTP başlangıç yolu, Windows sürücüsü, okuma ve yazma kontrol edildi. Test aktarımı ikinci uçtan doğrulandı. Bu düzenek gerçek bir dış ağ veya uzak sshd kurulum testi değildir.
- Ayrı uygulama kimliği ve geçici profil diziniyle açılan önizlemede özel port yapıştırma, aynı SSH kaydıyla ikinci disk oluşturma, sunucudan klasör seçme ve tek diski ayırma denendi. Uygulamanın `--startup` ile yeniden açılması sonrasında yalnızca diğer disk geri geldi. Diskteki test dosyası okundu.
- NSIS paketinin beş ana dosyası çıkartılıp derleme ile SHA-256 üzerinden karşılaştırıldı. CLI ve WinFsp indirme doğrulaması çalıştırıldı. Bilgisayar yeniden başlatılmadı. Açık eski sürümün üstüne kurulum, temiz sistemde sürücü kurulumu, gerçek kullanıcı hesabıyla uzak VPS ve uzun ağ kesintisi denenmedi.
