using System.IO.Compression;
using System.Text.Json.Nodes;
using NativeUmm.Application.Abstractions;
using NativeUmm.Domain.Games;
using NativeUmm.Domain.Installation;
using NativeUmm.Domain.Mods;
using NativeUmm.Infrastructure.Mods;

internal static class ModInstallationChecks
{
    public static void Run(string root, Action<bool, string> check)
    {
        var gameRoot = Path.Combine(root, "recommended-installs");
        var managed = Path.Combine(gameRoot, "Managed");
        var layout = new GameInstallation(gameRoot, gameRoot, managed, Path.Combine(managed, "Assembly-CSharp.dll"),
            Path.Combine(managed, "UnityModManager"), Path.Combine(gameRoot, "Mods"), Path.Combine(root, "original.dll"));
        var appData = new TestAppData(root);
        var log = new TestLog();
        var mods = new FileModService(log, appData);
        void Install(string id, string version)
        {
            var zipPath = Path.Combine(root, id + ".zip");
            using (var zip = new ZipArchive(File.Create(zipPath), ZipArchiveMode.Create))
            {
                using var writer = new StreamWriter(zip.CreateEntry("Info.json").Open());
                writer.Write(new JsonObject { ["Id"] = id, ["DisplayName"] = id, ["Version"] = version }.ToJsonString());
            }
            mods.Install(layout, zipPath);
        }

        Install("JipperResourcePack", "1.5.2.0");
        var settingsPath = Path.Combine(layout.ModsPath, "JipperResourcePack", "Settings.json");
        var json = JsonNode.Parse(File.ReadAllText(settingsPath))!;
        check(json["Feature"]!["Status"]!["Setting"]!["ShowProgress"]!.GetValue<bool>(), "ZIP installation applies JRP defaults through FileModService");
        var viewer = json["Feature"]!["KeyViewer"]!["Setting"]!;
        viewer["KeyViewerStyle"] = 1;
        viewer["FootKeyViewerStyle"] = 2;
        viewer["key16"] = new JsonArray(97, 115, 100, 102, 103, 104, 106, 107, 108, 59, 113, 119, 101, 114, 116, 121);
        File.WriteAllText(settingsPath, json.ToJsonString());

        Install("KeyboardChatterBlocker", "0.1.2");
        var chatterPath = Path.Combine(layout.ModsPath, "KeyboardChatterBlocker", "Setting.json");
        var chatter = JsonNode.Parse(File.ReadAllText(chatterPath))!;
        check(chatter["inputInterval"]!.GetValue<int>() == 35 && chatter["enableKeyLimiter"]!.GetValue<bool>(), "ZIP installation configures chatter and syncs an existing JRP");
        var backup = File.ReadAllText(settingsPath + ".amm-backup");
        Install("JipperResourcePack", "1.5.2.0");
        json = JsonNode.Parse(File.ReadAllText(settingsPath))!;
        viewer = json["Feature"]!["KeyViewer"]!["Setting"]!;
        check(viewer["KeyViewerStyle"]!.GetValue<int>() == 1 && viewer["FootKeyViewerStyle"]!.GetValue<int>() == 2 && viewer["key16"]![0]!.GetValue<int>() == 97,
            "Updating a mod retains customized styles and key bindings");
        check(File.ReadAllText(settingsPath + ".amm-backup") == backup, "Mod updates retain the original settings backup");
        Install("TUFHelper", "3.1.1");
        var tuf = JsonNode.Parse(File.ReadAllText(Path.Combine(layout.ModsPath, "TUFHelper", "Settings.json")))!;
        check(tuf["IngameElementsSettings"]!["LevelInfo"]!["IsShowed"]!.GetValue<bool>() &&
            !tuf["IngameElementsSettings"]!["Combo"]!["IsShowed"]!.GetValue<bool>(), "ZIP installation configures TUF information and suppresses JRP duplicates");
        Install("EnhancedCountdown", "0.2.3");
        check(JsonNode.Parse(File.ReadAllText(Path.Combine(layout.ModsPath, "EnhancedCountdown", "UpdateSettings.json")))!["ReceiveBetaUpdates"]!.GetValue<bool>(),
            "ZIP installation enables beta updates in the current Countdown release");
        check(!log.Collect().Any(line => line.Level == "Warn"), "Fresh installation defaults complete without warnings");
        CheckAppBundleMods(root, check);
    }

