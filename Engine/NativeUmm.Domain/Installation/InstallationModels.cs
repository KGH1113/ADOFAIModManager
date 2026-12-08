namespace NativeUmm.Domain.Installation;

public enum InjectionMethod
{
    None,
    Assembly,
    Doorstop,
    Both
}

public static class InjectionMethodFormat
{
    public const string None = "none";
    public const string Assembly = "assembly";
    public const string Doorstop = "doorstop";
    public const string Both = "both";

    public static string ToProtocol(this InjectionMethod method) => method switch
    {
        InjectionMethod.Assembly => Assembly,
        InjectionMethod.Doorstop => Doorstop,
        InjectionMethod.Both => Both,
        _ => None
    };
}

public sealed class InstallStatus
{
    public bool HookInstalled { get; set; }
    public bool ManagerInstalled { get; set; }
    public InjectionMethod Injection { get; set; }
    public string? ManagerVersion { get; set; }
    public string? HarmonyVersion { get; set; }
    public bool HasOriginalBackup { get; set; }
    public string OriginalBackupPath { get; set; } = "";
    public string? Warning { get; set; }
}

public sealed record Payload(IReadOnlyDictionary<string, string> Files, bool IsBundled = false);

/// Assembly versions of the UMM payload bundled with the app.
public sealed record BundledPayload(Version? Manager, Version? Harmony)
{
    /// True when installing this payload would upgrade the game's UnityModManager or its
    /// Harmony, or replace either one that is missing or unreadable. Mods built for a newer
    /// UMM need its Harmony, so an older Harmony alone also counts.
    public bool Upgrades(InstallStatus installed) =>
        installed.ManagerInstalled && Manager is not null && Harmony is not null &&
        (IsOlder(installed.ManagerVersion, Manager) || IsOlder(installed.HarmonyVersion, Harmony));

    private static bool IsOlder(string? installed, Version bundled) =>
        !Version.TryParse(installed, out var version) || version < bundled;
}

public enum InsertPlace
{
    Before,
    After
}

public sealed record EntryPointInfo(string AssemblyName, string TypeName, string MethodName, InsertPlace Place)
{
    public string ToConfigString()
    {
        var method = MethodName switch
        {
            ".cctor" => "cctor",
            ".ctor" => "ctor",
            _ => MethodName
        };
        return $"[{AssemblyName}]{TypeName}.{method}:{Place}";
    }
}

public static class UmmSpecification
{
    public const string OfficialPayloadUrl = "https://adof.ai/umm";

    public static readonly EntryPointInfo EntryPoint = new(
        "UnityEngine.CoreModule.dll", "UnityEngine.MonoBehaviour", ".cctor", InsertPlace.Before);

    public static readonly EntryPointInfo StartingPoint = new(
        "Assembly-CSharp.dll", "ADOStartup", "Startup", InsertPlace.Before);

    public static readonly EntryPointInfo UIStartingPoint = new(
        "Assembly-CSharp.dll", "ADOStartup", "Startup", InsertPlace.After);

    public static readonly IReadOnlyList<string> PayloadFiles =
    [
        "UnityModManager.dll",
        "UnityModManager.xml",
        "0Harmony.dll",
        "dnlib.dll",
        "System.Xml.dll"
    ];
}
