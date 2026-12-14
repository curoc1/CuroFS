using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

namespace CuroFS.Core;

public record Folder(string Alias, string Path);

public sealed record DriveProfile
{
    public Guid Id { get; init; } = Guid.NewGuid();
    public string Name { get; init; } = "";
    public string Host { get; init; } = "";
    public int Port { get; init; } = 22;
    public string Username { get; init; } = "";
    public string KeyFile { get; init; } = "";
    public string ProtectedSecret { get; init; } = "";
    public string HostKey { get; set; } = "";
    public string Algorithm { get; set; } = "";
    public char Letter { get; init; } = 'V';
    public bool AutoMount { get; init; } = true;
    public bool ReadOnly { get; init; }
    public List<Folder> Folders { get; init; } = [];
    public string Drive => $"{Letter}:";
    public string Endpoint => $"{Username}@{Host}:{Port}";
    public override string ToString() => $"{Letter}:    {Name}";

    public static string Protect(string value) => value.Length == 0 ? "" :
        Convert.ToBase64String(ProtectedData.Protect(Encoding.UTF8.GetBytes(value),null,DataProtectionScope.CurrentUser));
    public string Reveal() => ProtectedSecret.Length == 0 ? "" :
        Encoding.UTF8.GetString(ProtectedData.Unprotect(Convert.FromBase64String(ProtectedSecret), null,DataProtectionScope.CurrentUser));

    public void Validate(bool requireFolders = true)
    {
        if (Uri.CheckHostName(Host)==UriHostNameType.Unknown || Host.Contains('[') || Port is <1 or >65535
            || string.IsNullOrWhiteSpace(Username) || Username.Any(char.IsControl))
            throw new InvalidDataException("Sunucu adresi, port ve kullanıcıyı kontrol et.");
        if (KeyFile.Length==0 && ProtectedSecret.Length==0) throw new InvalidDataException("Parola gir veya bir SSH özel anahtarı seç.");
        if (KeyFile.Length>0 && (!Path.IsPathFullyQualified(KeyFile) || !File.Exists(KeyFile)))
            throw new InvalidDataException("SSH özel anahtar dosyası bulunamadı.");
        if (!requireFolders) return;
        if (Letter is <'A' or >'Z' || string.IsNullOrWhiteSpace(Name) || Name.Length>32 ||
            Name.IndexOfAny(Path.GetInvalidFileNameChars())>=0)
            throw new InvalidDataException("Geçerli bir disk adı (en fazla 32 karakter) ve harf seç.");
        if (Folders.Count==0) throw new InvalidDataException("En az bir klasör ekle.");
        var aliases = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var f in Folders)
        {
            if (!f.Path.StartsWith('/') || f.Path.Any(char.IsControl) || f.Path.IndexOfAny(['"', '\\'])>=0 ||
                f.Path.Split('/').Any(s=>s==".." || s=="."))
                throw new InvalidDataException("Uzak yol / ile başlamalı ve tam klasör yolu olmalı.");
            if (string.IsNullOrWhiteSpace(f.Alias) || f.Alias.IndexOfAny(Path.GetInvalidFileNameChars())>=0 ||
                f.Alias.Contains('=') || f.Alias.Trim(' ','.')!=f.Alias || !aliases.Add(f.Alias) ||
                System.Text.RegularExpressions.Regex.IsMatch(f.Alias,@"^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(\.|$)",System.Text.RegularExpressions.RegexOptions.IgnoreCase))
                throw new InvalidDataException("Klasörlerin Windows adları geçerli ve birbirinden farklı olmalı.");
        }
    }
}

public sealed class ProfileStore(string root)
{
    public string FilePath => Path.Combine(root,"servers.json");
    public List<DriveProfile> Load() => File.Exists(FilePath)
        ? JsonSerializer.Deserialize<List<DriveProfile>>(File.ReadAllText(FilePath)) ?? throw new InvalidDataException()
        : [];
    public void Save(List<DriveProfile> profiles)
    {
        if (profiles.Select(p=>p.Letter).Distinct().Count()!=profiles.Count)
            throw new InvalidDataException("Bu sürücü harfi başka bir sunucuya ayrılmış.");
        Directory.CreateDirectory(root);
        var temp = FilePath + ".tmp";
        File.WriteAllText(temp,JsonSerializer.Serialize(profiles,new JsonSerializerOptions{WriteIndented=true,IgnoreReadOnlyProperties=true}));
        File.Move(temp,FilePath,true);
    }
}