    /// Mods that UMM's own macOS installer put inside the app bundle move to the game folder's Mods.
    private static void CheckAppBundleMods(string root, Action<bool, string> check)
    {
        var gameRoot = Path.Combine(root, "app-bundle-mods");
        var app = Path.Combine(gameRoot, "ADanceOfFireAndIce.app");
        var managed = Path.Combine(app, "Contents", "Resources", "Data", "Managed");
        Directory.CreateDirectory(managed);
        var entry = Path.Combine(managed, "UnityEngine.CoreModule.dll");
        var layout = new GameInstallation(gameRoot, app, managed, entry, Path.Combine(managed, "UnityModManager"),
            Path.Combine(gameRoot, "Mods"), entry + ".original_");
        var appData = new TestAppData(Path.Combine(root, "app-bundle-data"));
        var log = new TestLog();
        var mods = new FileModService(log, appData);
        var bundle = Path.Combine(app, "Mods");
        void Mod(string folder, string id, string version)
        {
            Directory.CreateDirectory(folder);
            File.WriteAllText(Path.Combine(folder, "Info.json"),
                new JsonObject { ["Id"] = id, ["DisplayName"] = id, ["Version"] = version }.ToJsonString());
        }
        string VersionOf(string folder) =>
            JsonNode.Parse(File.ReadAllText(Path.Combine(folder, "Info.json")))!["Version"]!.GetValue<string>();

        check(mods.ListAppMods(layout).Count == 0 && mods.MoveAppMods(layout) == new AppModsMove(0, 0),
            "A game with nothing inside the app bundle has no mods to move");

        Mod(Path.Combine(bundle, "Overlayer"), "Overlayer", "3.27.0");
        File.WriteAllText(Path.Combine(bundle, "Overlayer", "Settings.xml"), "<Settings />");
        Mod(Path.Combine(bundle, "JALib"), "JALib", "1.0.0.45");
        Mod(Path.Combine(bundle, "JALib-old"), "JALib", "1.0.0.40");
        Directory.CreateDirectory(Path.Combine(bundle, "NoInfo"));
        Directory.CreateDirectory(Path.Combine(bundle, ".hidden"));
        File.WriteAllText(Path.Combine(bundle, ".DS_Store"), "");
        Mod(Path.Combine(layout.ModsPath, "JALib"), "JALib", "1.0.0.46");

        var found = mods.ListAppMods(layout);
        check(found.Count == 4 &&
              found.Single(mod => mod.Folder == "Overlayer") is { Id: "Overlayer", DisplayName: "Overlayer", Version: "3.27.0", AlreadyInstalled: false } &&
              found.Single(mod => mod.Folder == "NoInfo") is { Id: "NoInfo", Version: "", AlreadyInstalled: false } &&
              found.Where(mod => mod.Id == "JALib").All(mod => mod.AlreadyInstalled),
            "Mods inside the app bundle are listed, with the ones the game folder already has marked");

        var moved = mods.MoveAppMods(layout);
        check(moved == new AppModsMove(2, 2), "Mods the game folder lacks move there; the others are kept aside");
        check(File.Exists(Path.Combine(layout.ModsPath, "Overlayer", "Settings.xml")) &&
              Directory.Exists(Path.Combine(layout.ModsPath, "NoInfo")),
            "A moved mod takes its settings along");
        check(VersionOf(Path.Combine(layout.ModsPath, "JALib")) == "1.0.0.46" &&
              Directory.GetDirectories(appData.RemovedMods).Count(dir => dir.EndsWith("_app", StringComparison.Ordinal)) == 2,
            "The game folder's copy stays and the bundle's copies go to removed-mods");
        check(Directory.Exists(Path.Combine(bundle, ".hidden")) && File.Exists(Path.Combine(bundle, ".DS_Store")) &&
              mods.ListAppMods(layout).Count == 0,
            "Hidden folders stay in the bundle, which then has nothing left to offer");

        Directory.Delete(Path.Combine(bundle, ".hidden"));
        Mod(Path.Combine(bundle, "TwinA"), "Twin", "1.0");
        Mod(Path.Combine(bundle, "TwinB"), "Twin", "1.1");
        check(mods.MoveAppMods(layout) == new AppModsMove(1, 1) && mods.List(layout).Count(mod => mod.Id == "Twin") == 1,
            "Two bundle folders with one Id never both end up in Mods");
        check(!Directory.Exists(bundle), "The emptied Mods folder is removed from the app bundle");

        Mod(Path.Combine(bundle, "Loose"), "Loose", "1.0");
        File.WriteAllText(Path.Combine(bundle, "readme.txt"), "");
        check(mods.MoveAppMods(layout) == new AppModsMove(1, 0) && File.Exists(Path.Combine(bundle, "readme.txt")),
            "A bundle Mods folder that still holds other files is left in place");

        if (!OperatingSystem.IsWindows())
        {
            Mod(Path.Combine(bundle, "Locked"), "Locked", "1.0");
            var mode = File.GetUnixFileMode(bundle);
            File.SetUnixFileMode(bundle, UnixFileMode.UserRead | UnixFileMode.UserExecute);
            try
            {
                mods.MoveAppMods(layout);
                check(false, "A bundle AMM cannot change stops the move");
            }
            catch (InstallFailure failure)
            {
                check(failure.Code == (OperatingSystem.IsMacOS() ? InstallFailureCode.AppManagement : InstallFailureCode.AccessDenied) &&
                      failure.RolledBack is null && Directory.Exists(Path.Combine(bundle, "Locked")) &&
                      !Directory.Exists(Path.Combine(layout.ModsPath, "Locked")),
                    "A blocked move reports why and leaves the mod inside the app bundle, with no copy in Mods");
            }
            finally
            {
                File.SetUnixFileMode(bundle, mode);
            }
        }

        var linux = layout with { AppPath = Path.Combine(gameRoot, "ADanceOfFireAndIce.x86_64") };
        check(mods.ListAppMods(linux).Count == 0, "Only the macOS app bundle is searched for mods");
    }

    private sealed class TestAppData(string root) : IAppDataPaths
    {
        public string Cache => Path.Combine(root, "cache");
        public string RemovedMods => Path.Combine(root, "removed-mods");
        public string RemovedUmm => Path.Combine(root, "removed-umm");
    }
    private sealed class TestLog : IOperationLog
    {
        private readonly List<OperationLogLine> lines = [];
        public void Begin() => lines.Clear();
        public void Info(string message) => lines.Add(new("Info", message));
        public void Warn(string message) => lines.Add(new("Warn", message));
        public void Fail(string message) => lines.Add(new("Fail", message));
        public IReadOnlyList<OperationLogLine> Collect() => lines;
    }
}
