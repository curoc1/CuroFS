using System;
using System.IO;
using System.Net;
using System.Diagnostics;
using System.Security.Cryptography;

class WinFspInstall
{
    const string Url="https://github.com/winfsp/winfsp/releases/download/v2.2/winfsp-2.2.26323.msi";
    const string Expected="36CE01F9EEDBBE6842B7FB4BEDC79D7D4F71983E8ACEB6877B46A07B331C7E19";
    static int Main(string[] args)
    {
        bool verifyOnly=args.Length==1 && args[0]=="--verify-only";
        string path=Path.Combine(Path.GetTempPath(),Guid.NewGuid().ToString("N")+".msi");
        try {
            ServicePointManager.SecurityProtocol=SecurityProtocolType.Tls12;
            using(var client=new WebClient()) client.DownloadFile(Url,path);
            using(var stream=File.Open(path,FileMode.Open,FileAccess.Read,FileShare.Read))
            using(var hash=SHA256.Create()){
                if(BitConverter.ToString(hash.ComputeHash(stream)).Replace("-","")!=Expected) return 2;
                if(verifyOnly) return 0;
                var start=new ProcessStartInfo(Path.Combine(Environment.SystemDirectory,"msiexec.exe"),
                    "/i \""+path+"\" /norestart"){UseShellExecute=true};
                using(var child=Process.Start(start)){
                    child.WaitForExit();
                    return child.ExitCode;
                }
            }
        } catch {return 1;}
        finally {try {File.Delete(path);} catch {}}
    }
}
