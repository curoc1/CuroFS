using System.Diagnostics;
Process.Start(new ProcessStartInfo(Path.Combine(AppContext.BaseDirectory,"CuroFS.App.exe"),"--startup"){UseShellExecute=false});
