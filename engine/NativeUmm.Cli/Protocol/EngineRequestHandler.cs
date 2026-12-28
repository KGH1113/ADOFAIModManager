using System.Buffers;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using dnlib.DotNet;
using NativeUmm.Application.Abstractions;
using NativeUmm.Domain.Games;
using NativeUmm.Domain.Installation;
using NativeUmm.Domain.Mods;
using NativeUmm.Infrastructure.Games;
using NativeUmm.Infrastructure.Installation;
using NativeUmm.Infrastructure.Presets;

namespace NativeUmm.Cli.Protocol;

internal sealed class EngineRequestHandler(
    IGameLocator gameLocator,
    IArchitectureReader architectureReader,
    IUmmInstaller installer,
    IModService modService,
    IOperationLog log,
    IGameProcessProbe processProbe,
    ModPresetService presets)
{
    public string Handle(string requestJson)
    {
        string? action;
        string? gamePath;
        string? payloadDir;
        string? zipPath;
        string? modPath;
        string? modId;
        var urls = new List<string>();
        bool forcePayload;
        bool? enabled;
        string? presetKind;
        bool[] presetValues;
        int[] keyBindings;
        int keyViewerStyle;
        string? shortcutKey;
        int shortcutModifiers;
        string? accountId;
        bool launchOptionRequested;
        bool skipLaunchOption;

        using (var doc = JsonDocument.Parse(requestJson))
        {
            var root = doc.RootElement;
            action = root.TryGetProperty("action", out var a) ? a.GetString() : null;
            gamePath = root.TryGetProperty("gamePath", out var g) ? g.GetString() : null;
            payloadDir = root.TryGetProperty("payloadDir", out var p) ? p.GetString() : null;
            zipPath = root.TryGetProperty("zipPath", out var z) ? z.GetString() : null;
            modPath = root.TryGetProperty("path", out var pp) ? pp.GetString() : null;
            modId = root.TryGetProperty("modId", out var mid) ? mid.GetString() : null;
            forcePayload = root.TryGetProperty("forcePayload", out var f) && f.ValueKind == JsonValueKind.True;
            enabled = root.TryGetProperty("enabled", out var e) &&
                (e.ValueKind == JsonValueKind.True || e.ValueKind == JsonValueKind.False)
                ? e.GetBoolean()
                : null;
            presetKind = root.TryGetProperty("presetKind", out var pk) ? pk.GetString() : null;
            presetValues = root.TryGetProperty("presetValues", out var pv) && pv.ValueKind == JsonValueKind.Array
                ? pv.EnumerateArray().Select(value => value.GetBoolean()).ToArray() : [];
            keyBindings = root.TryGetProperty("keyBindings", out var kb) && kb.ValueKind == JsonValueKind.Array
                ? kb.EnumerateArray().Select(value => value.GetInt32()).ToArray() : [];
            keyViewerStyle = root.TryGetProperty("keyViewerStyle", out var ks) && ks.ValueKind == JsonValueKind.Number
                ? ks.GetInt32() : 10;
            shortcutKey = root.TryGetProperty("shortcutKey", out var sk) ? sk.GetString() : null;
            shortcutModifiers = root.TryGetProperty("shortcutModifiers", out var sm) && sm.ValueKind == JsonValueKind.Number ? sm.GetInt32() : 0;
            accountId = root.TryGetProperty("accountId", out var acc) && acc.ValueKind == JsonValueKind.String ? acc.GetString() : null;
            // "launchOption": true or { "accountId": "..." } means the app quit Steam to write it;
            // false installs without touching it, for a person who pastes it in Steam instead.
            launchOptionRequested = false;
            skipLaunchOption = false;
            if (root.TryGetProperty("launchOption", out var lo))
            {
                launchOptionRequested = lo.ValueKind is JsonValueKind.True or JsonValueKind.Object;
                skipLaunchOption = lo.ValueKind == JsonValueKind.False;
                if (lo.ValueKind == JsonValueKind.Object && lo.TryGetProperty("accountId", out var loAccount) &&
                    loAccount.ValueKind == JsonValueKind.String)
                    accountId = loAccount.GetString();
            }
            if (root.TryGetProperty("urls", out var arr) && arr.ValueKind == JsonValueKind.Array)
                foreach (var item in arr.EnumerateArray())
                {
                    var u = item.GetString();
                    if (!string.IsNullOrWhiteSpace(u)) urls.Add(u);
                }
        }

        // The app polls this every few seconds, so it skips locating the game and the log.
        if (action == "gamerunning") return BuildGameRunning();

        log.Begin();

        var layout = gameLocator.Locate(string.IsNullOrWhiteSpace(gamePath) ? null : gamePath);
        if (layout is null)
            return BuildResponse(null, null, null, null, detected: false,
                error: "A Dance of Fire and Ice was not found. Select the game application or folder.");

        var bundled = ReadBundledPayload(payloadDir);
        InstallResult? installResult = null;
        LaunchOptionResult? launchResult = null;
        if (action is "install" or "setlaunchoption" or "remove" or "restore" or "installmod" or "installmods" or "setmodenabled" or "uninstallmod" or "restoremod" or "removemod" or "moveappmods" or "savepreset" or "onboardingsetup" or "savejrpkeys" or "saveummshortcut")
        {
            if (processProbe.IsRunning()) throw new InvalidOperationException(InstallFailureCode.GameRunning);
        }

        switch (action)
        {
            case "ummshortcut":
            case "saveummshortcut":
                var shortcuts = new UmmShortcutService();
                var shortcut = action == "saveummshortcut"
                    ? shortcuts.Save(layout.ManagerPath, shortcutKey ?? "", shortcutModifiers)
                    : shortcuts.Load(layout.ManagerPath);
                var shortcutBuffer = new ArrayBufferWriter<byte>();
                using (var writer = new Utf8JsonWriter(shortcutBuffer))
                {
                    writer.WriteStartObject();
                    writer.WriteBoolean("ok", true);
                    writer.WriteBoolean("detected", true);
                    writer.WriteStartObject("ummShortcut");
                    writer.WriteString("keyCode", shortcut.KeyCode);
                    writer.WriteNumber("modifiers", shortcut.Modifiers);
                    writer.WriteEndObject();
                    writer.WriteEndObject();
                }
                return Encoding.UTF8.GetString(shortcutBuffer.WrittenSpan);
            case "status":
                break;
            case "install":
                installResult = installer.InstallAsync(layout, payloadDir, forcePayload,
                    new InstallOptions(launchOptionRequested, accountId, skipLaunchOption)).GetAwaiter().GetResult();
                launchResult = installResult.LaunchOption;
                break;
            case "setlaunchoption":
                launchResult = installer.SetLaunchOption(layout, accountId);
                break;
            case "remove":
                installer.RemoveHook(layout);
                break;
            case "restore":
                installer.RestoreOriginal(layout);
                break;
            case "mods":
                return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: null);
            case "installmod":
                if (string.IsNullOrWhiteSpace(zipPath))
                    return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: "No zip path provided.");
                modService.Install(layout, zipPath);
                return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: null);
            case "inspectmod":
                if (string.IsNullOrWhiteSpace(zipPath))
                    return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: "No zip path provided.");
                return BuildInspection(modService.Inspect(layout, zipPath));
            case "setmodenabled":
                if (string.IsNullOrWhiteSpace(modId) || enabled is null)
                    return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: "No mod state provided.");
                modService.SetEnabled(layout, modId, enabled.Value);
                return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: null);
            case "installmods":
                foreach (var url in urls)
                {
                    try { modService.InstallFromUrlAsync(layout, url).GetAwaiter().GetResult(); }
                    catch (Exception ex) { log.Fail($"Failed to install {url}: {ex.Message}"); }
                }
                return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: null);
            case "uninstallmod":
                if (!string.IsNullOrWhiteSpace(modPath))
                    modService.Uninstall(layout, modPath);
                return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: null);
            case "restoremod":
                if (!string.IsNullOrWhiteSpace(modPath))
                    modService.Restore(layout, modPath);
                return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: null);
            case "removemod":
                if (!string.IsNullOrWhiteSpace(modPath))
                    modService.Remove(layout, modPath);
                return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: null);
            case "moveappmods":
                var appModsMove = modService.MoveAppMods(layout);
                return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: null,
                    appModsMove: appModsMove);
            case "logtail":
                return BuildLogTail(Path.Combine(layout.ManagerPath, "Log.txt"));
            case "gamelog":
                return BuildLogTail(GameLogLocator.PlayerLog(layout));
            case "onboardingsetup":
                new OnboardingSetupService().Apply(modService.List(layout), presetKind ?? "");
                return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: null);
            case "jrpkeys":
            case "savejrpkeys":
                var setup = new OnboardingSetupService();
                var bindings = action == "savejrpkeys"
                    ? setup.SaveKeys(modService.List(layout), keyBindings, keyViewerStyle)
                    : setup.LoadKeys(modService.List(layout));
                return BuildKeyBindings(bindings);
            case "preset":
            case "savepreset":
                var mod = modService.List(layout).FirstOrDefault(m => m.Installed && m.Id.Equals(modId, StringComparison.OrdinalIgnoreCase))
                    ?? throw new InvalidDataException("Install the mod before changing its settings.");
                if (action == "savepreset") presets.Save(mod, presetKind ?? "", presetValues);
                return BuildPreset(presets.Load(mod, presetKind ?? ""));
            default:
                return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: $"Unknown action: {action}");
        }

        return BuildResponse(layout, installer.ReadStatus(layout), bundled, modService.List(layout), detected: true, error: null,
            installer.ReadLaunch(layout, accountId), launchResult, installResult);
    }

    private string BuildResponse(GameInstallation? layout, InstallStatus? status, BundledPayload? bundled,
        List<ModInfo>? mods, bool detected, string? error,
        LaunchStatus? launch = null, LaunchOptionResult? launchResult = null, InstallResult? installResult = null,
        AppModsMove? appModsMove = null)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var w = new Utf8JsonWriter(buffer))
        {
            w.WriteStartObject();
            w.WriteBoolean("ok", error is null);
            w.WriteBoolean("detected", detected);
            w.WriteBoolean("gameRunning", processProbe.IsRunning());
            if (error is not null)
                w.WriteString("error", error);
            if (bundled?.Manager is not null)
                w.WriteString("bundledVersion", bundled.Manager.ToString());
            if (status is not null && bundled is not null)
                w.WriteBoolean("ummUpdateAvailable", bundled.Upgrades(status));
            if (bundled?.Doorstop is not null)
                w.WriteString("bundledDoorstopVersion", bundled.Doorstop);
            if (launch is not null)
            {
                w.WriteBoolean("steamRunning", launch.SteamRunning);
                WriteLaunch(w, launch);
            }
            if (launchResult is not null)
            {
                w.WriteStartObject("launchOptionResult");
                w.WriteString("outcome", launchResult.Outcome);
                if (launchResult.Reason is not null)
                    w.WriteString("reason", launchResult.Reason);
                w.WriteEndObject();
            }
            if (installResult is not null)
            {
                w.WriteBoolean("gameFilesRestored", installResult.GameFilesRestored);
                w.WriteBoolean("assemblyPatchKept", installResult.AssemblyPatchKept);
            }

            w.WriteStartObject("status");
            if (layout is not null)
            {
                w.WriteString("gameRoot", layout.GameRoot);
                w.WriteString("appPath", layout.AppPath);
                w.WriteString("managedPath", layout.ManagedPath);
                w.WriteString("modsPath", layout.ModsPath);
                w.WriteString("processArch", RuntimeInformation.ProcessArchitecture.ToString());
                w.WriteString("gameArch", SafeArch(layout));
                var branch = SteamBranchReader.Read(layout.GameRoot);
                if (branch.Branch is not null) w.WriteString("steamBranch", branch.Branch);
                w.WriteBoolean("alphaInstalled", branch.AlphaInstalled);
            }
            if (status is not null)
            {
                w.WriteBoolean("hookInstalled", status.HookInstalled);
                w.WriteString("injectionMethod", status.Injection.ToProtocol());
                w.WriteBoolean("managerInstalled", status.ManagerInstalled);
                if (status.ManagerVersion is not null)
                    w.WriteString("managerVersion", status.ManagerVersion);
                if (status.HarmonyVersion is not null)
                    w.WriteString("harmonyVersion", status.HarmonyVersion);
                w.WriteBoolean("hasBackup", status.HasOriginalBackup);
                w.WriteBoolean("doorstopInstalled", status.DoorstopInstalled);
                w.WriteBoolean("assemblyPatchKept", status.AssemblyPatchKept);
                if (status.DoorstopVersion is not null)
                    w.WriteString("doorstopVersion", status.DoorstopVersion);
                w.WriteString("backupPath", status.OriginalBackupPath);
                if (status.Warning is not null)
                    w.WriteString("warning", status.Warning);
            }
            w.WriteEndObject();

            if (mods is not null)
            {
                w.WriteStartArray("mods");
                foreach (var mod in mods)
                {
                    w.WriteStartObject();
                    w.WriteString("id", mod.Id);
                    w.WriteString("name", mod.DisplayName);
                    w.WriteString("version", mod.Version);
                    if (mod.ManagerVersion is not null)
                        w.WriteString("managerVersion", mod.ManagerVersion);
                    if (mod.HomePage is not null)
                        w.WriteString("homePage", mod.HomePage);
                    w.WriteString("path", mod.Path);
                    w.WriteString("status", mod.Status);
                    w.WriteBoolean("installed", mod.Installed);
                    w.WriteBoolean("enabled", mod.Enabled);
                    if (mod.Requirements.Count > 0)
                    {
                        w.WriteStartArray("requirements");
                        foreach (var req in mod.Requirements)
                        {
                            w.WriteStartObject();
                            w.WriteString("id", req.Id);
                            if (req.Version is not null)
                                w.WriteString("version", req.Version);
                            w.WriteString("state", req.State);
                            w.WriteEndObject();
                        }
                        w.WriteEndArray();
                    }
                    w.WriteEndObject();
                }
                w.WriteEndArray();
            }

            // Mods that UMM's own macOS installer left inside the app bundle, for AMM to offer to move.
            var appMods = layout is null ? [] : modService.ListAppMods(layout);
            if (appMods.Count > 0)
            {
                w.WriteStartArray("appMods");
                foreach (var mod in appMods)
                {
                    w.WriteStartObject();
                    w.WriteString("folder", mod.Folder);
                    w.WriteString("id", mod.Id);
                    w.WriteString("name", mod.DisplayName);
                    w.WriteString("version", mod.Version);
                    w.WriteBoolean("alreadyInstalled", mod.AlreadyInstalled);
                    w.WriteEndObject();
                }
                w.WriteEndArray();
            }
            if (appModsMove is not null)
            {
                w.WriteStartObject("appModsMove");
                w.WriteNumber("moved", appModsMove.Moved);
                w.WriteNumber("kept", appModsMove.Kept);
                w.WriteEndObject();
            }

            WriteLog(w);
            w.WriteEndObject();
        }

        return Encoding.UTF8.GetString(buffer.WrittenSpan);
    }

    private static string BuildLogTail(string logPath)
    {
        // Startup errors can be thousands of lines behind the last Unity messages.
        // Bound both the input size and the number of rows the viewer has to index.
        const int maxBytes = 1024 * 1024;
        const int maxLines = 10_000;
        var exists = File.Exists(logPath);
        var text = "";
        if (exists)
        {
            using var stream = new FileStream(logPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            var offset = stream.Length - maxBytes;
            // Include the preceding newline when the window starts on a line boundary.
            if (offset > 0) stream.Seek(offset - 1, SeekOrigin.Begin);
            using var reader = new StreamReader(stream);
            if (offset > 0) reader.ReadLine();
            text = reader.ReadToEnd().TrimEnd('\r', '\n');
            var remaining = maxLines;
            for (var i = text.Length - 1; i >= 0; i--)
            {
                if (text[i] == '\n' && --remaining == 0)
                {
                    text = text[(i + 1)..];
                    break;
                }
            }
        }

        var buffer = new ArrayBufferWriter<byte>();
        using (var w = new Utf8JsonWriter(buffer))
        {
            w.WriteStartObject();
            w.WriteBoolean("ok", true);
            w.WriteBoolean("detected", true);
            w.WriteBoolean("logExists", exists);
            w.WriteString("logText", text);
            w.WriteString("logPath", logPath);
            w.WriteEndObject();
        }

        return Encoding.UTF8.GetString(buffer.WrittenSpan);
    }

    private string BuildGameRunning()
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer))
        {
            writer.WriteStartObject();
            writer.WriteBoolean("ok", true);
            writer.WriteBoolean("gameRunning", processProbe.IsRunning());
            writer.WriteBoolean("steamRunning", LaunchEnvironment.SteamIsRunning());
            writer.WriteEndObject();
        }
        return Encoding.UTF8.GetString(buffer.WrittenSpan);
    }

    private static void WriteLaunch(Utf8JsonWriter w, LaunchStatus launch)
    {
        w.WriteStartObject("launch");
        w.WriteBoolean("required", launch.Required);
        w.WriteBoolean("proton", launch.Proton);
        w.WriteString("state", launch.State);
        w.WriteBoolean("steamFound", launch.SteamFound);
        w.WriteBoolean("steamRunning", launch.SteamRunning);
        w.WriteStartArray("accounts");
        foreach (var account in launch.Accounts)
        {
            w.WriteStartObject();
            w.WriteString("id", account.Id);
            if (account.AccountName is not null)
                w.WriteString("accountName", account.AccountName);
            if (account.PersonaName is not null)
                w.WriteString("personaName", account.PersonaName);
            w.WriteBoolean("mostRecent", account.MostRecent);
            w.WriteBoolean("hasGame", account.HasGame);
            if (account.Avatar is not null)
                w.WriteString("avatar", account.Avatar);
            w.WriteEndObject();
        }
        w.WriteEndArray();
        if (launch.SelectedAccount is not null)
            w.WriteString("selectedAccount", launch.SelectedAccount);
        w.WriteBoolean("accountAmbiguous", launch.AccountAmbiguous);
        if (launch.Current is not null)
            w.WriteString("current", launch.Current);
        if (launch.Option is not null)
            w.WriteString("option", launch.Option);
        if (launch.Reason is not null)
            w.WriteString("reason", launch.Reason);
        w.WriteEndObject();
    }

    private static string BuildPreset(bool[] values)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer))
        {
            writer.WriteStartObject();
            writer.WriteBoolean("ok", true);
            writer.WriteBoolean("detected", true);
            writer.WriteStartArray("preset");
            foreach (var value in values) writer.WriteBooleanValue(value);
            writer.WriteEndArray();
            writer.WriteEndObject();
        }
        return Encoding.UTF8.GetString(buffer.WrittenSpan);
    }

    private static string BuildKeyBindings(JrpKeyBindings bindings)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer))
        {
            writer.WriteStartObject();
            writer.WriteBoolean("ok", true);
            writer.WriteBoolean("detected", true);
            writer.WriteStartObject("keyBindings");
            writer.WriteNumber("style", bindings.Style);
            writer.WriteStartObject("layouts");
            foreach (var (style, keys) in bindings.Layouts)
            {
                writer.WriteStartArray(style.ToString(CultureInfo.InvariantCulture));
                foreach (var key in keys) writer.WriteNumberValue(key);
                writer.WriteEndArray();
            }
            writer.WriteEndObject();
            writer.WriteEndObject();
            writer.WriteEndObject();
        }
        return Encoding.UTF8.GetString(buffer.WrittenSpan);
    }

    private string BuildInspection(ModInspection inspection)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var w = new Utf8JsonWriter(buffer))
        {
            w.WriteStartObject();
            w.WriteBoolean("ok", true);
            w.WriteBoolean("detected", true);
            w.WriteStartObject("modInspection");
            w.WriteString("id", inspection.Id);
            w.WriteString("name", inspection.DisplayName);
            w.WriteString("version", inspection.Version);
            w.WriteBoolean("alreadyInstalled", inspection.AlreadyInstalled);
            w.WriteEndObject();
            WriteLog(w);
            w.WriteEndObject();
        }
        return Encoding.UTF8.GetString(buffer.WrittenSpan);
    }

    private void WriteLog(Utf8JsonWriter w)
    {
        w.WriteStartArray("log");
        foreach (var line in log.Collect())
        {
            w.WriteStartObject();
            w.WriteString("level", line.Level);
            w.WriteString("message", line.Message);
            w.WriteEndObject();
        }
        w.WriteEndArray();
    }

    /// Versions of the UMM payload bundled in the app (what install would write).
    private static BundledPayload? ReadBundledPayload(string? payloadDir)
    {
        if (string.IsNullOrWhiteSpace(payloadDir))
            return null;
        return new BundledPayload(
            ReadVersion(Path.Combine(payloadDir, "UnityModManager.dll")),
            ReadVersion(Path.Combine(payloadDir, "0Harmony.dll")),
            LaunchEnvironment.BundledDoorstopVersion(payloadDir));
    }

    private static Version? ReadVersion(string path)
    {
        if (!File.Exists(path))
            return null;
        try
        {
            using var module = ModuleDefMD.Load(File.ReadAllBytes(path));
            return module.Assembly?.Version;
        }
        catch
        {
            return null;
        }
    }

    private string SafeArch(GameInstallation layout)
    {
        try { return architectureReader.Read(layout); }
        catch { return "unknown"; }
    }

    internal static string ErrorJson(Exception error) => EngineErrorJson.Write(error);
}
