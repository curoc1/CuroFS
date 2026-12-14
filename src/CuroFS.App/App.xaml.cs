using System;
using System.Linq;
using System.Threading;
using System.Windows;

namespace CuroFS.App;
public partial class App : Application
{
    Mutex? mutex;
    EventWaitHandle? signal;
    RegisteredWaitHandle? listener;
    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        mutex=new Mutex(true,@"Local\CuroFS.Desktop",out var first);
        signal=new EventWaitHandle(false,EventResetMode.AutoReset,@"Local\CuroFS.Show");
        if(!first){ if(!e.Args.Contains("--startup")) signal.Set(); Shutdown(); return; }
        try
        {
            var window=new MainWindow();
            MainWindow=window;
            listener=ThreadPool.RegisterWaitForSingleObject(signal,(_,_)=>Dispatcher.BeginInvoke(window.Restore),null,-1,false);
            if(!e.Args.Contains("--startup")) window.Restore();
            window.Begin();
        }
        catch(Exception ex){ MessageBox.Show("CuroFS açılamadı. Kayıtlar korundu.\n"+Core.SecretRedactor.Message(ex));Shutdown(1); }
    }
    protected override void OnExit(ExitEventArgs e)
    {
        listener?.Unregister(null);
        signal?.Dispose();
        mutex?.Dispose();
        base.OnExit(e);
    }
}
