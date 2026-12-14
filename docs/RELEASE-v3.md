# CuroFS 3.0.0 · Windows x64

**CuroFS-Setup-v3.0.0-x64.exe** dosyasını indir. Önceki sürüm çalışıyorsa aktarımlar bittikten sonra tepsiden **Çıkış**’ı seç ve kurucuyu aç.

- Yeni Türkçe bağlantı ekranına `ada@sunucu:2027` yapıştır, SSH parolanı gir ve **Diski bağla**’ya bas. İlk kullanımda sunucunun parmak izini doğrula.
- Boş sürücü harfi ve başlangıç klasörü otomatik seçilir. Klasörler ve diğer seçenekler bölümünden Windows veya Linux yolları eklenebilir.
- **Klasörler ve yeni disk → Aynı sunucudan disk ekle** ile aynı SSH kaydından ikinci bir sürücü oluşturabilirsin.
- Windows oturumu açıldığında bağlı diskler geri gelir. **Ayır** dediğin disk sen yeniden bağlayana kadar kapalı kalır.
- Ağ erişimi ve bekleyen yazmalar denetlenir. **Salt okunur bağla** seçeneği sunucuya yazmayı önler.

Uzak bilgisayarda erişilebilir SSH/SFTP gerekir. Port belirtilmezse 22 kullanılır. CuroFS güvenlik duvarını değiştirmez. Kurucu imzasızdır. WinFsp ve WebView2 eksikse internet ve gerektiğinde yönetici onayı gerekir.

[Kurulum ve kullanım](https://github.com/curoc1/CuroFS/blob/v3.0.0/README.md) · [Testler ve sınırlar](https://github.com/curoc1/CuroFS/blob/v3.0.0/docs/V3-ANALIZ.md)
