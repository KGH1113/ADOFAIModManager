using dnlib.DotNet;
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
    }

    private static string FakeHarmony(string root, string name, Version version, bool arm64 = true)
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
