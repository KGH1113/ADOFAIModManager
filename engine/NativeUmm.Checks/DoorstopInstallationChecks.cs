using dnlib.DotNet;
using dnlib.DotNet.Emit;
using NativeUmm.Application.Abstractions;
using NativeUmm.Domain.Games;
using NativeUmm.Domain.Installation;
using NativeUmm.Infrastructure.Installation;
using DnMethodAttributes = dnlib.DotNet.MethodAttributes;
using DnMethodImplAttributes = dnlib.DotNet.MethodImplAttributes;
using DnTypeAttributes = dnlib.DotNet.TypeAttributes;

internal static class DoorstopInstallationChecks
{
    public static void Run(string root, Action<bool, string> check)
    {
        var windows = WindowsGame(Path.Combine(root, "doorstop-windows"));
        var ummTarget = @"A Dance of Fire and Ice_Data\Managed\UnityModManager\UnityModManager.dll";
        WriteAssembly(windows.EntryAssemblyPath, hooked: false);
        PlaceManager(windows);
        WriteWindowsDoorstop(windows.GameRoot, "true", ummTarget, version: true);
        var active = Read(windows);
        check(active.Injection == InjectionMethod.Doorstop && active.Injection.ToProtocol() == "doorstop",
            "Active Windows Doorstop targeting UnityModManager is installed");
        check(!active.HookInstalled && active.ManagerInstalled && Readable(active),
            "Doorstop install does not require an assembly patch");

        WriteWindowsDoorstop(windows.GameRoot, "TRUE", ummTarget, version: true);
        check(Read(windows).Injection == InjectionMethod.Doorstop, "Windows enabled=TRUE is on, matching Doorstop's case-insensitive parser");
        WriteWindowsDoorstop(windows.GameRoot, "false", ummTarget, version: true);
        check(Read(windows).Injection == InjectionMethod.None, "Windows enabled=false is not an active Doorstop install");
        WriteWindowsDoorstop(windows.GameRoot, "1", ummTarget, version: false);
        check(Read(windows).Injection == InjectionMethod.None, "Windows enabled=1 is not true; Doorstop only accepts true");
        File.WriteAllText(Path.Combine(windows.GameRoot, "doorstop_config.ini"), "[General]\r\ntarget_assembly = " + ummTarget + "\r\n");
        check(Read(windows).Injection == InjectionMethod.Doorstop, "A missing Windows enabled key defaults to true");

        var absolute = Path.GetFullPath(Path.Combine(windows.ManagerPath, "UnityModManager.dll"));
        WriteWindowsDoorstop(windows.GameRoot, "true", absolute, version: false);
        check(Read(windows).Injection == InjectionMethod.Doorstop, "An absolute Doorstop target resolves to UnityModManager.dll");
        var dotted = @"A Dance of Fire and Ice_Data\Managed\UnityModManager\..\UnityModManager\UnityModManager.dll";
        WriteWindowsDoorstop(windows.GameRoot, "true", dotted, version: false);
        check(Read(windows).Injection == InjectionMethod.Doorstop, "A relative Doorstop target with parent segments resolves to UnityModManager.dll");
        WriteWindowsDoorstop(windows.GameRoot, "true", ummTarget.ToLowerInvariant(), version: false);
        check(Read(windows).Injection == InjectionMethod.Doorstop, "Windows Doorstop paths are compared case-insensitively");
        CheckQuotedIni(root, ummTarget, '"', check);
        CheckQuotedIni(root, ummTarget, '\'', check);
        if (!OperatingSystem.IsWindows())
            CheckProtonTargets(root, check);

        File.Delete(Path.Combine(windows.GameRoot, "winhttp.dll"));
        WriteWindowsDoorstop(windows.GameRoot, "true", ummTarget, version: false);
        File.Delete(Path.Combine(windows.GameRoot, "winhttp.dll"));
        check(Read(windows).Injection == InjectionMethod.None, "A Doorstop config without winhttp.dll is not injecting");

        WriteWindowsDoorstop(windows.GameRoot, "true", @"BepInEx\core\BepInEx.Preloader.dll", version: true);
        var notes = Path.Combine(windows.GameRoot, "notes.txt");
        File.WriteAllText(notes, "keep");
        var bepDll = File.ReadAllBytes(Path.Combine(windows.GameRoot, "winhttp.dll"));
        var bepIni = File.ReadAllText(Path.Combine(windows.GameRoot, "doorstop_config.ini"));
        check(Read(windows).Injection == InjectionMethod.None, "Doorstop pointing at BepInEx is not a UMM install");
        InstallerFor(root).RemoveHook(windows);
        check(File.ReadAllBytes(Path.Combine(windows.GameRoot, "winhttp.dll")).AsSpan().SequenceEqual(bepDll) &&
              File.ReadAllText(Path.Combine(windows.GameRoot, "doorstop_config.ini")) == bepIni &&
              File.Exists(Path.Combine(windows.GameRoot, ".doorstop_version")) &&
              File.ReadAllText(notes) == "keep" &&
              !Backups(windows.GameRoot, "winhttp.dll").Any(),
            "Uninstall leaves a BepInEx Doorstop deployment untouched");

        WriteWindowsDoorstop(windows.GameRoot, "false", ummTarget, version: true);
        var beforeCore = File.ReadAllBytes(windows.EntryAssemblyPath);
        InstallerFor(root).RemoveHook(windows);
        check(Read(windows).Injection == InjectionMethod.None &&
              !File.Exists(Path.Combine(windows.GameRoot, "winhttp.dll")) &&
              !File.Exists(Path.Combine(windows.GameRoot, "doorstop_config.ini")) &&
              !File.Exists(Path.Combine(windows.GameRoot, ".doorstop_version")) &&
              Backups(windows.GameRoot, "winhttp.dll").Any() &&
              Backups(windows.GameRoot, "doorstop_config.ini").Any() &&
              File.ReadAllBytes(windows.EntryAssemblyPath).AsSpan().SequenceEqual(beforeCore) &&
              File.ReadAllText(notes) == "keep",
            "Uninstall removes a disabled UMM Doorstop deployment after backing it up");

        WriteAssembly(windows.EntryAssemblyPath, hooked: true);
        WriteWindowsDoorstop(windows.GameRoot, "true", ummTarget, version: true);
        var both = Read(windows);
        check(both.Injection == InjectionMethod.Both && both.Injection.ToProtocol() == "both" && both.HookInstalled,
            "Assembly patch and active UMM Doorstop are both reported");
        InstallerFor(root).RemoveHook(windows);
        var cleared = Read(windows);
        check(cleared.Injection == InjectionMethod.None && !cleared.HookInstalled && Readable(cleared) &&
              !File.Exists(Path.Combine(windows.GameRoot, "winhttp.dll")) &&
              !StarterRemains(windows.EntryAssemblyPath),
            "Uninstall removes both the assembly starter and UMM Doorstop files");

        WriteAssembly(windows.EntryAssemblyPath, hooked: true);
        WriteWindowsDoorstop(windows.GameRoot, "true", @"BepInEx\core\BepInEx.Preloader.dll", version: true);
        check(Read(windows).Injection == InjectionMethod.Assembly, "A BepInEx Doorstop beside an assembly patch is not Both");
        var bepAgain = File.ReadAllBytes(Path.Combine(windows.GameRoot, "winhttp.dll"));
        InstallerFor(root).RemoveHook(windows);
        check(Read(windows).Injection == InjectionMethod.None &&
              File.ReadAllBytes(Path.Combine(windows.GameRoot, "winhttp.dll")).AsSpan().SequenceEqual(bepAgain),
            "Uninstall of an assembly patch leaves the BepInEx Doorstop in place");

        var linux = LinuxGame(Path.Combine(root, "doorstop-linux"));
        WriteAssembly(linux.EntryAssemblyPath, hooked: false);
        PlaceManager(linux);
        var linuxTarget = "ADanceOfFireAndIce_Data/Managed/UnityModManager/UnityModManager.dll";
        WriteUnixDoorstop(linux.GameRoot, "libdoorstop.so", "1", linuxTarget);
        check(Read(linux).Injection == InjectionMethod.None,
            "Linux run.sh and libdoorstop.so are not active when the game binary is launched directly");
        WriteUnixDoorstop(linux.GameRoot, "libdoorstop.so", "0", linuxTarget);
        check(Read(linux).Injection == InjectionMethod.None, "Linux enabled=0 is not an active Doorstop install");
        WriteUnixDoorstop(linux.GameRoot, "libdoorstop.so", "true", linuxTarget);
        check(Read(linux).Injection == InjectionMethod.None, "Linux enabled=true is not 1, so Doorstop stays off");
        WriteUnixDoorstop(linux.GameRoot, "libdoorstop.so", "1", linuxTarget.ToUpperInvariant());
        check(Read(linux).Injection == InjectionMethod.None, "Linux Doorstop paths are case-sensitive");
        WriteUnixDoorstop(linux.GameRoot, "libdoorstop.so", "1", "BepInEx/core/BepInEx.Preloader.dll");
        var linuxLibrary = File.ReadAllBytes(Path.Combine(linux.GameRoot, "libdoorstop.so"));
        check(Read(linux).Injection == InjectionMethod.None, "Linux Doorstop pointing at BepInEx is not a UMM install");
        InstallerFor(root).RemoveHook(linux);
        check(File.Exists(Path.Combine(linux.GameRoot, "run.sh")) &&
              File.ReadAllBytes(Path.Combine(linux.GameRoot, "libdoorstop.so")).AsSpan().SequenceEqual(linuxLibrary),
            "Uninstall leaves a Linux BepInEx Doorstop untouched");
        File.WriteAllText(Path.Combine(linux.GameRoot, "run.sh"),
            "#!/bin/sh\nenabled=\"1\"\nenabled=\"0\"\ntarget_assembly=\"" + linuxTarget + "\"\n");
        check(Read(linux).Injection == InjectionMethod.None, "The last literal enabled assignment in run.sh wins");

        var mac = MacGame(Path.Combine(root, "doorstop-mac"));
        WriteAssembly(mac.EntryAssemblyPath, hooked: false);
        PlaceManager(mac);
        var macTarget = "ADanceOfFireAndIce.app/Contents/Resources/Data/Managed/UnityModManager/UnityModManager.dll";
        WriteUnixDoorstop(mac.GameRoot, "libdoorstop.dylib", "1", macTarget.Replace("Managed", "managed"));
        check(Read(mac).Injection == InjectionMethod.None, "macOS run.sh is not active when the .app is launched directly");
        File.WriteAllText(Path.Combine(mac.GameRoot, "ADanceOfFireAndIce.desktop"),
            "[Desktop Entry]\nType=Application\nExec=\"" + Path.Combine(mac.GameRoot, "run.sh") + "\"\n");
        check(Read(mac).Injection == InjectionMethod.None && Read(mac).Warning is not null,
            "A leftover macOS desktop launcher is not evidence that the app starts through Doorstop");
        File.Delete(Path.Combine(mac.GameRoot, "libdoorstop.dylib"));
        check(Read(mac).Injection == InjectionMethod.None, "macOS Doorstop without libdoorstop.dylib is not injecting");

        CheckWindowsInstalls(root, check);
        CheckUnixLaunches(root, check);

        var wrapped = LinuxGame(Path.Combine(root, "doorstop-linux-wrapper"));
        WriteAssembly(wrapped.EntryAssemblyPath, hooked: false);
        PlaceManager(wrapped);
        WriteUnixDoorstop(wrapped.GameRoot, "libdoorstop.so", "1", "ADanceOfFireAndIce_Data/Managed/UnityModManager/UnityModManager.dll");
        File.WriteAllText(wrapped.AppPath, "#!/bin/sh\nexec ./run.sh \"$@\"\n");
        check(Read(wrapped).Injection == InjectionMethod.Doorstop,
            "The selected game executable can launch its own configured Doorstop script");

        var preloaded = LinuxGame(Path.Combine(root, "doorstop-linux-preload"));
        PrepareUnixGame(preloaded);
        WritePreloadWrapper(preloaded, enabled: null, target: null);
        check(Read(preloaded).Injection == InjectionMethod.None && DoorstopProbe.Inspect(preloaded, []).NeedsLaunchConfirmation,
            "Preloading libdoorstop without verified enabled and target exports is not taken as UMM's launch");
        WritePreloadWrapper(preloaded, "1", linuxTarget);
        check(Read(preloaded).Injection == InjectionMethod.Doorstop,
            "A selected executable with complete literal Doorstop environment starts UMM");
        WritePreloadWrapper(preloaded, "0", linuxTarget);
        check(Read(preloaded).Injection == InjectionMethod.None,
            "A disabled executable preload does not activate the UMM target from a separate run.sh");
        WritePreloadWrapper(preloaded, "1", "BepInEx/core/BepInEx.Preloader.dll");
        check(Read(preloaded).Injection == InjectionMethod.None,
            "A preload wrapper targeting BepInEx does not activate UMM's separate run.sh config");
        WritePreloadWrapper(preloaded, "1", linuxTarget);
        File.WriteAllText(preloaded.AppPath, File.ReadAllText(preloaded.AppPath).Replace(
            "export DOORSTOP_ENABLED=\"1\"\n",
            "export DOORSTOP_ENABLED=\"1\"; export DOORSTOP_ENABLED=\"0\"\n", StringComparison.Ordinal));
        check(Read(preloaded).Injection == InjectionMethod.None && DoorstopProbe.Inspect(preloaded, []).NeedsLaunchConfirmation,
            "A semicolon assignment suffix is not mistaken for a verified enabled preload");
    }

