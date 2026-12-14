**Windows x64 için CuroFS 2.0.0** • Aşağıdan **CuroFS-Setup-v2.0.0-x64.exe** dosyasını indir.

CuroFS artık Rust ve yerel Windows arayüzüyle çalışıyor. .NET kurulumu gerekmez. SSH doğrulama, klasör gezgini, kayıtlı sunucular ve sürücü yönetimi Rust'a taşındı. Disk erişiminde rclone ve WinFsp kullanılmaya devam ediyor.

- Birden fazla sunucuyu paralel bağlama
- Windows hesabına bağlı parola koruması ve v1 profil biçimiyle uyumluluk
- Aynı SSH kaydıyla birden fazla klasör, salt okunur erişim ve tepsi desteği

**Yükseltme** sırasında açık dosyaları kapat, aktarımların tamamlanmasını bekle ve v1'den tepsi menüsüyle çık. V1'in kurulum dosyalarını temizlemek istersen önce v1'i Windows Ayarları'ndan kaldırabilirsin. Profil dizini korunur.

WinFsp eksikse kurucu internet ve yönetici onayı gerektirebilir. Kurucu imzasızdır. Geçici SFTP sunucularında parola, Ed25519 anahtarı ve eşzamanlı WinFsp diskleri test edildi. Harici VPS ve sıfırdan sürücü kurulumu sınanmadı.

[Kullanım ve derleme](https://github.com/curoc1/CuroFS) · [Önceki sürüm](https://github.com/curoc1/CuroFS/releases/tag/v1.0.0) · [WinFsp – Windows File System Proxy, Copyright (C) Bill Zissimopoulos](https://github.com/winfsp/winfsp)
