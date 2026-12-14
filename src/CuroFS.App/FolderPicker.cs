using CuroFS.Core;
using System;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace CuroFS.App;
sealed class FolderPicker:Window
{
    readonly ListBox list=new(){FontSize=15};
    readonly TextBox path=new(){Padding=new Thickness(7),IsReadOnly=true};
    readonly DriveProfile profile;
    readonly Func<string,bool> trust;
    public string LocationPath=>path.Text;
    public FolderPicker(DriveProfile p,Func<string,bool> confirm)
    {
        profile=p; trust=confirm;
        Title="Klasöre çift tıkla • "+p.Name; Width=560;Height=480; WindowStartupLocation=WindowStartupLocation.CenterOwner;
        var panel=new DockPanel{Margin=new Thickness(16)};
        Content=panel;
        var row=new DockPanel{Margin=new Thickness(0,0,0,10)};
        var parent=new Button{Content="↑  Üst dizin",Padding=new Thickness(10,6,10,6)};
        parent.Click+=async (_,_)=>await Navigate(LocationPath.TrimEnd('/')+"/..");
        row.Children.Add(parent);row.Children.Add(path);
        DockPanel.SetDock(row,Dock.Top);panel.Children.Add(row);
        var ok=new Button{Content="Bu klasörü ekle",Padding=new Thickness(10),Margin=new Thickness(0,10,0,0)};
        ok.Click+=(_,_)=>DialogResult=true;
        DockPanel.SetDock(ok,Dock.Bottom);panel.Children.Add(ok);
        list.MouseDoubleClick+=async (_,_)=>{if(list.SelectedItem is string dir) await Navigate(LocationPath.TrimEnd('/')+"/"+dir);};
        panel.Children.Add(list);
    }
    public async Task LoadPath(string location){
        var result=await Task.Run(()=>Sftp.Browse(profile,location,trust));
        path.Text=result.Path;list.ItemsSource=result.Dirs;
    }
    async Task Navigate(string location){
        IsEnabled=false;
        try{await LoadPath(location);}
        catch(Exception ex){MessageBox.Show(this,SecretRedactor.Message(ex));}
        finally{IsEnabled=true;}
    }
}