    private static void CheckWindowsInstalls(string root, Action<bool, string> check)
    {
        var bundle = Path.Combine(PayloadDirectory(), "Doorstop");
        var target = @"A Dance of Fire and Ice_Data\Managed\UnityModManager\UnityModManager.dll";
        var bundled = PayloadChecks.Bundled();
        var windows = InstallerFor(root, unixHost: false);

        var migrated = WindowsGame(Path.Combine(root, "migrate-windows"));
        WriteAssembly(migrated.EntryAssemblyPath, hooked: false);
        File.Copy(migrated.EntryAssemblyPath, migrated.OriginalBackupPath);
        var clean = File.ReadAllBytes(migrated.EntryAssemblyPath);
        Hook(migrated.EntryAssemblyPath);
        PlaceManager(migrated);
        check(bundled.Upgrades(Read(migrated)), "An assembly-patched UMM asks for the update that moves it to Doorstop");
        var result = windows.InstallAsync(migrated, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        var status = Read(migrated);
        check(File.ReadAllBytes(migrated.EntryAssemblyPath).AsSpan().SequenceEqual(clean) && result.GameFilesRestored &&
              !status.HookInstalled && status.Injection == InjectionMethod.Doorstop && status.DoorstopInstalled,
            "Updating an assembly-patched game restores the original CoreModule and starts UMM with Doorstop");
        check(File.ReadAllBytes(Path.Combine(migrated.GameRoot, "winhttp.dll")).AsSpan()
                  .SequenceEqual(File.ReadAllBytes(Path.Combine(bundle, "winhttp-x64.dll"))) &&
              File.ReadAllText(Path.Combine(migrated.GameRoot, "doorstop_config.ini")).Contains("target_assembly=" + target, StringComparison.Ordinal) &&
              File.ReadAllText(Path.Combine(migrated.GameRoot, ".doorstop_version")) == bundled.Doorstop,
            "Windows gets the 64-bit winhttp.dll, a config that targets UMM, and the Doorstop version");
        check(result.LaunchOption.Outcome == LaunchOptionOutcome.NotRequired && !bundled.Upgrades(status),
            "Windows needs no Steam launch option, and the updated game needs no further update");
        var backups = Backups(migrated.GameRoot, "winhttp.dll").Count();
        windows.InstallAsync(migrated, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        check(Backups(migrated.GameRoot, "winhttp.dll").Count() == backups, "Installing again leaves unchanged Doorstop files alone");
        File.WriteAllText(Path.Combine(migrated.GameRoot, "doorstop_config.ini"), "changed");
        windows.InstallAsync(migrated, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        File.WriteAllText(Path.Combine(migrated.GameRoot, "doorstop_config.ini"), "changed again");
        windows.InstallAsync(migrated, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        check(Backups(migrated.GameRoot, "doorstop_config.ini").Count() == 1 &&
              File.ReadAllText(Backups(migrated.GameRoot, "doorstop_config.ini").Single()) == "changed again",
            "Repeated installs keep only the newest copy of a replaced file");

        var unhooked = WindowsGame(Path.Combine(root, "migrate-without-original"));
        WriteAssembly(unhooked.EntryAssemblyPath, hooked: true);
        var inPlace = windows.InstallAsync(unhooked, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        check(!inPlace.GameFilesRestored && !StarterRemains(unhooked.EntryAssemblyPath) && !Read(unhooked).HookInstalled,
            "Without a clean original the update removes the UMM starter in place and says so");

        var foreign = WindowsGame(Path.Combine(root, "doorstop-bepinex-install"));
        WriteAssembly(foreign.EntryAssemblyPath, hooked: false);
        WriteWindowsDoorstop(foreign.GameRoot, "true", @"BepInEx\core\BepInEx.Preloader.dll", version: true);
        var bepinex = File.ReadAllBytes(Path.Combine(foreign.GameRoot, "winhttp.dll"));
        InstallFailure? conflict = null;
        try
        {
            windows.InstallAsync(foreign, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        }
        catch (InstallFailure error)
        {
            conflict = error;
        }
        check(conflict is { Code: InstallFailureCode.LoaderConflict, RolledBack: null } &&
              conflict.Path == Path.Combine(foreign.GameRoot, "doorstop_config.ini") &&
              File.ReadAllBytes(Path.Combine(foreign.GameRoot, "winhttp.dll")).AsSpan().SequenceEqual(bepinex) &&
              !Directory.Exists(foreign.ManagerPath),
            "Install refuses a game whose Doorstop starts another loader, and changes nothing");

        var proxy = WindowsGame(Path.Combine(root, "foreign-proxy"));
        WriteAssembly(proxy.EntryAssemblyPath, hooked: false);
        File.WriteAllBytes(Path.Combine(proxy.GameRoot, "winhttp.dll"), [0x4d, 0x5a, 9, 9]);
        InstallFailure? proxyConflict = null;
        try
        {
            windows.InstallAsync(proxy, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        }
        catch (InstallFailure error)
        {
            proxyConflict = error;
        }
        check(proxyConflict?.Code == InstallFailureCode.LoaderConflict &&
              File.ReadAllBytes(Path.Combine(proxy.GameRoot, "winhttp.dll")).AsSpan().SequenceEqual(new byte[] { 0x4d, 0x5a, 9, 9 }),
            "Another tool's winhttp.dll without a Doorstop config is left alone");
        File.Copy(Path.Combine(bundle, "winhttp-x64.dll"), Path.Combine(proxy.GameRoot, "winhttp.dll"), overwrite: true);
        windows.InstallAsync(proxy, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        check(Read(proxy).Injection == InjectionMethod.Doorstop, "UMM's own winhttp.dll left without its config is repaired");

        var updated = WindowsGame(Path.Combine(root, "stale-original"));
        WriteAssembly(updated.EntryAssemblyPath, hooked: false);
        File.Copy(updated.EntryAssemblyPath, updated.OriginalBackupPath);
        WriteAssembly(updated.EntryAssemblyPath, hooked: true);
        var patchedNewer = File.ReadAllBytes(updated.EntryAssemblyPath);
        windows.RestoreOriginal(updated);
        check(File.ReadAllBytes(updated.EntryAssemblyPath).AsSpan().SequenceEqual(patchedNewer),
            "Restore never copies a backup from another game version over the current one");
        WriteAssembly(updated.EntryAssemblyPath, hooked: false);
        var cleanNewer = File.ReadAllBytes(updated.EntryAssemblyPath);
        windows.RestoreOriginal(updated);
        check(File.ReadAllBytes(updated.EntryAssemblyPath).AsSpan().SequenceEqual(cleanNewer),
            "Restore leaves an unpatched game assembly as it is");

        var disabled = WindowsGame(Path.Combine(root, "doorstop-disabled-install"));
        WriteAssembly(disabled.EntryAssemblyPath, hooked: false);
        WriteWindowsDoorstop(disabled.GameRoot, "false", target, version: true);
        windows.InstallAsync(disabled, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        check(Read(disabled).Injection == InjectionMethod.Doorstop &&
              File.ReadAllText(Path.Combine(disabled.GameRoot, "doorstop_config.ini")).Contains("enabled=true", StringComparison.Ordinal),
            "Install turns a disabled UMM Doorstop back on");

        var x86 = WindowsGame(Path.Combine(root, "doorstop-32-bit"));
        WriteAssembly(x86.EntryAssemblyPath, hooked: false);
        var pe = new byte[128];
        pe[0] = (byte)'M'; pe[1] = (byte)'Z'; pe[0x3C] = 64;
        pe[64] = (byte)'P'; pe[65] = (byte)'E'; pe[68] = 0x4c; pe[69] = 0x01;
        File.WriteAllBytes(x86.AppPath, pe);
        windows.InstallAsync(x86, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        check(File.ReadAllBytes(Path.Combine(x86.GameRoot, "winhttp.dll")).AsSpan()
                  .SequenceEqual(File.ReadAllBytes(Path.Combine(bundle, "winhttp-x86.dll"))),
            "A 32-bit game gets the 32-bit winhttp.dll");
    }

    private static void CheckUnixLaunches(string root, Action<bool, string> check)
    {
        var previousClient = Environment.GetEnvironmentVariable("STEAM_COMPAT_CLIENT_INSTALL_PATH");
        var bundle = Path.Combine(PayloadDirectory(), "Doorstop");
        var client = Path.Combine(root, "steam client fixture");
        var game = LinuxGame(Path.Combine(client, "steamapps", "common", "ADanceOfFireAndIce"));
        WriteAssembly(game.EntryAssemblyPath, hooked: false);
        WriteNativeGame(game.AppPath);
        WriteSteamLibraries(client, client);
        WriteSteamManifest(client, game);
        SelectSteamUser(client, 1);
        WriteLaunchOptions(client, "\"977950\" { \"LastPlayed\" \"123\" }");
        var steamRunning = false;
        var installer = InstallerFor(root, steamClientRoots: [client], steamRunning: () => steamRunning, unixHost: true);
        var script = Path.GetFullPath(Path.Combine(game.GameRoot, "run.sh"));
        var quoted = SteamLaunchOptions.ShellQuote(script);
        var expected = quoted + " %command%";
        string Current(uint account = 1) =>
            SteamLaunchOptions.ReadCurrent(Path.Combine(client, "userdata", account.ToString(), "config", "localconfig.vdf")) ?? "<unreadable>";

        var before = installer.ReadLaunch(game, null);
        check(before is { Required: true, Proton: false, State: LaunchOptionState.Missing, SteamFound: true, SelectedAccount: "1", Reason: null } &&
              before.Option == expected,
            "Linux needs the game's run.sh before %command% for the signed-in Steam account");

        var patchedGame = LinuxGame(Path.Combine(client, "steamapps", "common", "ADanceOfFireAndIce patched"));
        WriteAssembly(patchedGame.EntryAssemblyPath, hooked: false);
        File.Copy(patchedGame.EntryAssemblyPath, patchedGame.OriginalBackupPath);
        Hook(patchedGame.EntryAssemblyPath);
        var hookedBytes = File.ReadAllBytes(patchedGame.EntryAssemblyPath);
        WriteSteamManifest(client, patchedGame);
        steamRunning = true;
        var waiting = installer.InstallAsync(patchedGame, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        check(waiting is { AssemblyPatchKept: true, LaunchOption.Outcome: LaunchOptionOutcome.Skipped } &&
              File.ReadAllBytes(patchedGame.EntryAssemblyPath).AsSpan().SequenceEqual(hookedBytes) &&
              PayloadChecks.Bundled().Upgrades(installer.ReadStatus(patchedGame)) &&
              installer.ReadStatus(patchedGame) is { AssemblyPatchKept: true, Injection: InjectionMethod.Assembly },
            "Without the launch option the old assembly patch keeps starting UMM, the status says so, and the update is still offered");
        steamRunning = false;
        var finished = installer.SetLaunchOption(patchedGame, null);
        check(finished.Outcome == LaunchOptionOutcome.Set && !StarterRemains(patchedGame.EntryAssemblyPath) &&
              installer.ReadStatus(patchedGame) is { HookInstalled: false, Injection: InjectionMethod.Doorstop },
            "Once the launch option is in, the old patch comes out so UMM starts only once");
        WriteSteamManifest(client, game);
        SetLaunchOptions(client, "");

        steamRunning = true;
        InstallFailure? refused = null;
        try
        {
            installer.InstallAsync(game, PayloadDirectory(), forcePayload: false, new InstallOptions(LaunchOptionRequested: true))
                .GetAwaiter().GetResult();
        }
        catch (InstallFailure error)
        {
            refused = error;
        }
        check(refused is { Code: InstallFailureCode.SteamRunning, RolledBack: null } &&
              !Directory.Exists(game.ManagerPath) && !File.Exists(script),
            "An install that needs Steam closed stops before changing anything while Steam runs");

        var skipped = installer.InstallAsync(game, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        check(skipped.LaunchOption.Outcome == LaunchOptionOutcome.Skipped &&
              installer.ReadLaunch(game, null).State == LaunchOptionState.Missing &&
              installer.ReadStatus(game).DoorstopInstalled && Current() == "",
            "Unless the app asks, a running Steam leaves the launch option for later and the install goes on");

        steamRunning = false;
        var installed = installer.InstallAsync(game, PayloadDirectory(), forcePayload: false, new InstallOptions(true))
            .GetAwaiter().GetResult();
        var status = installer.ReadStatus(game);
        check(installed.LaunchOption.Outcome == LaunchOptionOutcome.Set && Current() == expected &&
              installer.ReadLaunch(game, null).State == LaunchOptionState.Set &&
              status.Injection == InjectionMethod.Doorstop && !status.HookInstalled &&
              Backups(Path.Combine(client, "userdata", "1", "config"), "localconfig.vdf").Any(),
            "With Steam closed the install writes the launch option after backing up Steam's config");
        var text = File.ReadAllText(script);
        check(text.Contains("\ntarget_assembly=\"ADanceOfFireAndIce_Data/Managed/UnityModManager/UnityModManager.dll\"\n", StringComparison.Ordinal) &&
              text.Contains("\nenabled=\"1\"\n", StringComparison.Ordinal) &&
              text.Contains("enabled=\"$(doorstop_bool \"$2\")\"", StringComparison.Ordinal) &&
              (OperatingSystem.IsWindows() || (File.GetUnixFileMode(script) & UnixFileMode.UserExecute) != 0) &&
              File.ReadAllBytes(Path.Combine(game.GameRoot, "libdoorstop.so")).AsSpan()
                  .SequenceEqual(File.ReadAllBytes(Path.Combine(bundle, "libdoorstop.so"))),
            "Linux gets Doorstop's own run.sh pointed at UMM and executable, beside libdoorstop.so");

        check(text.Contains("if grep -q UnityModManagerStarter \"${BASEDIR}/\"\"ADanceOfFireAndIce_Data/Managed/UnityEngine.CoreModule.dll\" 2>/dev/null; then enabled=\"0\"; fi\ntarget_assembly=\"$(abs_path", StringComparison.Ordinal),
            "run.sh keeps Doorstop off while an older assembly patch still starts UMM");

        var bundled = PayloadChecks.Bundled();
        check(installer.ReadStatus(game) is { ManagerVersion: "0.34.2.0", HarmonyVersion: "2.4.3.0" } fresh && !bundled.Upgrades(fresh),
            "A fresh install reads UMM 0.34.2 with Harmony 2.4.3 and Doorstop, and needs no UMM update");
        File.Copy(PayloadChecks.FakeHarmony(Path.Combine(root, "left-harmony"), "abi-2.3", new(2, 3, 6, 0)),
            Path.Combine(game.ManagerPath, "0Harmony.dll"), overwrite: true);
        check(bundled.Upgrades(installer.ReadStatus(game)),
            "The Harmony 2.3.6 build that earlier AMM versions installed asks for a UMM update");
        installer.InstallAsync(game, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        check(!bundled.Upgrades(installer.ReadStatus(game)), "Installing again brings back the bundled Harmony");

        check(SteamLaunchOptions.Compose("-force-glcore", game, proton: false) == quoted + " %command% -force-glcore" &&
              SteamLaunchOptions.Compose("gamemoderun %command%", game, proton: false) == "gamemoderun " + quoted + " %command%" &&
              SteamLaunchOptions.Compose("MANGOHUD=1 %command% -x", game, proton: false) == "MANGOHUD=1 " + quoted + " %command% -x",
            "Doorstop goes right before %command%, and options without it become game arguments");
        check(SteamLaunchOptions.Compose("\"/elsewhere/run_bepinex.sh\" %command%", game, proton: false) is null &&
              SteamLaunchOptions.Compose("./run.sh --doorstop-enabled false %command%", game, proton: false) is null &&
              SteamLaunchOptions.Compose("echo hi; %command%", game, proton: false) is null,
            "Another loader script, overrides on this one, or shell syntax are left for the person to sort out");
        check(SteamLaunchOptions.State("./run.sh %command% --doorstop-enabled false", game, proton: false) == LaunchOptionState.Missing &&
              SteamLaunchOptions.Compose("%command% --doorstop-enabled false", game, proton: false) is null &&
              SteamLaunchOptions.Compose("gamemoderun \"%command%\"", game, proton: false) is null &&
              SteamLaunchOptions.Compose("sh -c 'exec %command%'", game, proton: false) is null &&
              SteamLaunchOptions.Compose("%command% %command%", game, proton: false) is null &&
              SteamLaunchOptions.State("WINEDLLOVERRIDES=\"winhttp=n,b\" WINEDLLOVERRIDES=\"d3d11=n\" %command%", game, proton: true) ==
              LaunchOptionState.Missing,
            "Doorstop overrides after the game, quoted or nested %command%, and a later Proton override are not taken as set");
        check(SteamLaunchOptions.State("./run.sh %command%", game, proton: false) == LaunchOptionState.Set &&
              SteamLaunchOptions.State("bash " + quoted + " %command%", game, proton: false) == LaunchOptionState.Set &&
              SteamLaunchOptions.State("./run.sh --doorstop-enabled false %command%", game, proton: false) == LaunchOptionState.Missing &&
              SteamLaunchOptions.State("%command%", game, proton: false) == LaunchOptionState.Missing,
            "Only this game's run.sh before %command%, without Doorstop overrides, counts as set");
        check(SteamLaunchOptions.Compose("", game, proton: true) == SteamLaunchOptions.ProtonOverride + " %command%" &&
              SteamLaunchOptions.Compose("-dx11", game, proton: true) == SteamLaunchOptions.ProtonOverride + " %command% -dx11" &&
              SteamLaunchOptions.Compose("WINEDLLOVERRIDES=\"d3d11=n\" %command%", game, proton: true) is null &&
              SteamLaunchOptions.State("WINEDLLOVERRIDES=\"winhttp=n,b\" %command%", game, proton: true) == LaunchOptionState.Set &&
              SteamLaunchOptions.State("WINEDLLOVERRIDES=\"d3d11,winhttp=n;dxgi=b\" %command%", game, proton: true) == LaunchOptionState.Set,
            "Proton gets a WINEDLLOVERRIDES entry for winhttp, and an existing one is left alone");
        var winhttp = SteamLaunchOptions.ProtonOverride;
        check(SteamLaunchOptions.State(winhttp + " " + quoted + " %command%", game, proton: true) == LaunchOptionState.Missing &&
              SteamLaunchOptions.Compose(quoted + " %command% -dx11", game, proton: true) == winhttp + " %command% -dx11" &&
              SteamLaunchOptions.Compose(winhttp + " " + quoted + " %command%", game, proton: true) == winhttp + " %command%" &&
              SteamLaunchOptions.State(winhttp + " " + quoted + " %command%", game, proton: false) == LaunchOptionState.Missing &&
              SteamLaunchOptions.Compose(winhttp + " %command% -x", game, proton: false) == quoted + " %command% -x" &&
              SteamLaunchOptions.Compose(winhttp + " " + quoted + " %command%", game, proton: false) == quoted + " %command%" &&
              SteamLaunchOptions.Compose("gamemoderun " + quoted + " %command%", game, proton: true) == winhttp + " gamemoderun %command%",
            "Switching between the native game and Proton swaps AMM's own value and keeps the person's options");

        SetLaunchOptions(client, "");
        var pasting = installer.InstallAsync(game, PayloadDirectory(), forcePayload: false, new InstallOptions(SkipLaunchOption: true))
            .GetAwaiter().GetResult();
        check(pasting.LaunchOption.Outcome == LaunchOptionOutcome.Skipped && Current() == "",
            "An install for someone who pastes the option themselves leaves Steam's config alone");

        SetLaunchOptions(client, "gamemoderun %command%");
        installer.InstallAsync(game, PayloadDirectory(), forcePayload: false, new InstallOptions(true)).GetAwaiter().GetResult();
        check(Current() == "gamemoderun " + quoted + " %command%", "The install keeps the person's own launch options around Doorstop");

        SetLaunchOptions(client, "\"/elsewhere/run_bepinex.sh\" %command%");
        var blocked = installer.InstallAsync(game, PayloadDirectory(), forcePayload: false, new InstallOptions(true))
            .GetAwaiter().GetResult();
        check(blocked.LaunchOption is { Outcome: LaunchOptionOutcome.Manual, Reason: LaunchOptionReason.OptionConflict } &&
              Current() == "\"/elsewhere/run_bepinex.sh\" %command%",
            "A launch option that starts another loader is not touched and needs the person");

        SetLaunchOptions(client, "");
        check(installer.ReadLaunch(game, null).State == LaunchOptionState.Missing && !bundled.Upgrades(installer.ReadStatus(game)),
            "A launch option removed later is reported without asking for a UMM update");
        var restored = installer.SetLaunchOption(game, null);
        check(restored.Outcome == LaunchOptionOutcome.Set && installer.ReadLaunch(game, null).State == LaunchOptionState.Set,
            "Setting the launch option on its own puts it back");
        steamRunning = true;
        InstallFailure? busy = null;
        SetLaunchOptions(client, "");
        try
        {
            installer.SetLaunchOption(game, null);
        }
        catch (InstallFailure error)
        {
            busy = error;
        }
        check(busy?.Code == InstallFailureCode.SteamRunning && Current() == "",
            "Setting the launch option refuses to write while Steam runs");
        steamRunning = false;

        SetLaunchOptions(client, "%command%", account: 2);
        File.Delete(Path.Combine(client, "config", "loginusers.vdf"));
        var ambiguous = installer.ReadLaunch(game, null);
        check(ambiguous is { AccountAmbiguous: true, SelectedAccount: null, Reason: LaunchOptionReason.AccountAmbiguous } &&
              ambiguous.Accounts.Count == 2,
            "Two Steam accounts with no signed-in one are offered instead of guessed");
        var picked = installer.SetLaunchOption(game, "2");
        check(picked.Outcome == LaunchOptionOutcome.Set && Current(2) == expected && Current() == "",
            "Picking an account writes only that account's launch option");
        File.WriteAllText(Path.Combine(client, "config", "loginusers.vdf"),
            "\"users\" { \"76561197960265729\" { \"AccountName\" \"first\" } \"76561197960265730\" { \"AccountName\" \"second\" } }");
        File.WriteAllText(Path.Combine(client, "registry.vdf"),
            "\"Registry\" { \"HKCU\" { \"Software\" { \"Valve\" { \"Steam\" { \"AutoLoginUser\" \"second\" } } } } }");
        check(installer.ReadLaunch(game, null).SelectedAccount == "2",
            "Without a most recent account, the one Steam signs in automatically is chosen");
        File.Delete(Path.Combine(client, "registry.vdf"));
        var avatars = Path.Combine(client, "config", "avatarcache");
        Directory.CreateDirectory(avatars);
        File.WriteAllBytes(Path.Combine(avatars, "76561197960265730.png"), [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);
        File.WriteAllText(Path.Combine(avatars, "76561197960265729.png"), "not an image");
        var withAvatars = installer.ReadLaunch(game, "2").Accounts;
        check(withAvatars.Single(a => a.Id == "2").Avatar == "data:image/png;base64,iVBORw0KGgo=" &&
              withAvatars.Single(a => a.Id == "1").Avatar is null,
            "The account picker gets each account's cached Steam profile picture, and nothing for a file that is not one");
        SelectSteamUser(client, 1, 2);
        check(installer.ReadLaunch(game, null).SelectedAccount == "1", "The account Steam signed in last is chosen on its own");
        check(installer.ReadLaunch(game, "3") is { SelectedAccount: null, Reason: LaunchOptionReason.AccountMissing } &&
              installer.SetLaunchOption(game, "3").Outcome == LaunchOptionOutcome.Manual,
            "An account the person picked that has no config is never swapped for another account");

        var configFile = Path.Combine(client, "userdata", "1", "config", "localconfig.vdf");
        if (!OperatingSystem.IsWindows())
        {
            SetLaunchOptions(client, "");
            File.SetUnixFileMode(configFile, UnixFileMode.UserRead | UnixFileMode.UserWrite);
            installer.SetLaunchOption(game, null);
            check(File.GetUnixFileMode(configFile) == (UnixFileMode.UserRead | UnixFileMode.UserWrite),
                "Writing Steam's config keeps its file permissions");
        }
        SetLaunchOptions(client, "");
        var invalid = File.ReadAllBytes(configFile).Concat(new byte[] { 0x2f, 0x2f, 0xff, 0x0a }).ToArray();
        File.WriteAllBytes(configFile, invalid);
        check(installer.SetLaunchOption(game, null) is { Outcome: LaunchOptionOutcome.Manual } &&
              File.ReadAllBytes(configFile).AsSpan().SequenceEqual(invalid),
            "A config with invalid UTF-8 is not rewritten with replacement characters");
        SetLaunchOptions(client, "");

        var secondaryLibrary = Path.Combine(root, "registered secondary library");
        var secondary = LinuxGame(Path.Combine(secondaryLibrary, "steamapps", "common", "ADanceOfFireAndIce"));
        WriteAssembly(secondary.EntryAssemblyPath, hooked: false);
        WriteSteamManifest(secondaryLibrary, secondary);
        WriteSteamLibraries(client, client, secondaryLibrary);
        check(installer.ReadLaunch(secondary, null) is { SteamFound: true, SelectedAccount: "1" },
            "A registered secondary library uses the primary Steam client's launch options");

        var unregisteredLibrary = Path.Combine(root, "unregistered library");
        var unregistered = LinuxGame(Path.Combine(unregisteredLibrary, "steamapps", "common", "ADanceOfFireAndIce"));
        WriteSteamManifest(unregisteredLibrary, unregistered);
        check(installer.ReadLaunch(unregistered, null) is { SteamFound: false, Reason: LaunchOptionReason.SteamNotFound },
            "A manifest in an unregistered library does not borrow another installation's Steam settings");

        var separate = LinuxGame(Path.Combine(root, "manually selected game"));
        WriteAssembly(separate.EntryAssemblyPath, hooked: false);
        var manual = installer.InstallAsync(separate, PayloadDirectory(), forcePayload: false, new InstallOptions(true))
            .GetAwaiter().GetResult();
        check(manual.LaunchOption is { Outcome: LaunchOptionOutcome.Manual, Reason: LaunchOptionReason.SteamNotFound } &&
              installer.ReadStatus(separate).DoorstopInstalled,
            "A game outside Steam's libraries still gets Doorstop and a launch option to paste");

        var custom = LinuxGame(Path.Combine(root, "custom launcher"));
        WriteAssembly(custom.EntryAssemblyPath, hooked: false);
        File.WriteAllText(Path.Combine(custom.GameRoot, "run.sh"), "#!/bin/sh\nexec ./ADanceOfFireAndIce.x86_64 -windowed \"$@\"\n");
        InstallFailure? launcher = null;
        try
        {
            installer.InstallAsync(custom, PayloadDirectory(), forcePayload: false).GetAwaiter().GetResult();
        }
        catch (InstallFailure error)
        {
            launcher = error;
        }
        check(launcher?.Code == InstallFailureCode.LoaderConflict &&
              File.ReadAllText(Path.Combine(custom.GameRoot, "run.sh")).Contains("-windowed", StringComparison.Ordinal),
            "A person's own run.sh that is not Doorstop's is not replaced");

        installer.RemoveHook(game);
        var removed = installer.ReadStatus(game);
        check(File.Exists(script) && File.ReadAllText(script).Contains("\nenabled=\"0\"\n", StringComparison.Ordinal) &&
              File.Exists(Path.Combine(game.GameRoot, "libdoorstop.so")) &&
              removed.Injection == InjectionMethod.None && !removed.DoorstopInstalled &&
              Backups(game.GameRoot, "run.sh").Any(),
            "Uninstall on Linux turns run.sh off but keeps it, so Steam can still start the game");

        var proton = WindowsGame(Path.Combine(client, "steamapps", "common", "A Dance of Fire and Ice Proton"));
        WriteAssembly(proton.EntryAssemblyPath, hooked: false);
        WriteSteamManifest(client, proton);
        SetLaunchOptions(client, "");
        var protonResult = installer.InstallAsync(proton, PayloadDirectory(), forcePayload: false, new InstallOptions(true))
            .GetAwaiter().GetResult();
        check(protonResult.LaunchOption.Outcome == LaunchOptionOutcome.Set &&
              Current() == SteamLaunchOptions.ProtonOverride + " %command%" &&
              File.Exists(Path.Combine(proton.GameRoot, "winhttp.dll")) &&
              installer.ReadLaunch(proton, null) is { Proton: true, State: LaunchOptionState.Set } &&
              installer.ReadStatus(proton).Injection == InjectionMethod.Doorstop,
            "Proton gets the Windows Doorstop files and a WINEDLLOVERRIDES launch option");
        string[] log = ["7th Beat Games", "A Dance of Fire and Ice", "Player.log"];
        var flatpakGame = WindowsGame(Path.Combine(root, "home", ".var", "app", "com.valvesoftware.Steam", "data", "Steam",
            "steamapps", "common", "loose"));
        check(GameLogLocator.LinuxPlayerLog(proton, "/home/player", [client]) ==
              Path.Combine([client, "steamapps", "compatdata", "977950", "pfx", "drive_c", "users", "steamuser", "AppData", "LocalLow", .. log]) &&
              GameLogLocator.LinuxPlayerLog(game, "/home/player", [client]) == Path.Combine(["/home/player", ".config", "unity3d", .. log]) &&
              GameLogLocator.LinuxPlayerLog(MacGame(flatpakGame.GameRoot), "/home/player", [client]) ==
              Path.Combine([root, "home", ".var", "app", "com.valvesoftware.Steam", ".config", "unity3d", .. log]),
            "The game log comes from the Wine prefix under Proton and from the sandbox home for Flatpak Steam");

        var heldProton = WindowsGame(Path.Combine(client, "steamapps", "common", "A Dance of Fire and Ice Proton patched"));
        WriteAssembly(heldProton.EntryAssemblyPath, hooked: false);
        File.Copy(heldProton.EntryAssemblyPath, heldProton.OriginalBackupPath);
        Hook(heldProton.EntryAssemblyPath);
        WriteSteamManifest(client, heldProton);
        SetLaunchOptions(client, "");
        var held = installer.InstallAsync(heldProton, PayloadDirectory(), forcePayload: false, new InstallOptions(SkipLaunchOption: true))
            .GetAwaiter().GetResult();
        var heldIni = Path.Combine(heldProton.GameRoot, "doorstop_config.ini");
        check(held.AssemblyPatchKept && File.ReadAllText(heldIni).Contains("\nenabled=false", StringComparison.Ordinal) &&
              installer.ReadStatus(heldProton) is { AssemblyPatchKept: true, Injection: InjectionMethod.Assembly },
            "Under Proton the Doorstop config stays off while the old patch still starts UMM");
        installer.SetLaunchOption(heldProton, null);
        check(File.ReadAllText(heldIni).Contains("\nenabled=true", StringComparison.Ordinal) &&
              !StarterRemains(heldProton.EntryAssemblyPath) &&
              installer.ReadStatus(heldProton) is { AssemblyPatchKept: false, Injection: InjectionMethod.Doorstop },
            "Writing the Proton launch option turns Doorstop on and removes the old patch");

        var mac = MacGame(Path.Combine(client, "steamapps", "common", "ADOFAI mac with spaces"));
        WriteAssembly(mac.EntryAssemblyPath, hooked: false);
        WriteSteamManifest(client, mac);
        SetLaunchOptions(client, "");
        var macResult = installer.InstallAsync(mac, PayloadDirectory(), forcePayload: false, new InstallOptions(true))
            .GetAwaiter().GetResult();
        var macScript = Path.GetFullPath(Path.Combine(mac.GameRoot, "run.sh"));
        check(macResult.LaunchOption.Outcome == LaunchOptionOutcome.Set &&
              Current() == SteamLaunchOptions.ShellQuote(macScript) + " %command%" &&
              File.ReadAllText(macScript).Contains(
                  "\ntarget_assembly=\"ADanceOfFireAndIce.app/Contents/Resources/Data/Managed/UnityModManager/UnityModManager.dll\"\n",
                  StringComparison.Ordinal) &&
              File.ReadAllBytes(Path.Combine(mac.GameRoot, "libdoorstop.dylib")).AsSpan()
                  .SequenceEqual(File.ReadAllBytes(Path.Combine(bundle, "libdoorstop.dylib"))) &&
              installer.ReadStatus(mac).Injection == InjectionMethod.Doorstop,
            "macOS gets run.sh and libdoorstop.dylib beside the app, outside its signed bundle, and a quoted launch option");
        check(Environment.GetEnvironmentVariable("STEAM_COMPAT_CLIENT_INSTALL_PATH") == previousClient,
            "Doorstop checks leave the host's Steam environment unchanged");
    }

    internal static void CheckVdf(Action<bool, string> check)
    {
        var path = SteamLaunchOptions.AppPath;
        var text = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n" +
                   "\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"123\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1\"\n" +
                   "\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
        var value = "\"/a b/run.sh\" %command%";
        var added = VdfEditor.SetValue(text, path, "LaunchOptions", value);
        var block = "\t\t\t\t\t\"977950\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"\\\"/a b/run.sh\\\" %command%\"\n\t\t\t\t\t}\n";
        var appsClose = text.LastIndexOf("\t\t\t\t}\n\t\t\t}", StringComparison.Ordinal);
        check(added == text.Insert(appsClose, block),
            "A missing app block is added inside apps with Steam's tabs and escaped quotes");
        check(VdfEditor.GetValue(added, path, "LaunchOptions") == value, "The written launch option reads back exactly");
        var replaced = VdfEditor.SetValue(added, path, "LaunchOptions", "%command%");
        check(replaced == added.Replace("\"\\\"/a b/run.sh\\\" %command%\"", "\"%command%\"", StringComparison.Ordinal),
            "An existing launch option is replaced in place, leaving every other byte");
        var lower = text.Replace("\"Software\"", "\"software\"", StringComparison.Ordinal).Replace("\"apps\"", "\"Apps\"", StringComparison.Ordinal);
        check(VdfEditor.GetValue(VdfEditor.SetValue(lower, path, "LaunchOptions", "x"), path, "LaunchOptions") == "x",
            "Keys match without regard to case, as in Steam");
        var crlf = text.Replace("\n", "\r\n", StringComparison.Ordinal);
        check(!VdfEditor.SetValue(crlf, path, "LaunchOptions", "x").Replace("\r\n", "", StringComparison.Ordinal).Contains('\n'),
            "Windows line endings stay Windows line endings");
        var shallow = "\"UserLocalConfigStore\"\n{\n\t\"friends\"\t\t\"1\"\n}\n";
        check(VdfEditor.GetValue(VdfEditor.SetValue(shallow, path, "LaunchOptions", "x"), path, "LaunchOptions") == "x",
            "Missing Software, Valve, Steam and apps blocks are created");
        var duplicated = text.Replace("\t\t\t\t\t\"123\"", "\t\t\t\t\t\"977950\"\n\t\t\t\t\t{\n\t\t\t\t\t}\n\t\t\t\t\t\"977950\"",
            StringComparison.Ordinal);
        var conditional = VdfEditor.SetValue(text, path, "LaunchOptions", "x")
            .Replace("\"LaunchOptions\"\t\t\"x\"", "\"LaunchOptions\"\t\t\"x\" [$WIN32]", StringComparison.Ordinal);
        var rejected = 0;
        foreach (var broken in new[] { "\"UserLocalConfigStore\"\n{\n\t\"a\"\t\t\"b\n}", "\"Other\" { }", "\"UserLocalConfigStore\" {",
                     duplicated, conditional })
        {
            try { VdfEditor.SetValue(broken, path, "LaunchOptions", "x"); }
            catch (FormatException) { rejected++; }
        }
        check(rejected == 5, "Broken files, files without UserLocalConfigStore, and duplicate or conditional keys are refused");
    }

    private static void Hook(string path)
    {
        using var module = ModuleDefMD.Load(File.ReadAllBytes(path));
        var starter = new TypeDefUser("UnityModManagerNet.Injection", "UnityModManagerStarter", module.CorLibTypes.Object.TypeDefOrRef)
        {
            Attributes = DnTypeAttributes.Public | DnTypeAttributes.Class
        };
        var start = new MethodDefUser("Start", MethodSig.CreateStatic(module.CorLibTypes.Void),
            DnMethodImplAttributes.IL | DnMethodImplAttributes.Managed,
            DnMethodAttributes.Public | DnMethodAttributes.Static | DnMethodAttributes.HideBySig)
        { Body = new CilBody() };
        start.Body.Instructions.Add(OpCodes.Ret.ToInstruction());
        starter.Methods.Add(start);
        module.Types.Add(starter);
        module.Types.Add(new TypeDefUser("UnityModManagerNet.Marks", "IsDirty", module.CorLibTypes.Object.TypeDefOrRef));
        var cctor = module.Types.First(t => t.FullName == "UnityEngine.MonoBehaviour").Methods.First(m => m.Name == ".cctor");
        cctor.Body.Instructions.Insert(0, OpCodes.Call.ToInstruction(start));
        module.Write(path);
    }

    private static void PrepareUnixGame(GameInstallation game)
    {
        WriteAssembly(game.EntryAssemblyPath, hooked: false);
        WriteNativeGame(game.AppPath);
        PlaceManager(game);
        WriteUnixDoorstop(game.GameRoot, "libdoorstop.so", "1",
            "ADanceOfFireAndIce_Data/Managed/UnityModManager/UnityModManager.dll");
    }

    private static void WritePreloadWrapper(GameInstallation game, string? enabled, string? target)
    {
        WriteNativeGame(Path.Combine(game.GameRoot, "ADanceOfFireAndIce.real"));
        var text = "#!/bin/sh\nexport LD_PRELOAD=\"./libdoorstop.so\"\n";
        if (enabled is not null)
            text += "export DOORSTOP_ENABLED=\"" + enabled + "\"\n";
        if (target is not null)
            text += "export DOORSTOP_TARGET_ASSEMBLY=\"" + target + "\"\n";
        File.WriteAllText(game.AppPath, text + "exec ./ADanceOfFireAndIce.real \"$@\"\n");
    }

    private static void WriteNativeGame(string path) =>
        File.WriteAllBytes(path, [0x7f, (byte)'E', (byte)'L', (byte)'F']);

    private static void CheckQuotedIni(string root, string target, char quote, Action<bool, string> check)
    {
        var game = WindowsGame(Path.Combine(root, "doorstop-quoted-" + (quote == '"' ? "double" : "single")));
        WriteAssembly(game.EntryAssemblyPath, hooked: false);
        PlaceManager(game);
        var style = quote == '"' ? "double" : "single";
        WriteWindowsDoorstop(game.GameRoot, $"{quote}false{quote}", $"{quote}{target}{quote}", version: true);
        check(Read(game).Injection == InjectionMethod.None, $"Quoted {style} enabled=false stays disabled");
        WriteWindowsDoorstop(game.GameRoot, $"{quote}true{quote}", $"{quote}{target}{quote}", version: true);
        check(Read(game).Injection == InjectionMethod.Doorstop, $"Quoted {style} enabled and target_assembly count as UMM Doorstop");
        InstallerFor(root).RemoveHook(game);
        check(!File.Exists(Path.Combine(game.GameRoot, "winhttp.dll")) &&
              !File.Exists(Path.Combine(game.GameRoot, "doorstop_config.ini")) &&
              Backups(game.GameRoot, "winhttp.dll").Any() &&
              Backups(game.GameRoot, "doorstop_config.ini").Any(),
            $"Uninstall removes Doorstop files when {style} quotes surround the UMM target");
    }

    private static void CheckProtonTargets(string root, Action<bool, string> check)
    {
        var standard = WindowsGame(Path.Combine(root, "doorstop-proton-default"));
        WriteAssembly(standard.EntryAssemblyPath, hooked: false);
        PlaceManager(standard);
        var dll = Path.GetFullPath(Path.Combine(standard.ManagerPath, "UnityModManager.dll"));
        var drivePath = "Z:" + dll.Replace('/', '\\');
        WriteWindowsDoorstop(standard.GameRoot, "\"true\"", "\"" + drivePath + "\"", version: true);
        check(Read(standard).Injection == InjectionMethod.Doorstop,
            "A quoted Proton Z: target maps through Wine's default root");

        var library = Path.GetFullPath(Path.Combine(root, "proton-library"));
        var custom = WindowsGame(Path.Combine(library, "steamapps", "common", "A Dance of Fire and Ice"));
        WriteAssembly(custom.EntryAssemblyPath, hooked: false);
        PlaceManager(custom);
        var dosdevices = Path.Combine(library, "steamapps", "compatdata", "977950", "pfx", "dosdevices");
        Directory.CreateDirectory(dosdevices);
        Directory.CreateSymbolicLink(Path.Combine(dosdevices, "z:"), library);
        var relative = Path.GetRelativePath(library, Path.GetFullPath(Path.Combine(custom.ManagerPath, "UnityModManager.dll")));
        WriteWindowsDoorstop(custom.GameRoot, "true", "Z:\\" + relative.Replace(Path.DirectorySeparatorChar, '\\'), version: false);
        check(Read(custom).Injection == InjectionMethod.Doorstop,
            "A Proton Z: target resolves through the game's dosdevices mapping");
    }

    private static void WriteSteamLibraries(string steamRoot, params string[] libraries)
    {
        var steamapps = Path.Combine(steamRoot, "steamapps");
        Directory.CreateDirectory(steamapps);
        var entries = libraries.Select((path, index) => $"\"{index}\" {{ \"path\" {VdfString(path)} }}");
        File.WriteAllText(Path.Combine(steamapps, "libraryfolders.vdf"),
            "\"libraryfolders\" { " + string.Join("\n", entries) + " }");
    }

    private static void WriteSteamManifest(string library, GameInstallation game)
    {
        var steamapps = Path.Combine(library, "steamapps");
        Directory.CreateDirectory(steamapps);
        File.WriteAllText(Path.Combine(steamapps, "appmanifest_977950.acf"),
            "\"AppState\" { \"appid\" \"977950\" \"installdir\" " + VdfString(Path.GetFileName(game.GameRoot)) + " }");
    }

    private static void SelectSteamUser(string steamRoot, uint current, params uint[] previous)
    {
        var config = Path.Combine(steamRoot, "config");
        Directory.CreateDirectory(config);
        var users = previous.Prepend(current).Select(account =>
            $"\"{76561197960265728UL + account}\" {{ \"MostRecent\" \"{(account == current ? 1 : 0)}\" }}");
        File.WriteAllText(Path.Combine(config, "loginusers.vdf"), "\"users\" { " + string.Join("\n", users) + " }");
    }

    private static void SetLaunchOptions(string steamRoot, string options, uint account = 1) =>
        WriteLaunchOptions(steamRoot, "\"977950\" { \"LaunchOptions\" " + VdfString(options) + " }", account);

    private static string VdfString(string value) =>
        "\"" + value.Replace("\\", "\\\\", StringComparison.Ordinal).Replace("\"", "\\\"", StringComparison.Ordinal) + "\"";

    private static void WriteLaunchOptions(string steamRoot, string apps, uint account = 1)
    {
        var configDir = Path.Combine(steamRoot, "userdata", account.ToString(), "config");
        Directory.CreateDirectory(configDir);
        File.WriteAllText(Path.Combine(configDir, "localconfig.vdf"),
            "\"UserLocalConfigStore\"\n{\n\"Software\"\n{\n\"Valve\"\n{\n\"Steam\"\n{\n\"apps\"\n{\n" + apps + "\n}\n}\n}\n}\n}\n");
    }

    /// A Windows game folder is read as on Windows; on a Unix host it would be a Proton install,
    /// whose Doorstop only runs with Steam's WINEDLLOVERRIDES launch option.
    private static InstallStatus Read(GameInstallation layout) =>
        InstallerFor(layout.GameRoot, unixHost: DoorstopProbe.RuntimeOf(layout) == GameRuntime.Windows ? false : null)
            .ReadStatus(layout);

    /// Steam counts as closed unless a check says otherwise, so the host's own Steam never matters.
    internal static DnlibUmmInstaller InstallerFor(string root, TestLog? log = null,
        IReadOnlyList<string>? steamClientRoots = null, Func<bool>? steamRunning = null, bool? unixHost = null) =>
        new(log ?? new TestLog(), new TestAppData(root), steamClientRoots ?? [], steamRunning ?? (() => false), unixHost);

    private static bool Readable(InstallStatus status) =>
        status.Warning is null || !status.Warning.StartsWith("Could not inspect hook", StringComparison.Ordinal);

    private static IEnumerable<string> Backups(string directory, string name) =>
        Directory.EnumerateFiles(directory, name + ".nativeumm_backup_*");

    private static bool StarterRemains(string path)
    {
        using var module = ModuleDefMD.Load(File.ReadAllBytes(path));
        return module.Types.Any(type => type.FullName == "UnityModManagerNet.Injection.UnityModManagerStarter");
    }

    private static void PlaceManager(GameInstallation layout)
    {
        Directory.CreateDirectory(layout.ManagerPath);
        File.WriteAllBytes(Path.Combine(layout.ManagerPath, "UnityModManager.dll"), [0x4d, 0x5a, 0, 0]);
    }

    private static void WriteWindowsDoorstop(string root, string enabled, string target, bool version)
    {
        Directory.CreateDirectory(root);
        File.WriteAllBytes(Path.Combine(root, "winhttp.dll"), [0x4d, 0x5a, 1, 2]);
        File.WriteAllText(Path.Combine(root, "doorstop_config.ini"),
            "[General]\r\n# Enable Doorstop?\r\nenabled = " + enabled + "\r\ntarget_assembly = " + target + "\r\n");
        var versionPath = Path.Combine(root, ".doorstop_version");
        if (version)
            File.WriteAllText(versionPath, "4.6.0");
        else if (File.Exists(versionPath))
            File.Delete(versionPath);
    }

    private static void WriteUnixDoorstop(string root, string library, string enabled, string target)
    {
        Directory.CreateDirectory(root);
        File.WriteAllBytes(Path.Combine(root, library), [0x7f, (byte)'E', (byte)'L', (byte)'F']);
        File.WriteAllText(Path.Combine(root, "run.sh"),
            "#!/bin/sh\n# Doorstop start script\nenabled=\"" + enabled + "\"\ntarget_assembly=\"" + target + "\"\n" +
            "enabled=\"$(doorstop_bool \"$2\")\"\ntarget_assembly=\"$(abs_path \"$target_assembly\")\"\n" +
            "export DOORSTOP_ENABLED=\"$enabled\"\nexport DOORSTOP_TARGET_ASSEMBLY=\"$target_assembly\"\n");
        File.WriteAllText(Path.Combine(root, ".doorstop_version"), "4.6.0");
    }

    private static GameInstallation WindowsGame(string root)
    {
        var managed = Path.Combine(root, "A Dance of Fire and Ice_Data", "Managed");
        Directory.CreateDirectory(managed);
        var entry = Path.Combine(managed, "UnityEngine.CoreModule.dll");
        return new(root, Path.Combine(root, "A Dance of Fire and Ice.exe"), managed, entry,
            Path.Combine(managed, "UnityModManager"), Path.Combine(root, "Mods"), entry + ".original_");
    }

    internal static GameInstallation LinuxGame(string root)
    {
        var managed = Path.Combine(root, "ADanceOfFireAndIce_Data", "Managed");
        Directory.CreateDirectory(managed);
        var entry = Path.Combine(managed, "UnityEngine.CoreModule.dll");
        return new(root, Path.Combine(root, "ADanceOfFireAndIce.x86_64"), managed, entry,
            Path.Combine(managed, "UnityModManager"), Path.Combine(root, "Mods"), entry + ".original_");
    }

    private static GameInstallation MacGame(string root)
    {
        var app = Path.Combine(root, "ADanceOfFireAndIce.app");
        var managed = Path.Combine(app, "Contents", "Resources", "Data", "Managed");
        Directory.CreateDirectory(managed);
        var entry = Path.Combine(managed, "UnityEngine.CoreModule.dll");
        return new(root, app, managed, entry,
            Path.Combine(managed, "UnityModManager"), Path.Combine(root, "Mods"), entry + ".original_");
    }

    internal static void WriteAssembly(string path, bool hooked)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        var module = new ModuleDefUser("UnityEngine.CoreModule.dll") { Kind = ModuleKind.Dll };
        var assembly = new AssemblyDefUser("UnityEngine.CoreModule", new Version(1, 0, 0, 0));
        assembly.Modules.Add(module);
        var host = new TypeDefUser("UnityEngine", "MonoBehaviour", module.CorLibTypes.Object.TypeDefOrRef)
        {
            Attributes = DnTypeAttributes.Public | DnTypeAttributes.Abstract | DnTypeAttributes.Class
        };
        var cctor = new MethodDefUser(".cctor", MethodSig.CreateStatic(module.CorLibTypes.Void),
            DnMethodImplAttributes.IL | DnMethodImplAttributes.Managed,
            DnMethodAttributes.Private | DnMethodAttributes.Static | DnMethodAttributes.HideBySig |
            DnMethodAttributes.SpecialName | DnMethodAttributes.RTSpecialName)
        { Body = new CilBody() };
        if (hooked)
        {
            var starter = new TypeDefUser("UnityModManagerNet.Injection", "UnityModManagerStarter", module.CorLibTypes.Object.TypeDefOrRef)
            {
                Attributes = DnTypeAttributes.Public | DnTypeAttributes.Class
            };
            var start = new MethodDefUser("Start", MethodSig.CreateStatic(module.CorLibTypes.Void),
                DnMethodImplAttributes.IL | DnMethodImplAttributes.Managed,
                DnMethodAttributes.Public | DnMethodAttributes.Static | DnMethodAttributes.HideBySig)
            { Body = new CilBody() };
            start.Body.Instructions.Add(OpCodes.Ret.ToInstruction());
            starter.Methods.Add(start);
            module.Types.Add(starter);
            cctor.Body.Instructions.Add(OpCodes.Call.ToInstruction(start));
        }
        cctor.Body.Instructions.Add(OpCodes.Ret.ToInstruction());
        host.Methods.Add(cctor);
        module.Types.Add(host);
        module.Write(path);
    }

    internal static string PayloadDirectory()
    {
        foreach (var start in new[] { Directory.GetCurrentDirectory(), AppContext.BaseDirectory })
        {
            for (var dir = new DirectoryInfo(start); dir is not null; dir = dir.Parent)
            {
                var candidate = Path.Combine(dir.FullName, "resources", "UMMPayload", "UnityModManager.dll");
                if (File.Exists(candidate))
                    return Path.GetDirectoryName(candidate)!;
            }
        }
        throw new Exception("Bundled UMM payload was not found.");
    }

    private sealed class TestAppData(string root) : IAppDataPaths
    {
        public string Cache => Path.Combine(root, "cache");
        public string RemovedMods => Path.Combine(root, "removed-mods");
        public string RemovedUmm => Path.Combine(root, "removed-umm");
    }

    internal sealed class TestLog : IOperationLog
    {
        private readonly List<OperationLogLine> lines = [];
        public void Begin() => lines.Clear();
        public void Info(string message) => lines.Add(new("Info", message));
        public void Warn(string message) => lines.Add(new("Warn", message));
        public void Fail(string message) => lines.Add(new("Fail", message));
        public IReadOnlyList<OperationLogLine> Collect() => lines;
    }
}
