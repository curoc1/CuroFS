using CuroFS.Core;
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;
using Microsoft.Win32;
using Forms=System.Windows.Forms;

namespace CuroFS.App;

public partial class MainWindow : Window
{
    readonly AppPaths paths=AppPaths.ForCurrentUser();
    readonly ProfileStore store;
    readonly List<DriveProfile> profiles;
    readonly Dictionary<Guid,Mount> mounts=new();
    readonly HashSet<Guid> wanted=new();
    readonly Forms.NotifyIcon tray=new();
    readonly DispatcherTimer timer=new(){Interval=TimeSpan.FromSeconds(45)};
    const string Run=@"Software\Microsoft\Windows\CurrentVersion\Run";
    DriveProfile? current, verified;
    bool busy, loading, exiting;
    public MainWindow()
    {
        InitializeComponent();
        paths.EnsureCreated();
        store=new ProfileStore(paths.Root);
        profiles=store.Load();
        Startup.IsChecked=Registry.CurrentUser.OpenSubKey(Run)?.GetValue("CuroFS")!=null;
        ShowProfile(profiles.FirstOrDefault());
        tray.Text="CuroFS";
        tray.Icon=System.Drawing.Icon.ExtractAssociatedIcon(Environment.ProcessPath!) ?? System.Drawing.SystemIcons.Application;
        tray.DoubleClick+=(_,_)=>Restore();
        tray.ContextMenuStrip=new Forms.ContextMenuStrip();
        tray.ContextMenuStrip.Items.Add("CuroFS'i aç",null,(_,_)=>Restore());
        tray.ContextMenuStrip.Items.Add("Çıkış",null,(_,_)=>ExitApp(this,new RoutedEventArgs()));
        tray.Visible=true;
        Closing+=(_,e)=>{if(!exiting){e.Cancel=true;Hide();}};
        timer.Tick+=async (_,_)=>await Retry();
    }
    public void Restore(){Show();WindowState=WindowState.Normal;Activate();}
    public async void Begin(){
        foreach(var p in profiles.Where(p=>p.AutoMount)) wanted.Add(p.Id);
        timer.Start();
        await Retry();
    }
    async Task Retry()
    {
        if(busy) return;
        var pending=profiles.Where(p=>wanted.Contains(p.Id)&&!Running(p)).ToList();
        Buttons();
        if(pending.Count==0)return;
        await Work(async ()=>{
            foreach(var p in pending){
                try {await Connect(p,false);}
                catch(Exception e){
                    bool retry=e is System.Net.Sockets.SocketException or Renci.SshNet.Common.SshOperationTimeoutException;
                    if(!retry) wanted.Remove(p.Id);
                    Info($"{p.Name} • "+SecretRedactor.Message(e)+(retry?" 45 saniye sonra yeniden denenecek.":""));
                    if(!IsVisible && !retry) tray.ShowBalloonTip(5000,"CuroFS",Status.Text,Forms.ToolTipIcon.Warning);
                }
            }
        });
    }
    void Info(string text)=>Status.Text=text;
    bool Running(DriveProfile? p)=>p!=null && mounts.TryGetValue(p.Id,out var m) && m.Running;
    void Buttons(){
        bool running=Running(current);
        var state=running ? mounts[current!.Id].Visible?"Bağlı":"Disk görünmüyor" : "Bağlı değil";
        Connection.IsEnabled=Mapping.IsEnabled=SaveBtn.IsEnabled=!running;
        RemoveBtn.IsEnabled=current!=null && !running;
        StopBtn.IsEnabled=running || (current!=null && wanted.Contains(current.Id));
        OpenBtn.IsEnabled=running && mounts[current!.Id].Visible;
        SaveBtn.Content=current==null?"Kaydet ve bağla":"Diski bağla";
        Heading.Text=current==null?"Sunucu ekle":$"{current.Name}   ·   {current.Drive}   {state}";
    }
    async Task Work(Func<Task> action){
        if(busy)return;
        busy=true;PanelRoot.IsEnabled=false;
        try{await action();}
        catch(OperationCanceledException){Info("İşlem iptal edildi.");}
        catch(Exception ex){Info(SecretRedactor.Message(ex));}
        finally{PanelRoot.IsEnabled=true;busy=false;Buttons();}
    }
    void ShowProfile(DriveProfile? p)
    {
        loading=true;
        current=p; verified=p;
        Servers.ItemsSource=profiles.ToList();Servers.SelectedItem=p;
        Host.Text=p?.Host??"";Port.Text=(p?.Port??22).ToString();User.Text=p?.Username??"";
        DiskName.Text=p?.Name??"";
        Auth.SelectedIndex=string.IsNullOrEmpty(p?.KeyFile)?0:1;
        Password.Clear();KeyPath.Text=p?.KeyFile??"";
        PasswordLabel.Text=p?.ProtectedSecret.Length>0?"Parola kayıtlı • değiştirmek için yaz":Auth.SelectedIndex==1?"Anahtar parolası (varsa)":"Parola";
        var letters="VWXYUTSRQPONMLKJIHGFEDCBAZ".Where(c=>p?.Letter==c || (!Mount.Occupied(c)&&!profiles.Any(s=>s.Letter==c))).ToList();
        Letter.ItemsSource=letters;Letter.SelectedItem=p?.Letter??letters.FirstOrDefault();
        Folders.Items.Clear();
        if(p!=null) foreach(var f in p.Folders)Folders.Items.Add(f);
        Remote.Text="";Alias.Text="";
        Auto.IsChecked=p?.AutoMount??true;ReadOnly.IsChecked=p?.ReadOnly??false;
        Info(Running(p)?"Değişiklik yapmak için önce bağlantıyı kes.":p==null?"Klasör seçmezsen kullanıcı ev dizinin bağlanır.":"Kayıtlı bağlantı bilgilerini kullanabilir veya güncelleyebilirsin.");
        loading=false;Buttons();
    }
    void NewServer(object s,RoutedEventArgs e)=>ShowProfile(null);
    void SelectServer(object s,SelectionChangedEventArgs e){if(!loading && Servers.SelectedItem is DriveProfile p)ShowProfile(p);}
    void ChangeAuth(object s,SelectionChangedEventArgs e){
        if(KeyPanel==null)return;
        KeyPanel.Visibility=Auth.SelectedIndex==1?Visibility.Visible:Visibility.Collapsed;
        Password.Clear();
        PasswordLabel.Text=Auth.SelectedIndex==1?"Anahtar parolası (varsa)":"Parola";
    }
    void PickKey(object s,RoutedEventArgs e){
        var dlg=new OpenFileDialog{Title="SSH özel anahtarını seç",InitialDirectory=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),".ssh")};
        if(dlg.ShowDialog(this)==true) KeyPath.Text=dlg.FileName;
    }
    void ToggleStartup(object s,RoutedEventArgs e){
        try{
            using var k=Registry.CurrentUser.CreateSubKey(Run);
            if(Startup.IsChecked==true) k.SetValue("CuroFS","\""+Environment.ProcessPath+"\" --startup");
            else k.DeleteValue("CuroFS",false);
        }catch(Exception ex){Startup.IsChecked=Startup.IsChecked!=true;Info(SecretRedactor.Message(ex));}
    }
    void AddFolder(object s,RoutedEventArgs e){
        var path=Remote.Text.Trim();
        if(path.Length==0){Info("Uzak klasör yolunu gir.");return;}
        var name=Alias.Text.Trim();
        if(name.Length==0)name=path.TrimEnd('/').Split('/').Last();
        if(name.Length==0)name="Kök";
        Folders.Items.Add(new Folder(name,path));Remote.Clear();Alias.Clear();
    }
    void RemoveFolder(object s,RoutedEventArgs e){
        if(Folders.SelectedItem is Folder f)Folders.Items.Remove(f);
    }
    DriveProfile Read()
    {
        if(Letter.SelectedItem is not char letter)throw new InvalidDataException("Boş sürücü harfi yok.");
        if(!int.TryParse(Port.Text,out int port))throw new InvalidDataException("Port numarası geçersiz.");
        var host=Host.Text.Trim();
        var user=User.Text.Trim();
        var file=Auth.SelectedIndex==1?KeyPath.Text.Trim():"";
        if(Auth.SelectedIndex==1 && file.Length==0)throw new InvalidDataException("Özel anahtar seç.");
        bool same=current!=null && host==current.Host && port==current.Port && user==current.Username && file==current.KeyFile;
        var trusted=verified?.Host==host && verified.Port==port?verified:null;
        var p=new DriveProfile{
            Id=current?.Id??Guid.NewGuid(),Host=host,Username=user,Port=port,KeyFile=file,Letter=letter,
            Name=DiskName.Text.Trim() is {Length:>0} name?name:host.Length<=32&&!host.Contains(':')?host:"CuroFS",
            ProtectedSecret=Password.Password.Length==0 && same?current!.ProtectedSecret:DriveProfile.Protect(Password.Password),
            HostKey=trusted?.HostKey??"",Algorithm=trusted?.Algorithm??"",
            Folders=Folders.Items.Cast<Folder>().ToList(),AutoMount=Auto.IsChecked==true,ReadOnly=ReadOnly.IsChecked==true};
        p.Validate(false);
        return p;
    }
    bool Trust(DriveProfile p,string fingerprint)=>Dispatcher.Invoke(()=>MessageBox.Show(this,
        $"{p.Host}:{p.Port}\n\n{fingerprint}\n\nBu parmak izini sunucu sahibinden doğruladıysan bağlantıyı onayla.",
        "SSH sunucusunu doğrula",MessageBoxButton.YesNo,MessageBoxImage.Question,MessageBoxResult.No)==MessageBoxResult.Yes);
    async void Browse(object s,RoutedEventArgs e)=>await Work(async ()=>{
        var p=Read();
        Info("Klasörler alınıyor…");
        var browser=new FolderPicker(p,f=>Trust(p,f)){Owner=this};
        await browser.LoadPath("");
        verified=p;
        if(browser.ShowDialog()==true){Remote.Text=browser.LocationPath;AddFolder(s,e);}
        Info("Seçtiğin her klasör bu diskte ayrı görünür.");
    });
    async Task Connect(DriveProfile p,bool save)
    {
        Info($"{p.Name} • SSH bağlantısı doğrulanıyor…");
        await Task.Run(()=>Sftp.Check(p,f=>save && Trust(p,f)));
        if(save){
            var next=profiles.Where(x=>x.Id!=p.Id).Append(p).ToList();
            store.Save(next);profiles.Clear();profiles.AddRange(next);
            ShowProfile(p);
        }
        Info($"{p.Name} • Disk hazırlanıyor…");
        var mount=new Mount(p,Path.Combine(AppContext.BaseDirectory,"rclone.exe"),paths.Cache);
        mounts[p.Id]=mount;
        await mount.Start();
        wanted.Add(p.Id);
        Info($"{p.Drive} hazır. {p.Folders.Count} klasör bağlandı.");
    }
    async void SaveConnect(object s,RoutedEventArgs e)=>await Work(async ()=>{
        if(Remote.Text.Trim().Length>0) AddFolder(s,e);
        var p=Read();
        if(p.Folders.Count==0){
            Info("Ev dizini alınıyor…");
            var home=await Task.Run(()=>Sftp.Visit(p,f=>Trust(p,f),client=>client.WorkingDirectory));
            verified=p;
            p.Folders.Add(new Folder("Ev",home));
        }
        p.Validate(); await Connect(p,true);
    });
    async void Disconnect(object s,RoutedEventArgs e)=>await Work(async ()=>{
        if(current==null)return;
        wanted.Remove(current.Id);
        if(mounts.TryGetValue(current.Id,out var mount)) await mount.Stop();
        Info("Bağlantı kesildi. Sunucu kaydı korundu.");
    });
    async void RemoveProfile(object s,RoutedEventArgs e)=>await Work(()=>{
        if(current!=null && !Running(current) && MessageBox.Show(this,"Bu bilgisayardaki bağlantı kaydı kaldırılsın mı? Sunucudaki dosyalara dokunulmaz.","CuroFS",MessageBoxButton.YesNo)==MessageBoxResult.Yes){
            var next=profiles.Where(p=>p.Id!=current.Id).ToList();
            store.Save(next);profiles.Clear();profiles.AddRange(next);wanted.Remove(current.Id);
            ShowProfile(profiles.FirstOrDefault());
        }
        return Task.CompletedTask;
    });
    async void OpenDisk(object s,RoutedEventArgs e)=>await Work(()=>{
        if(current!=null && Running(current))Process.Start(new ProcessStartInfo(current.Drive+@"\"){UseShellExecute=true});
        return Task.CompletedTask;
    });
    async void ExitApp(object s,RoutedEventArgs e){
        if(busy){Restore();return;}
        Restore();
        await Work(async ()=>{
            foreach(var mount in mounts.Values)await mount.Stop();
            timer.Stop();exiting=true;tray.Dispose();Application.Current.Shutdown();
        });
    }
}
