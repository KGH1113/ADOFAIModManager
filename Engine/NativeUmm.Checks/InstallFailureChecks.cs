using System.Text.Json;
using NativeUmm.Domain.Games;
using NativeUmm.Domain.Installation;
using NativeUmm.Infrastructure.Installation;

internal static class InstallFailureChecks
{
    public static void Run(string root, Action<bool, string> check)
    {
        CheckCodes(root, check);
        CheckRollback(root, check);
        CheckChecksBeforeChanges(root, check);
        CheckJson(check);
    }

    private static void CheckCodes(string root, Action<bool, string> check)
    {
        check(InstallErrorClassifier.IsFileInUse(unchecked((int)0x80070020)) && InstallErrorClassifier.IsFileInUse(26),
            "A Windows sharing violation and a busy Unix file are files in use");
        check(InstallErrorClassifier.IsDiskFull(unchecked((int)0x80070070)) && InstallErrorClassifier.IsDiskFull(28) &&
              !InstallErrorClassifier.IsDiskFull(5),
            "ERROR_DISK_FULL and ENOSPC mean a full disk, other codes do not");
        check(InstallErrorClassifier.IsAccessDenied(new IOException("denied", unchecked((int)0x80070005))) &&
              InstallErrorClassifier.IsAccessDenied(new IOException("denied", 13)) == !OperatingSystem.IsWindows() &&
              !InstallErrorClassifier.IsAccessDenied(new IOException("cross-device", 18)),
            "A refused Unix rename is access denied, a move to another volume is not");

        var app = Path.Combine(root, "codes", "ADanceOfFireAndIce.app");
        var inside = Path.Combine(app, "Contents", "Resources", "Data", "Managed", "UnityModManager", "0Harmony.dll");
        check(InstallErrorClassifier.AccessCode(inside, app, windows: false, mac: true, controlledFolderAccess: false) ==
              InstallFailureCode.AppManagement, "Writes inside a Mac app bundle need App Management");
        check(InstallErrorClassifier.AccessCode(Path.Combine(root, "codes", "Mods", "a"), app, false, true, false) ==
              InstallFailureCode.AccessDenied, "Writes outside the bundle are plain permission problems on macOS");
        check(InstallErrorClassifier.AccessCode(inside, app, windows: true, mac: false, controlledFolderAccess: true) ==
              InstallFailureCode.ControlledFolderAccess, "A protected folder under Controlled Folder Access is named as such");
        check(InstallErrorClassifier.AccessCode(inside, app, windows: true, mac: false, controlledFolderAccess: false) ==
              InstallFailureCode.AccessDenied, "Other Windows permission errors stay generic");

        var game = DoorstopInstallationChecks.LinuxGame(Path.Combine(root, "codes-game"));
        var missingFile = new FileNotFoundException("missing", game.EntryAssemblyPath);
        check(InstallErrorClassifier.Classify(missingFile, game, game.EntryAssemblyPath).Code == InstallFailureCode.GameFilesInvalid,
            "A missing game file in an existing game is damage Steam can repair");
        var gone = new GameInstallation(Path.Combine(root, "gone"), Path.Combine(root, "gone", "game"),
            Path.Combine(root, "gone", "Managed"), Path.Combine(root, "gone", "Managed", "UnityEngine.CoreModule.dll"),
            Path.Combine(root, "gone", "Managed", "UnityModManager"), Path.Combine(root, "gone", "Mods"),
            Path.Combine(root, "gone", "Managed", "UnityEngine.CoreModule.dll.original_"));
        check(InstallErrorClassifier.Classify(new DirectoryNotFoundException("gone"), gone, gone.ManagerPath).Code ==
              InstallFailureCode.GameNotFound, "A game folder that disappeared is reported as not found");
        check(InstallErrorClassifier.Classify(new IOException("in use", unchecked((int)0x80070020)), game, game.ManagerPath).Code ==
              InstallFailureCode.FileInUse, "Sharing violations are classified as files in use");
        var full = InstallErrorClassifier.Classify(new IOException("full", unchecked((int)0x80070070)), game, game.ManagerPath);
        check(full.Code == InstallFailureCode.DiskFull && full.Path == game.ManagerPath, "A full disk keeps the path it was writing");
        check(InstallErrorClassifier.Classify(new BadImageFormatException("bad"), game, game.EntryAssemblyPath).Code ==
              InstallFailureCode.GameFilesInvalid, "An unreadable game assembly is a damaged game file");
        check(InstallErrorClassifier.Classify(new InvalidOperationException("odd"), game, game.ManagerPath).Code ==
              InstallFailureCode.Unknown, "Anything else stays unknown with its message");
    }

