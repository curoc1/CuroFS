using System.Diagnostics;
using System.Net;
using System.Net.Sockets;
using System.Net.Http.Headers;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

namespace CuroFS.Core;

public sealed class Mount(DriveProfile profile, string exe, string root)
{
    private Process? process;
    private readonly string password = Convert.ToHexString(RandomNumberGenerator.GetBytes(24));
    private int port;
    public bool Running => process is {HasExited:false};
    public static bool Occupied(char letter) => Environment.GetLogicalDrives().Any(x=>x[0]==letter);
    public bool Visible => Running && Occupied(profile.Letter);
    public static string Upstreams(DriveProfile p) => string.Join(" ",p.Folders.Select(f=>$"\"{f.Alias}=source:{f.Path}\""));

    private ProcessStartInfo Command(params string[] args)
    {
        var cmd=new ProcessStartInfo(exe){UseShellExecute=false,CreateNoWindow=true,RedirectStandardError=true,RedirectStandardOutput=true};
        foreach (var env in cmd.Environment.Keys.Where(k=>k.StartsWith("RCLONE_",StringComparison.OrdinalIgnoreCase)).ToList())
            cmd.Environment.Remove(env);
        foreach (var arg in args) cmd.ArgumentList.Add(arg);
        cmd.ArgumentList.Add("--config");
        cmd.ArgumentList.Add("NUL");
        return cmd;
    }
    private async Task<string> Obscure(string secret)
    {
        if(secret.IndexOfAny(['\r','\n','\0'])>=0) throw new InvalidDataException("Parola satır sonu içeremez.");
        var cmd=Command("obscure","-");
        cmd.RedirectStandardInput=true;
        cmd.StandardInputEncoding=new UTF8Encoding(false);
        using var tool=Process.Start(cmd)!;
        await tool.StandardInput.WriteLineAsync(secret);
        tool.StandardInput.Close();
        var result=await tool.StandardOutput.ReadToEndAsync();
        await tool.WaitForExitAsync();
        if(tool.ExitCode!=0 || result.Trim().Length==0) throw new InvalidDataException("Parola hazırlanamadı.");
        return result.Trim();
    }
    public async Task<ProcessStartInfo> Build()
    {
        profile.Validate();
        if(profile.HostKey.Length==0 || profile.Algorithm.Length==0) throw new InvalidDataException("Önce SSH sunucusunu doğrula.");
        var dir=Path.Combine(root,profile.Id.ToString("N"));
        Directory.CreateDirectory(dir);
        var known=Path.Combine(dir,"known_hosts");
        var address=profile.Port==22 ? profile.Host : $"[{profile.Host}]:{profile.Port}";
        var type=profile.Algorithm.StartsWith("rsa-sha2-") ? "ssh-rsa" : profile.Algorithm;
        File.WriteAllText(known,$"{address} {type} {profile.HostKey}\n",new UTF8Encoding(false));
        using (var socket=new TcpListener(IPAddress.Loopback,0))
        {
            socket.Start();
            port=((IPEndPoint)socket.LocalEndpoint).Port;
        }
        var cmd=Command("mount","folders:",profile.Drive,"--network-mode","--volname",$"{profile.Letter}-{profile.Name}",
            "--vfs-cache-mode","writes","--vfs-write-back","1s","--cache-dir",dir,
            "--dir-cache-time","15s","--rc","--rc-addr",$"127.0.0.1:{port}","--rc-user","curofs",
            "--contimeout","10s","--timeout","30s","--retries","1","--no-console");
        if(profile.ReadOnly) cmd.ArgumentList.Add("--read-only");
        var env=cmd.Environment;
        env["RCLONE_RC_PASS"]=password;
        env["RCLONE_CONFIG_FOLDERS_TYPE"]="combine";
        env["RCLONE_CONFIG_FOLDERS_UPSTREAMS"]=Upstreams(profile);
        const string prefix="RCLONE_CONFIG_SOURCE_";
        env[prefix+"TYPE"]="sftp";
        env[prefix+"HOST"]=profile.Host;
        env[prefix+"PORT"]=profile.Port.ToString();
        env[prefix+"USER"]=profile.Username;
        env[prefix+"SHELL_TYPE"]="none";
        env[prefix+"DISABLE_HASHCHECK"]="true";
        env[prefix+"KNOWN_HOSTS_FILE"]=known;
        env[prefix+"HOST_KEY_ALGORITHMS"]=type=="ssh-rsa" ? "rsa-sha2-512 rsa-sha2-256" : type;
        if(profile.KeyFile.Length>0) env[prefix+"KEY_FILE"]=profile.KeyFile;
        if(profile.ProtectedSecret.Length>0)
            env[prefix+(profile.KeyFile.Length>0?"KEY_FILE_PASS":"PASS")]=await Obscure(profile.Reveal());
        return cmd;
    }

    public async Task Start()
    {
        if(Running || Occupied(profile.Letter)) throw new InvalidDataException("Sürücü harfi kullanımda. Başka bir harf seç.");
        var cmd=await Build();
        process=Process.Start(cmd)!;
        process.BeginErrorReadLine();
        process.BeginOutputReadLine();
        for(int i=0;i<120 && Running;i++)
        {
            await Task.Delay(250);
            if(Visible && await Task.Run(()=>Directory.Exists(profile.Drive+@"\"+profile.Folders[0].Alias))) return;
        }
        if(Running && !Visible) process.Kill();
        throw new InvalidDataException("Disk açılamadı. WinFsp, sürücü harfi ve SFTP ayarlarını kontrol et.");
    }

    private async Task<JsonElement> Call(string endpoint)
    {
        using var client=new HttpClient(new HttpClientHandler {UseProxy=false,AllowAutoRedirect=false}){Timeout=TimeSpan.FromSeconds(6)};
        client.DefaultRequestHeaders.Authorization=new AuthenticationHeaderValue("Basic",
            Convert.ToBase64String(Encoding.UTF8.GetBytes("curofs:"+password)));
        using var result=await client.PostAsync($"http://127.0.0.1:{port}/"+endpoint,new StringContent("{}",Encoding.UTF8,"application/json"));
        result.EnsureSuccessStatusCode();
        return JsonSerializer.Deserialize<JsonElement>(await result.Content.ReadAsStringAsync());
    }
    public async Task Stop()
    {
        if(!Running) return;
        var activity=await Call("core/stats");
        if(activity.TryGetProperty("transferring",out var transfers) && transfers.ValueKind==JsonValueKind.Array && transfers.GetArrayLength()>0)
            throw new InvalidDataException("Aktarım sürüyor. Bitince tekrar dene.");
        var stats=await Call("vfs/stats");
        var disk=stats.GetProperty("diskCache");
        if(stats.GetProperty("inUse").GetInt64()>1 || disk.GetProperty("uploadsQueued").GetInt64()>0 ||
           disk.GetProperty("uploadsInProgress").GetInt64()>0 || disk.GetProperty("erroredFiles").GetInt64()>0)
            throw new InvalidDataException("Dosyalar açık veya yüklemeler bekliyor. Dosyaları kapatıp tekrar dene.");
        await Call("core/quit");
        await process!.WaitForExitAsync().WaitAsync(TimeSpan.FromSeconds(10));
        process.Dispose();
        process=null;
    }
}
