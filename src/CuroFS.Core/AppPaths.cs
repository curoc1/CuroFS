namespace CuroFS.Core;

public sealed record AppPaths(
    string Root,
    string Profiles,
    string Logs,
    string Runtime,
    string Cache)
{
    public static AppPaths ForCurrentUser()
    {
        var localAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        var root = Path.Combine(localAppData, ProductInfo.ConfigDirectoryName);

        return new AppPaths(
            Root: root,
            Profiles: Path.Combine(root, "profiles"),
            Logs: Path.Combine(root, "logs"),
            Runtime: Path.Combine(root, "runtime"),
            Cache: Path.Combine(root, "cache"));
    }

    public void EnsureCreated()
    {
        Directory.CreateDirectory(Root);
        Directory.CreateDirectory(Profiles);
        Directory.CreateDirectory(Logs);
        Directory.CreateDirectory(Runtime);
        Directory.CreateDirectory(Cache);
    }
}