    private static void CheckRollback(string root, Action<bool, string> check)
    {
        var game = DoorstopInstallationChecks.LinuxGame(Path.Combine(root, "rollback-game"));
        DoorstopInstallationChecks.WriteAssembly(game.EntryAssemblyPath, hooked: false);
        var core = File.ReadAllBytes(game.EntryAssemblyPath);
        Directory.CreateDirectory(game.ManagerPath);
        var manager = Path.Combine(game.ManagerPath, "UnityModManager.dll");
        var harmony = Path.Combine(game.ManagerPath, "0Harmony.dll");
        File.WriteAllText(manager, "old manager");
        File.WriteAllText(harmony, "old harmony");
        File.SetAttributes(harmony, File.GetAttributes(harmony) | FileAttributes.ReadOnly);
        // A folder where dnlib.dll belongs makes the fourth payload copy fail after three files changed.
        Directory.CreateDirectory(Path.Combine(game.ManagerPath, "dnlib.dll"));

        InstallFailure? failure = null;
        try
        {
            DoorstopInstallationChecks.InstallerFor(root)
                .InstallAsync(game, DoorstopInstallationChecks.PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        }
        catch (InstallFailure error)
        {
            failure = error;
        }

        check(failure is { RolledBack: true } && failure.Path == Path.Combine(game.ManagerPath, "dnlib.dll"),
            "A failed update reports the file it stopped at and that it put the game back");
        check(File.ReadAllText(manager) == "old manager" && File.ReadAllText(harmony) == "old harmony",
            "Files replaced before the failure, read-only ones included, are restored");
        check(!File.Exists(Path.Combine(game.ManagerPath, "UnityModManager.xml")),
            "Files the failed update added are removed again");
        check(File.ReadAllBytes(game.EntryAssemblyPath).AsSpan().SequenceEqual(core),
            "The game assembly is untouched when the update stops before patching it");

        // Windows refuses to delete read-only files when the checks clean up.
        foreach (var file in Directory.EnumerateFiles(game.ManagerPath))
            File.SetAttributes(file, FileAttributes.Normal);
    }

    private static void CheckChecksBeforeChanges(string root, Action<bool, string> check)
    {
        var game = DoorstopInstallationChecks.LinuxGame(Path.Combine(root, "no-core-game"));
        InstallFailure? failure = null;
        try
        {
            DoorstopInstallationChecks.InstallerFor(root)
                .InstallAsync(game, DoorstopInstallationChecks.PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        }
        catch (InstallFailure error)
        {
            failure = error;
        }
        check(failure is { Code: InstallFailureCode.GameFilesInvalid, RolledBack: null } &&
              !Directory.Exists(game.ManagerPath),
            "A missing game assembly stops the install before any file changes");

        // An unreadable game assembly is found before anything changes.
        var empty = DoorstopInstallationChecks.LinuxGame(Path.Combine(root, "empty-core-game"));
        File.WriteAllBytes(empty.EntryAssemblyPath, []);
        failure = null;
        try
        {
            DoorstopInstallationChecks.InstallerFor(root)
                .InstallAsync(empty, DoorstopInstallationChecks.PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        }
        catch (InstallFailure error)
        {
            failure = error;
        }
        check(failure is { Code: InstallFailureCode.GameFilesInvalid, RolledBack: null } &&
              failure.Path == empty.EntryAssemblyPath &&
              !File.Exists(Path.Combine(empty.ManagerPath, "UnityModManager.dll")),
            "An unreadable game assembly is reported as damaged game files before anything is copied");
    }

    private static void CheckJson(Action<bool, string> check)
    {
        var failure = new InstallFailure(InstallFailureCode.DiskFull, "Not enough free space.", "/games/ADOFAI",
            new IOException("No space left on device", 28))
        {
            Drive = "/", FreeBytes = 1024, RequiredBytes = 4096
        }.WithRollback(true);
        using (var json = JsonDocument.Parse(EngineErrorJson.Write(failure)))
        {
            var r = json.RootElement;
            check(!r.GetProperty("ok").GetBoolean() && r.GetProperty("errorCode").GetString() == "disk_full" &&
                  r.GetProperty("errorPath").GetString() == "/games/ADOFAI" &&
                  r.GetProperty("errorDetail").GetString() == "IOException: No space left on device" &&
                  r.GetProperty("rolledBack").GetBoolean() && r.GetProperty("freeBytes").GetInt64() == 1024 &&
                  r.GetProperty("requiredBytes").GetInt64() == 4096 && r.GetProperty("drive").GetString() == "/",
                "Install failures carry their code, path, raw message, rollback and space details");
        }
        using (var json = JsonDocument.Parse(EngineErrorJson.Write(new InvalidOperationException(InstallFailureCode.GameRunning))))
            check(json.RootElement.GetProperty("errorCode").GetString() == "game_running" &&
                  json.RootElement.GetProperty("error").GetString() == "game_running",
                "A running game keeps its existing error and gains the same code");
        using (var json = JsonDocument.Parse(EngineErrorJson.Write(new ArgumentException("bad request"))))
            check(!json.RootElement.TryGetProperty("errorCode", out _) &&
                  json.RootElement.GetProperty("error").GetString() == "bad request",
                "Other requests keep their message without inventing a code");
    }
}
