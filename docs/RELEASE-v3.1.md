# CuroFS 3.1.0 · Windows x64

Yeni disk eklerken artık sürücü harfi ve uzak klasör seçmeden devam edemezsin. Bu kural aynı sunucudan ikinci disk eklerken de geçerli.

1. **Bağlan ve klasörleri göster** ile bağlantını doğrula. Bu adımda disk oluşturulmaz ve profil kaydedilmez.
2. **Klasör ve harf seç** ekranında bir harf ve en az bir klasör seç. Klasör adına tıklayarak gezebilir, yanındaki **＋** ile ekleyebilirsin. Birden çok klasör eklemek veya uzak yolu doğrudan yazmak mümkün.
3. **Seçimleri kontrol et** ile hangi sunucu klasörünün bilgisayarda nereye bağlanacağını ve yazma iznini incele. Harfi gösteren son düğmeyle onayla.

İlk bağlantı formunda **Sıfırla** girilen bilgileri temizler. Kayıtlı diskler ve otomatik bağlanma tercihleri korunur. Var olan bir diskin klasörünü değiştirmek için **Ayır → Düzenle** yolunu izle.

Eski ağ sürücüsü simgelerinin kalmasını önlemek için WinFsp’nin yerel sürücü görünümüne geçildi. Dosyalar uzak sunucuda kalır. Çevrimdışı kopya oluşturulmaz. Yazma açıksa değişiklikler ve silmeler sunucuya yansıyabilir.

Kurulumdan önce aktarımların bitmesini bekle ve açık CuroFS’ten çık. **CuroFS-Setup-v3.1.0-x64.exe** dosyasını çalıştır. Kurucu imzasızdır. WinFsp veya WebView2 eksikse internet ve gerektiğinde yönetici onayı gerekir.

[Kurulum ve kullanım](https://github.com/curoc1/CuroFS/blob/v3.1.0/README.md)
