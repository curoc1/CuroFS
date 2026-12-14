using CuroFS.Core;
using System.Diagnostics;
using System.Net;
using System.Net.Sockets;

namespace CuroFS.Tests;
public sealed class SftpTheoryAttribute : TheoryAttribute
{
    public SftpTheoryAttribute(){
        if(string.IsNullOrEmpty(Environment.GetEnvironmentVariable("CUROFS_TEST_RCLONE")))
            Skip="Set CUROFS_TEST_RCLONE to run Windows integration tests";
    }
}
public class ProductInfoTests
{
    static DriveProfile Example => new(){Name="Sunucu",Host="localhost",Username="test",ProtectedSecret=DriveProfile.Protect(Guid.NewGuid().ToString()),
        Folders=[new("Bir","/first"),new("İki dizin","/second path")]};
    [Fact] public void MultiFolder(){
        var p=Example;
        p.Validate();
        Assert.Equal("\"Bir=source:/first\" \"İki dizin=source:/second path\"",Mount.Upstreams(p));
        for (int i=0;i<1000;i++) p.Folders.Add(new("Folder"+i,"/path"+i));
        p.Validate();
    }
    [Theory]
    [InlineData("Bir","/other")]
    [InlineData("x","/a/../b")]
    [InlineData("con","/test")]
    [InlineData("a=b","/test")]
    [InlineData("b","relative")]
    public void BadMapping(string name,string path){
        var p=Example;
        p.Folders.Add(new(name,path));
        Assert.Throws<InvalidDataException>(()=>p.Validate());
    }
    [Fact] public void ProtectedStore(){
        var dir=Directory.CreateTempSubdirectory("CuroFS-store");
        var p=Example;
        var store=new ProfileStore(dir.FullName);
        store.Save([p,p with {Letter='T',Id=Guid.NewGuid()}]);
        Assert.DoesNotContain(p.Reveal(),File.ReadAllText(store.FilePath));
        Assert.Equal(p.Reveal(),store.Load()[0].Reveal());
        Assert.Equal(2,store.Load().Count);
        Assert.Throws<InvalidDataException>(()=>store.Save([p,p]));
        dir.Delete(true);
    }

    [SftpTheory, InlineData(false), InlineData(true)] public async Task LocalSftp(bool useKey)
    {
        await DriveTest(useKey,"YXWVUTSRQPONMLKJ".First(c=>!Mount.Occupied(c)),null);
    }
    [SftpTheory, InlineData(2)] public async Task ConcurrentServers(int count)
    {
        var letters="YXWVUTSRQPONMLKJ".Where(c=>!Mount.Occupied(c)).Take(count).ToArray();
        using var barrier=new Barrier(count);
        await Task.WhenAll(DriveTest(false,letters[0],barrier),DriveTest(true,letters[1],barrier));
    }
    static async Task DriveTest(bool useKey,char drive, Barrier? barrier)
    {
        var exe=Environment.GetEnvironmentVariable("CUROFS_TEST_RCLONE");
        if(string.IsNullOrEmpty(exe)) return;
        var root=Directory.CreateTempSubdirectory("CuroFS-sftp");
        var data=root.CreateSubdirectory("data");
        var first=data.CreateSubdirectory("first").FullName;
        var second=data.CreateSubdirectory("second path").FullName;
        File.WriteAllText(Path.Combine(first,"read.txt"),"SFTP ok");
        int port;
        using(var listener=new TcpListener(IPAddress.Loopback,0)){
            listener.Start();
            port=((IPEndPoint)listener.LocalEndpoint).Port;
        }
        var p=Example with {Port=port,Host="127.0.0.1",Letter=drive};
        var args=new ProcessStartInfo(exe){UseShellExecute=false,CreateNoWindow=true,RedirectStandardError=true};
        foreach(var arg in new[]{"serve","sftp",data.FullName,"--addr","127.0.0.1:"+port,"--user",p.Username,"--cache-dir",root.FullName,"--config","NUL","--authorized-keys",Path.Combine(root.FullName,"keys")})
            args.ArgumentList.Add(arg);

        var authKeys=Path.Combine(root.FullName,"keys");
        if(useKey){
            var filePath=Path.Combine(root.FullName,"client");
            var gen=new ProcessStartInfo("ssh-keygen.exe"){UseShellExecute=false,CreateNoWindow=true};
            foreach(var a in new[]{"-q","-t","ed25519","-f",filePath,"-N",""}) gen.ArgumentList.Add(a);
            using var tool=Process.Start(gen)!;
            await tool.WaitForExitAsync();
            Assert.Equal(0,tool.ExitCode);
            File.Copy(filePath+".pub",authKeys);
            p=p with{KeyFile=filePath,ProtectedSecret=""};
        }else File.WriteAllText(authKeys,"");
        args.Environment["RCLONE_PASS"]=useKey?Guid.NewGuid().ToString():p.Reveal();
        using var server=Process.Start(args)!;
        var mount=new Mount(p,exe,root.FullName);
        try{
            await Task.Delay(2500);
            if(server.HasExited) throw new Exception(await server.StandardError.ReadToEndAsync());
            Assert.Throws<InvalidDataException>(()=>Sftp.Check(p,_=>false));
            Sftp.Check(p,_=>true);
            Assert.Contains("second path",Sftp.Browse(p,"/",_=>false).Dirs);
            Assert.Throws<InvalidDataException>(()=>Sftp.Check(p with{HostKey="changed"},_=>true));
            if(!useKey) Assert.Throws<InvalidDataException>(()=>Sftp.Check(p with{ProtectedSecret=DriveProfile.Protect(Guid.NewGuid().ToString())},_=>true));
            var store=new ProfileStore(root.FullName);
            store.Save([p]);
            p=store.Load().Single();
            mount=new Mount(p,exe,root.FullName);
            var command=await mount.Build();
            if(!useKey) Assert.DoesNotContain(p.Reveal(),string.Join(" ",command.ArgumentList));
            await mount.Start();
            if(barrier!=null) Assert.True(await Task.Run(()=>barrier.SignalAndWait(TimeSpan.FromSeconds(35))));
            Assert.True(mount.Visible);
            Assert.Equal("SFTP ok",File.ReadAllText(p.Drive+@"\Bir\read.txt"));
            File.WriteAllText(p.Drive+@"\İki dizin\write.txt","winfsp ok");
            var file=Path.Combine(second,"write.txt");
            for(int i=0;i<40 && !File.Exists(file);i++) await Task.Delay(250);
            Assert.Equal("winfsp ok",File.ReadAllText(file));
            await Task.Delay(1500);
            await mount.Stop();
            Assert.False(Mount.Occupied(p.Letter));
        } finally {
            try { if(mount.Running) await mount.Stop(); }
            finally {
                if(!server.HasExited) {server.Kill(); await server.WaitForExitAsync();}
                if(!mount.Running) root.Delete(true);
            }
        }
    }
}
