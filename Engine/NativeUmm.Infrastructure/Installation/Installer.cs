using System.Reflection;
using System.Security.Cryptography;
using System.Xml.Linq;
using dnlib.DotNet;
using dnlib.DotNet.Emit;
using DnMethodAttributes = dnlib.DotNet.MethodAttributes;
using DnMethodImplAttributes = dnlib.DotNet.MethodImplAttributes;
using DnTypeAttributes = dnlib.DotNet.TypeAttributes;
using NativeUmm.Application.Abstractions;
using NativeUmm.Domain.Games;
using NativeUmm.Domain.Installation;

namespace NativeUmm.Infrastructure.Installation;

/// <summary>
/// Installs UnityModManager and starts it with UnityDoorstop. Earlier AMM versions patched
/// UnityEngine.CoreModule.dll instead; an install puts that file back, because some mods only
/// accept Doorstop. On macOS and Linux it also writes the Steam launch option Doorstop needs.
/// </summary>
/// <param name="steamRunning">Whether Steam runs now; checks pass a fixed answer.</param>
/// <param name="unixHost">Overrides the host OS for the launch option, so checks can test both.</param>
internal sealed class Installer(
    GameInstallation layout,
    IOperationLog log,
    IAppDataPaths appData,
    IReadOnlyList<string>? steamClientRoots = null,
    Func<bool>? steamRunning = null,
    bool? unixHost = null)
{
    private readonly Func<bool> steamIsRunning = steamRunning ?? SteamLaunchOptions.SteamIsRunning;

    private const string StarterType = "UnityModManagerNet.Injection.UnityModManagerStarter";
    private const string MarkerType = "UnityModManagerNet.Marks.IsDirty";

    public InstallStatus ReadStatus()
    {
        var entryAssemblyPath = layout.EntryAssemblyPath;
        var managerDll = Path.Combine(layout.ManagerPath, "UnityModManager.dll");
        var doorstop = DoorstopProbe.Inspect(layout, steamClientRoots);
        var doorstopActive = DoorstopActive(doorstop);
        var warnings = new List<string>();
        var status = new InstallStatus
        {
            ManagerInstalled = File.Exists(managerDll),
            HasOriginalBackup = File.Exists(layout.OriginalBackupPath),
            OriginalBackupPath = layout.OriginalBackupPath,
            Injection = doorstopActive ? InjectionMethod.Doorstop : InjectionMethod.None,
            DoorstopInstalled = doorstop.Configured,
            DoorstopVersion = DoorstopFiles.InstalledVersion(layout)
        };

        status.ManagerVersion = ReadAssemblyVersion(managerDll);
        status.HarmonyVersion = ReadAssemblyVersion(Path.Combine(layout.ManagerPath, "0Harmony.dll"));

        try
        {
            using var module = ModuleDefMD.Load(File.ReadAllBytes(entryAssemblyPath));
            status.HookInstalled = HasStarterHook(module);
            // UMM's own Doorstop stays off beside the old patch: run.sh checks for it, and under
            // Proton its config is off. The patch alone starts UMM until the launch option is in.
            status.AssemblyPatchKept = status.HookInstalled && doorstop.OwnedByUmm &&
                                       (DoorstopProbe.RuntimeOf(layout) != GameRuntime.Windows || !doorstop.Configured);
            if (status.AssemblyPatchKept)
                doorstopActive = false;
            status.Injection = DescribeInjection(status.HookInstalled, doorstopActive);

            if (status.HasOriginalBackup && !OriginalBackupMatches(module, layout.OriginalBackupPath))
                warnings.Add("Original backup belongs to another game version; restore will not use it.");

            var configWarning = ReadConfigWarning();
            if (configWarning is not null)
                warnings.Add(configWarning);
        }
        catch (Exception ex)
        {
            status.HookInstalled = false;
            status.Injection = doorstopActive ? InjectionMethod.Doorstop : InjectionMethod.None;
            warnings.Add($"Could not inspect hook: {ex.Message}");
        }

        status.Warning = warnings.Count == 0 ? null : string.Join(Environment.NewLine, warnings);
        return status;
    }

    /// Changes made by the install in progress, so a failure can undo them.
    private InstallJournal? journal;

    /// The file or folder the install is working on, reported when it fails.
    private string? currentPath;

    public LaunchStatus ReadLaunch(string? accountId) =>
        SteamLaunchOptions.Read(layout, steamClientRoots, accountId, steamIsRunning, unixHost);

    /// <summary>
    /// Whether Doorstop starts UMM when the game launches. On macOS and Linux, including Proton,
    /// that needs Steam's launch option as AMM writes it; a launcher the probe recognises also counts.
    /// </summary>
    private bool DoorstopActive(DoorstopProbe.Inspection doorstop)
    {
        if (!doorstop.Configured)
            return false;
        var launch = ReadLaunch(null);
        if (!launch.Required)
            return doorstop.Active;
        var proton = DoorstopProbe.RuntimeOf(layout) == GameRuntime.Windows;
        return launch.State == LaunchOptionState.Set || (!proton && doorstop.Active);
    }

    public async Task<InstallResult> InstallAsync(string? payloadDir, bool forcePayload, InstallOptions options)
    {
        // Check what can be checked before the first file changes.
        if (!Directory.Exists(layout.GameRoot) || !Directory.Exists(layout.ManagedPath))
            throw new InstallFailure(InstallFailureCode.GameNotFound, $"Game files not found: {layout.ManagedPath}", layout.ManagedPath);
        if (!File.Exists(layout.EntryAssemblyPath))
            throw new InstallFailure(InstallFailureCode.GameFilesInvalid, $"Game file missing: {layout.EntryAssemblyPath}", layout.EntryAssemblyPath);
        if (DoorstopProbe.ForeignTarget(layout, DoorstopFiles.OwnProxies(DoorstopFiles.Locate(payloadDir, null))) is { } foreign)
        {
            var file = foreign is "winhttp.dll" or "run.sh"
                ? foreign
                : DoorstopProbe.RuntimeOf(layout) == GameRuntime.Windows ? "doorstop_config.ini" : "run.sh";
            throw new InstallFailure(InstallFailureCode.LoaderConflict,
                $"Another loader already uses this game folder ({foreign}).", Path.Combine(layout.GameRoot, file));
        }

        // Doorstop does not need this file, but a broken one means Steam has to repair the game first.
        try
        {
            using var module = ModuleDefMD.Load(File.ReadAllBytes(layout.EntryAssemblyPath));
        }
        catch (Exception error) when (error is IOException or BadImageFormatException or UnauthorizedAccessException)
        {
            throw InstallErrorClassifier.Classify(error, layout, layout.EntryAssemblyPath);
        }

        var launch = ReadLaunch(options.AccountId);
        if (options.LaunchOptionRequested && launch is { Required: true, Reason: null } &&
            launch.State != LaunchOptionState.Set && steamIsRunning())
            throw new InstallFailure(InstallFailureCode.SteamRunning,
                "Steam is running, so it would overwrite the launch option when it quits.", layout.GameRoot);

        Payload payload;
        try
        {
            payload = await PayloadResolver.ResolveAsync(layout, payloadDir, forceDownload: forcePayload, log, appData);
        }
        catch (Exception error) when (error is not InstallFailure)
        {
            throw new InstallFailure(InstallFailureCode.AppFilesMissing, error.Message, payloadDir, error);
        }
        var doorstop = DoorstopFiles.Plan(layout, DoorstopFiles.Locate(payloadDir, payload));
        EnsureFreeSpace(payload);

        journal = new InstallJournal(log, BackupTimestamped);
        LaunchOptionResult launchResult;
        bool restored;
        bool patchKept;
        try
        {
            currentPath = layout.ManagerPath;
            Directory.CreateDirectory(layout.ManagerPath);
            currentPath = layout.ModsPath;
            Directory.CreateDirectory(layout.ModsPath);

            CopyPayload(payload, forcePayload);
            WriteGameConfig();
            WriteDoorstop(doorstop);
            launchResult = options.SkipLaunchOption
                ? new(!launch.Required ? LaunchOptionOutcome.NotRequired
                    : launch.State == LaunchOptionState.Set ? LaunchOptionOutcome.Set : LaunchOptionOutcome.Skipped)
                : SteamLaunchOptions.Write(layout, steamClientRoots, options.AccountId, options.LaunchOptionRequested,
                    steamIsRunning, Track, unixHost);
            // Until Steam starts the game through Doorstop, an earlier assembly patch is what still
            // loads UMM, so it stays. run.sh skips Doorstop while that patch is there, and the next
            // update with the launch option in place removes it.
            patchKept = launchResult.Outcome is not (LaunchOptionOutcome.Set or LaunchOptionOutcome.NotRequired);
            if (patchKept && IsPatchedNow())
                HoldDoorstop();
            restored = patchKept || RestoreEntryAssembly();
        }
        catch (Exception error)
        {
            var failure = InstallErrorClassifier.Classify(error, layout, currentPath);
            log.Fail($"Install stopped ({failure.Code}) at {failure.Path}: {failure.Message}");
            var rolledBack = journal.Rollback();
            KeepLaunchTarget(options.AccountId);
            throw failure.WithRollback(rolledBack);
        }
        finally
        {
            journal = null;
            currentPath = null;
        }
        log.Info($"Install / repair complete. Steam launch option: {launchResult.Outcome}" +
                 (launchResult.Reason is null ? "." : $" ({launchResult.Reason})."));
        return new InstallResult(launchResult, restored, patchKept && IsPatchedNow());
    }

    /// <summary>
    /// Under Proton nothing like run.sh's check stops Doorstop, so while the old patch still
    /// starts UMM the Doorstop config stays off. Writing the launch option turns it on.
    /// </summary>
    private void HoldDoorstop()
    {
        if (DoorstopProbe.RuntimeOf(layout) != GameRuntime.Windows)
            return;
        var ini = Path.Combine(layout.GameRoot, "doorstop_config.ini");
        Track(ini);
        File.WriteAllText(ini, File.ReadAllText(ini).Replace("enabled=true", "enabled=false", StringComparison.Ordinal));
        log.Info("Left UnityDoorstop off until Steam's launch option is in, because the old assembly patch still starts UMM.");
    }

    private void ReleaseDoorstop()
    {
        var ini = Path.Combine(layout.GameRoot, "doorstop_config.ini");
        if (DoorstopProbe.RuntimeOf(layout) != GameRuntime.Windows || !File.Exists(ini))
            return;
        var text = File.ReadAllText(ini);
        if (!text.Contains("\nenabled=false", StringComparison.Ordinal))
            return;
        Track(ini);
        File.WriteAllText(ini, text.Replace("\nenabled=false", "\nenabled=true", StringComparison.Ordinal));
    }

    private bool IsPatchedNow()
    {
        try
        {
            using var module = ModuleDefMD.Load(File.ReadAllBytes(layout.EntryAssemblyPath));
            return IsPatched(module);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or BadImageFormatException)
        {
            return false;
        }
    }

    /// <summary>
    /// A rollback deletes the run.sh this install added. If Steam's launch option still points at it,
    /// because putting back localconfig.vdf failed, Steam could not start the game at all, so a
    /// script that only starts the game takes its place.
    /// </summary>
    private void KeepLaunchTarget(string? accountId)
    {
        try
        {
            var script = SteamLaunchOptions.RunScript(layout);
            if (File.Exists(script) || DoorstopProbe.RuntimeOf(layout) == GameRuntime.Windows ||
                ReadLaunch(accountId).State != LaunchOptionState.Set)
                return;
            File.WriteAllText(script,
                "#!/bin/sh\n# Written by ADOFAI Mod Manager after a failed install: starts the game without mods.\nexec \"$@\"\n");
            if (!OperatingSystem.IsWindows())
                File.SetUnixFileMode(script, UnixFileMode.UserRead | UnixFileMode.UserWrite | UnixFileMode.UserExecute |
                                             UnixFileMode.GroupRead | UnixFileMode.GroupExecute |
                                             UnixFileMode.OtherRead | UnixFileMode.OtherExecute);
            log.Warn("Steam still starts the game through run.sh, so a pass-through run.sh was left in place.");
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            log.Warn($"Could not leave a pass-through run.sh: {ex.Message}");
        }
    }

    /// Writes only the Steam launch option, for one that went missing after the install.
    public LaunchOptionResult SetLaunchOption(string? accountId)
    {
        if (!DoorstopProbe.Inspect(layout, steamClientRoots).OwnedByUmm)
            throw new InvalidOperationException("UnityDoorstop is not installed for UnityModManager. Install UMM first.");

        journal = new InstallJournal(log, BackupTimestamped);
        try
        {
            var result = SteamLaunchOptions.Write(layout, steamClientRoots, accountId, requested: true, steamIsRunning, Track, unixHost);
            log.Info($"Steam launch option: {result.Outcome}" + (result.Reason is null ? "." : $" ({result.Reason})."));
            // Doorstop starts UMM from now on, so an earlier assembly patch would start it a second time.
            if (result.Outcome == LaunchOptionOutcome.Set && File.Exists(layout.EntryAssemblyPath))
            {
                ReleaseDoorstop();
                RestoreEntryAssembly();
            }
            return result;
        }
        catch (Exception error)
        {
            var failure = InstallErrorClassifier.Classify(error, layout, currentPath);
            log.Fail($"Launch option stopped ({failure.Code}) at {failure.Path}: {failure.Message}");
            throw failure.WithRollback(journal.Rollback());
        }
        finally
        {
            journal = null;
            currentPath = null;
        }
    }

    private void WriteDoorstop(IReadOnlyList<DoorstopFiles.Planned> files)
    {
        foreach (var file in files)
        {
            if (!File.Exists(file.Destination) || !File.ReadAllBytes(file.Destination).AsSpan().SequenceEqual(file.Content))
            {
                Track(file.Destination);
                File.WriteAllBytes(file.Destination, file.Content);
                log.Info($"Wrote {Path.GetFileName(file.Destination)}");
            }
            currentPath = file.Destination;
            if (file.Executable && !OperatingSystem.IsWindows())
                File.SetUnixFileMode(file.Destination,
                    UnixFileMode.UserRead | UnixFileMode.UserWrite | UnixFileMode.UserExecute |
                    UnixFileMode.GroupRead | UnixFileMode.GroupExecute |
                    UnixFileMode.OtherRead | UnixFileMode.OtherExecute);
        }
    }

    /// <summary>
    /// Puts back the game assembly that an assembly-patch install changed. True when it was never
    /// patched or its clean original copy came back; false when no clean copy existed and the
    /// UMM starter could only be removed in place, which leaves a rewritten but working file.
    /// </summary>
    private bool RestoreEntryAssembly()
    {
        currentPath = layout.EntryAssemblyPath;
        using var module = ModuleDefMD.Load(File.ReadAllBytes(layout.EntryAssemblyPath));
        if (!IsPatched(module))
            return true;

        if (HasCleanOriginal(module))
        {
            Track(layout.EntryAssemblyPath);
            currentPath = layout.OriginalBackupPath;
            File.Copy(layout.OriginalBackupPath, layout.EntryAssemblyPath, overwrite: true);
            log.Info("Restored the original UnityEngine.CoreModule.dll; UnityDoorstop starts UMM now.");
            return true;
        }

        Track(layout.EntryAssemblyPath);
        RemoveStarterHook(module);
        RemoveMarker(module);
        WriteModuleAtomically(module, layout.EntryAssemblyPath);
        log.Warn("No clean copy of UnityEngine.CoreModule.dll was left, so the UMM starter was removed in place. " +
                 "Steam's file check restores the exact original.");
        return false;
    }

    private static bool IsPatched(ModuleDefMD module) =>
        HasStarterHook(module) || module.Types.Any(t => t.FullName is StarterType or MarkerType);

    private bool HasCleanOriginal(ModuleDefMD module)
    {
        if (!File.Exists(layout.OriginalBackupPath))
            return false;
        try
        {
            using var original = ModuleDefMD.Load(File.ReadAllBytes(layout.OriginalBackupPath));
            return original.Mvid == module.Mvid && !IsPatched(original);
        }
        catch (Exception ex) when (ex is IOException or BadImageFormatException)
        {
            return false;
        }
    }

    /// Each replaced file is copied aside first, so the install needs room for both copies.
    private void EnsureFreeSpace(Payload payload)
    {
        long required = payload.Files.Values.Sum(source => new FileInfo(source).Length) * 2;
        if (File.Exists(layout.EntryAssemblyPath))
            required += new FileInfo(layout.EntryAssemblyPath).Length * 3;
        if (InstallErrorClassifier.FreeBytes(layout.ManagedPath) is { } free && free < required)
            throw InstallErrorClassifier.DiskFull(layout.ManagedPath, required);
    }

    /// Records <paramref name="path"/> before it changes so a failed install can restore it.
    private void Track(string path)
    {
        currentPath = path;
        if (journal is not null)
            journal.Track(path);
        else
            BackupTimestamped(path);
        InstallJournal.ClearReadOnly(path);
    }

    public void RemoveHook()
    {
        var removedDoorstop = RemoveOwnedDoorstop();
        var removedHook = RemoveAssemblyHook();
        if (!removedHook && !removedDoorstop)
            log.Warn("No hook found.");
    }

    private bool RemoveAssemblyHook()
    {
        if (!File.Exists(layout.EntryAssemblyPath))
            return false;

        using var module = ModuleDefMD.Load(File.ReadAllBytes(layout.EntryAssemblyPath));
        if (!RemoveStarterHook(module))
            return false;

        BackupTimestamped(layout.EntryAssemblyPath);
        WriteModuleAtomically(module, layout.EntryAssemblyPath);
        log.Info("Hook removed.");
        return true;
    }

    private bool RemoveOwnedDoorstop()
    {
        var inspection = DoorstopProbe.Inspect(layout, steamClientRoots);
        if (!inspection.OwnedByUmm)
            return false;

        if (DoorstopProbe.RuntimeOf(layout) != GameRuntime.Windows)
        {
            // Steam may still start the game through run.sh; deleting it would stop the game from launching.
            var script = Path.Combine(layout.GameRoot, "run.sh");
            var text = File.ReadAllText(script);
            var disabled = DoorstopFiles.Disable(text);
            if (disabled == text)
                return false;
            BackupTimestamped(script);
            File.WriteAllText(script, disabled);
            log.Info("Turned off the UnityDoorstop run.sh that launches UnityModManager.");
            return true;
        }

        var removed = false;
        foreach (var path in inspection.Files)
        {
            if (!File.Exists(path))
                continue;
            BackupTimestamped(path);
            File.Delete(path);
            log.Info($"Removed {Path.GetFileName(path)}");
            removed = true;
        }

        if (removed)
            log.Info("Removed UnityDoorstop files that launch UnityModManager.");
        return removed;
    }

    /// Null when the file is missing, "unreadable" when it is not a .NET assembly.
    private static string? ReadAssemblyVersion(string path)
    {
        if (!File.Exists(path))
            return null;
        try
        {
            using var module = ModuleDefMD.Load(File.ReadAllBytes(path));
            return module.Assembly?.Version?.ToString();
        }
        catch
        {
            return "unreadable";
        }
    }

    private static InjectionMethod DescribeInjection(bool assembly, bool doorstop) => (assembly, doorstop) switch
    {
        (true, true) => InjectionMethod.Both,
        (true, false) => InjectionMethod.Assembly,
        (false, true) => InjectionMethod.Doorstop,
        _ => InjectionMethod.None
    };

    public void RestoreOriginal()
    {
        if (!File.Exists(layout.OriginalBackupPath))
        {
            log.Warn("No .original_ backup exists.");
            return;
        }

        // After a Steam update the backup is an older game version; copying it would downgrade the game.
        using (var current = ModuleDefMD.Load(File.ReadAllBytes(layout.EntryAssemblyPath)))
        {
            if (!IsPatched(current))
            {
                log.Info("UnityEngine.CoreModule.dll is already unpatched; nothing to restore.");
                return;
            }
            if (!HasCleanOriginal(current))
            {
                log.Warn("The .original_ backup belongs to another game version or is patched; it was not restored. " +
                         "Steam's file check restores the original.");
                return;
            }
        }

        BackupTimestamped(layout.EntryAssemblyPath);
        File.Copy(layout.OriginalBackupPath, layout.EntryAssemblyPath, overwrite: true);
        log.Info("Original assembly restored.");
    }

    private void CopyPayload(Payload payload, bool force)
    {
        foreach (var name in UmmSpecification.PayloadFiles)
        {
            if (name == "System.Xml.dll" && File.Exists(Path.Combine(layout.ManagedPath, name)))
                continue;

            if (!payload.Files.TryGetValue(name, out var source))
                throw new InstallFailure(InstallFailureCode.AppFilesMissing, $"Payload file missing: {name}", name);

            var dest = Path.Combine(layout.ManagerPath, name);
            var shouldCopy = force || payload.IsBundled || !File.Exists(dest) || !FilesEqual(source, dest);
            if (!shouldCopy)
                continue;

            Track(dest);
            File.Copy(source, dest, overwrite: true);
            log.Info($"Copied {name}");
        }
    }

    private static bool FilesEqual(string a, string b)
    {
        try
        {
            var infoA = new FileInfo(a);
            var infoB = new FileInfo(b);
            if (infoA.Length != infoB.Length)
                return false;
            using var streamA = File.OpenRead(a);
            using var streamB = File.OpenRead(b);
            using var sha = SHA256.Create();
            return sha.ComputeHash(streamA).SequenceEqual(sha.ComputeHash(streamB));
        }
        catch
        {
            return false;
        }
    }

    private void WriteGameConfig()
    {
        var configPath = Path.Combine(layout.ManagerPath, "Config.xml");
        var xml = BuildGameConfig();

        if (File.Exists(configPath) && ReadsAsGameConfig(configPath, xml))
            return;

        // An unreadable Config.xml is rewritten like a mismatched one.
        Track(configPath);
        xml.Save(configPath);
        log.Info("Wrote Config.xml");
    }

    private static bool ReadsAsGameConfig(string configPath, XDocument expected)
    {
        try
        {
            return ConfigMatches(expected, XDocument.Load(configPath));
        }
        catch (System.Xml.XmlException)
        {
            return false;
        }
    }

    private string? ReadConfigWarning()
    {
        var configPath = Path.Combine(layout.ManagerPath, "Config.xml");
        if (!File.Exists(configPath))
            return "UnityModManager/Config.xml missing; install/repair will create it.";

        try
        {
            var existing = XDocument.Load(configPath);
            return ConfigMatches(BuildGameConfig(), existing)
                ? null
                : "UnityModManager/Config.xml does not match the required ADOFAI settings; install/repair will rewrite it.";
        }
        catch (Exception ex)
        {
            return $"UnityModManager/Config.xml unreadable; install/repair will rewrite it. {ex.Message}";
        }
    }

    internal static XDocument BuildGameConfig()
    {
        return new XDocument(
            new XElement("Config",
                new XAttribute("Name", "A Dance of Fire and Ice"),
                new XElement("Folder", "ADOFAI"),
                new XElement("ModsDirectory", "Mods"),
                new XElement("ModInfo", "Info.json"),
                new XElement("GameExe", "A Dance of Fire and Ice.exe"),
                new XElement("EntryPoint", UmmSpecification.EntryPoint.ToConfigString()),
                new XElement("StartingPoint", UmmSpecification.StartingPoint.ToConfigString()),
                new XElement("UIStartingPoint", UmmSpecification.UIStartingPoint.ToConfigString()),
                new XElement("MinimalManagerVersion", "0.22.14"),
                new XElement("Comment", "Required minimum game version 2.7.0")));
    }

    private static bool ConfigMatches(XDocument expected, XDocument actual)
    {
        var expectedRoot = expected.Root;
        var actualRoot = actual.Root;
        if (expectedRoot is null || actualRoot is null)
            return false;

        if (actualRoot.Attribute("Name")?.Value != expectedRoot.Attribute("Name")?.Value)
            return false;

        foreach (var element in expectedRoot.Elements())
        {
            if (actualRoot.Element(element.Name)?.Value != element.Value)
                return false;
        }

        return true;
    }

    private static bool HasStarterHook(ModuleDefMD module)
    {
        return module.Types.Any(t => t.FullName == StarterType) &&
               module.GetTypes().SelectMany(t => t.Methods)
                   .Where(m => m.HasBody)
                   .SelectMany(m => m.Body.Instructions)
                   .Any(IsStarterCall);
    }

    private static bool RemoveStarterHook(ModuleDefMD module)
    {
        var removed = false;
        foreach (var method in module.GetTypes().SelectMany(t => t.Methods).Where(m => m.HasBody))
        {
            for (var i = method.Body.Instructions.Count - 1; i >= 0; i--)
            {
                if (!IsStarterCall(method.Body.Instructions[i]))
                    continue;

                method.Body.Instructions.RemoveAt(i);
                removed = true;
            }
        }

        foreach (var type in module.Types
                     .Where(t => t.FullName == "UnityModManagerNet.Injection.UnityModManagerStarter")
                     .ToList())
        {
            module.Types.Remove(type);
            removed = true;
        }

        return removed;
    }

    private static bool RemoveMarker(ModuleDefMD module)
    {
        var removed = false;
        foreach (var type in module.Types
                     .Where(t => t.FullName == "UnityModManagerNet.Marks.IsDirty")
                     .ToList())
        {
            module.Types.Remove(type);
            removed = true;
        }

        return removed;
    }

    private static bool IsStarterCall(Instruction instruction)
    {
        if (instruction.OpCode != OpCodes.Call || instruction.Operand is not IMethod method)
            return false;

        var typeName = method.DeclaringType.FullName;
        return method.Name == "Start" &&
               (typeName == "UnityModManagerNet.Injection.UnityModManagerStarter" ||
                typeName == "UnityModManagerNet.UnityModManager");
    }

    /// <summary>
    /// Copies <paramref name="path"/> aside and returns the copy, or null when there is no file.
    /// Only the newest copy of each file stays: it undoes the last change, and every install,
    /// update or removal would otherwise leave one more beside the game's files.
    /// </summary>
    private static string? BackupTimestamped(string path)
    {
        if (!File.Exists(path))
            return null;

        var stem = $"{path}.nativeumm_backup_{DateTime.Now:yyyyMMdd_HHmmss_fff}";
        var backup = stem;
        var suffix = 1;
        while (File.Exists(backup))
            backup = $"{stem}-{suffix++}";
        File.Copy(path, backup, overwrite: false);
        DeleteOlderBackups(path, backup);
        return backup;
    }

    private static void DeleteOlderBackups(string path, string keep)
    {
        try
        {
            var directory = Path.GetDirectoryName(path);
            if (directory is null)
                return;
            foreach (var older in Directory.EnumerateFiles(directory, Path.GetFileName(path) + ".nativeumm_backup_*"))
            {
                if (string.Equals(older, keep, StringComparison.Ordinal))
                    continue;
                InstallJournal.ClearReadOnly(older);
                File.Delete(older);
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            // An old copy that stays behind does no harm.
        }
    }

    private static bool OriginalBackupMatches(ModuleDefMD module, string backupPath)
    {
        if (!File.Exists(backupPath))
            return false;

        try
        {
            using var backup = ModuleDefMD.Load(File.ReadAllBytes(backupPath));
            return backup.Mvid == module.Mvid;
        }
        catch
        {
            return false;
        }
    }

    private static void WriteModuleAtomically(ModuleDefMD module, string path)
    {
        var temp = $"{path}.nativeumm_tmp_{Environment.ProcessId}";
        try
        {
            module.Write(temp);
            InstallJournal.ClearReadOnly(path);
            File.Copy(temp, path, overwrite: true);
        }
        finally
        {
            // Never let cleanup hide the error that stopped the write.
            try { File.Delete(temp); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
        }
    }
}
