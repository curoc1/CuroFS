namespace CuroFS.Core;
public static class SecretRedactor
{
    public static string Message(Exception error) => error switch
    {
        InvalidDataException => error.Message,
        System.Security.Cryptography.CryptographicException => "Kayıt bu Windows hesabında açılamadı. Kimlik bilgilerini yeniden gir.",
        System.Net.Sockets.SocketException => "Sunucuya ulaşılamıyor. Adres ve portu kontrol et.",
        UnauthorizedAccessException => "Dosya veya klasör için erişim reddedildi.",
        FileNotFoundException => "Gerekli dosya bulunamadı. CuroFS kurulumunu kontrol et.",
        Renci.SshNet.Common.SshException => "SSH bağlantısı kurulamadı. Anahtar biçimini, parolayı ve SFTP erişimini kontrol et.",
        _ => "İşlem tamamlanamadı (" + error.GetType().Name + ")."
    };
}
