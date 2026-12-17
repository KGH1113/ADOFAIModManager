using dnlib.DotNet;
using NativeUmm.Domain.Installation;
using NativeUmm.Infrastructure.Installation;

internal static class PayloadChecks
{
    public static void Run(string root, Action<bool, string> check)
    {
        var bundled = Path.Combine(DoorstopInstallationChecks.PayloadDirectory(), "0Harmony.dll");
        check(PayloadResolver.IsCompatibleFile("0Harmony.dll", bundled), "The bundled Harmony 2.4.3 is a compatible payload");

        var directory = Path.Combine(root, "harmony-payloads");
        check(PayloadResolver.IsCompatibleFile("0Harmony.dll", FakeHarmony(directory, "newer", new(2, 4, 4, 0))),
            "A newer Harmony 2.4 build is accepted");
        check(!PayloadResolver.IsCompatibleFile("0Harmony.dll", FakeHarmony(directory, "abi-2.3", new(2, 3, 6, 0))),
            "The earlier Harmony 2.3.6 ARM64 build left in a game folder is not reused");
        check(!PayloadResolver.IsCompatibleFile("0Harmony.dll", FakeHarmony(directory, "major-3", new(3, 0, 0, 0))),
            "Harmony 3 is a different major ABI");
        check(!PayloadResolver.IsCompatibleFile("0Harmony.dll", FakeHarmony(directory, "no-arm64", new(2, 4, 3, 0), arm64: false)),
            "A Harmony build without the ARM64 detour backend is rejected");

        CheckUpgrades(check);
    }

    private static void CheckUpgrades(Action<bool, string> check)
    {
        var payload = new BundledPayload(new(0, 34, 2, 0), new(2, 4, 3, 0));
        InstallStatus Installed(string? manager, string? harmony, bool installed = true) =>
            new() { ManagerInstalled = installed, ManagerVersion = manager, HarmonyVersion = harmony };

        check(payload.Upgrades(Installed("0.32.5.0", "2.3.6.0")), "UMM 0.32.5 from earlier AMM versions needs an update");
        check(payload.Upgrades(Installed("0.33.3.0", "2.3.6.0")), "UMM 0.33.3 from the official installer needs an update");
        check(payload.Upgrades(Installed("0.33.5.0", "2.4.3.0")), "UMM 0.33.5 from AMM 0.3.0 and 0.3.1 needs an update");
        check(!payload.Upgrades(Installed("0.34.2.0", "2.4.3.0")), "The bundled versions need no update");
        check(!payload.Upgrades(Installed("0.35.0.0", "2.4.4.0")), "A newer UMM and Harmony are never downgraded by the prompt");
        check(payload.Upgrades(Installed("0.34.2.0", "2.3.6.0")), "UMM 0.34.2 with an older Harmony swapped in needs an update");
        check(payload.Upgrades(Installed("0.34.2.0", null)), "A missing Harmony needs an update");
        check(payload.Upgrades(Installed("unreadable", "2.4.3.0")), "An unreadable UnityModManager.dll needs an update");
        check(!payload.Upgrades(Installed(null, null, installed: false)), "A game without UMM gets the install action instead");
        check(!new BundledPayload(new(0, 34, 2, 0), null).Upgrades(Installed("0.32.5.0", "2.3.6.0")),
            "No update is offered when the app's own payload is incomplete");
    }

    internal static BundledPayload Bundled()
    {
        var directory = DoorstopInstallationChecks.PayloadDirectory();
        Version? Read(string name) => ModuleDefMD.Load(File.ReadAllBytes(Path.Combine(directory, name))).Assembly?.Version;
        return new BundledPayload(Read("UnityModManager.dll"), Read("0Harmony.dll"),
            File.ReadAllText(Path.Combine(directory, "Doorstop", "VERSION")).Trim());
    }

    internal static string FakeHarmony(string root, string name, Version version, bool arm64 = true)
    {
        var directory = Path.Combine(root, name);
        Directory.CreateDirectory(directory);
        var module = new ModuleDefUser("0Harmony.dll") { Kind = ModuleKind.Dll };
        new AssemblyDefUser("0Harmony", version).Modules.Add(module);
        var baseType = module.CorLibTypes.Object.TypeDefOrRef;
        module.Types.Add(new TypeDefUser("MonoMod.Core.Platforms.Systems", "MacOSSystem", baseType));
        if (arm64)
            module.Types.Add(new TypeDefUser("MonoMod.Core.Platforms.Architectures", "Arm64Arch", baseType));
        var path = Path.Combine(directory, "0Harmony.dll");
        module.Write(path);
        return path;
    }
}
