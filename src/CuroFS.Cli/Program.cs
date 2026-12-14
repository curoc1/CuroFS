using CuroFS.Core;
var store = new ProfileStore(AppPaths.ForCurrentUser().Root);
switch(args.FirstOrDefault())
{
    case "status":
        foreach(var p in store.Load())
            Console.WriteLine($"{p}  {p.Folders.Count} klasör  {(Mount.Occupied(p.Letter)?"Harf kullanımda":"Harf boş")}");
        break;
    case "doctor":
        foreach(var file in new[]{Path.Combine(AppContext.BaseDirectory,"rclone.exe"),
           Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86),"WinFsp","bin","winfsp-x64.dll")})
        {
            Console.WriteLine($"{Path.GetFileName(file)}: {(File.Exists(file)?"OK":"Eksik")}");
            if(!File.Exists(file)) Environment.ExitCode=1;
        }
        break;
    case "version": Console.WriteLine("CuroFS 1.0.0"); break;
    default: Console.WriteLine("CuroFS.Cli.exe status | doctor | version");break;
}
