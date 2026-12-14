using Renci.SshNet;
using Renci.SshNet.Common;
using System.Security.Cryptography;

namespace CuroFS.Core;

public static class Sftp
{
    public static T Visit<T>(DriveProfile p, Func<string,bool> trust, Func<SftpClient,T> action)
    {
        p.Validate(false);
        var secret = p.Reveal();
        using var key = p.KeyFile.Length==0 ? null : new PrivateKeyFile(p.KeyFile,secret.Length==0?null:secret);
        using AuthenticationMethod method = key is null
            ? new PasswordAuthenticationMethod(p.Username,secret)
            : new PrivateKeyAuthenticationMethod(p.Username,key);
        var info = new ConnectionInfo(p.Host,p.Port,p.Username,method){ Timeout=TimeSpan.FromSeconds(15) };
        if (p.Algorithm.Length>0)
            foreach (var alg in info.HostKeyAlgorithms.Keys.Where(a=>a!=p.Algorithm).ToArray())
                info.HostKeyAlgorithms.Remove(alg);
        using var client = new SftpClient(info){OperationTimeout=TimeSpan.FromSeconds(15)};
        bool rejected=false;
        client.HostKeyReceived += (_,e) =>
        {
            var value=Convert.ToBase64String(e.HostKey);
            var fingerprint="SHA256:"+Convert.ToBase64String(SHA256.HashData(e.HostKey)).TrimEnd('=');
            e.CanTrust=p.HostKey.Length==0 ? trust(fingerprint) : value==p.HostKey;
            rejected=!e.CanTrust;
            if (e.CanTrust) { p.HostKey=value; p.Algorithm=e.HostKeyName; }
        };
        try { client.Connect(); }
        catch (Exception) when (rejected) { throw new InvalidDataException("Sunucu anahtarı onaylanmadı veya değişti. Bağlantı durduruldu."); }
        catch (SshAuthenticationException) { throw new InvalidDataException("SSH girişi reddedildi. Kullanıcı, parola veya anahtarı kontrol et."); }
        return action(client);
    }

    public static void Check(DriveProfile p,Func<string,bool> trust)
    {
        p.Validate();
        Visit(p,trust,client=>{
            foreach(var folder in p.Folders)
            {
                try { using var entries=client.ListDirectory(folder.Path).GetEnumerator(); entries.MoveNext(); }
                catch (SshException) { throw new InvalidDataException($"Klasör açılamadı: {folder.Path}"); }
            }
            return true;
        });
    }

    public static (string Path,string[] Dirs) Browse(DriveProfile p,string path,Func<string,bool> trust) =>
        Visit(p,trust,client=>{
            client.ChangeDirectory(path.Length==0 ? client.WorkingDirectory : path);
            return (client.WorkingDirectory,client.ListDirectory(".")
                .Where(e=>e.IsDirectory && e.Name is not "." and not "..").Select(e=>e.Name).Order().ToArray());
        });
}
