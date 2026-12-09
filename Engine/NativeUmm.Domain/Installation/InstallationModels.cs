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

    /// UMM's UnityDoorstop files are in the game folder and enabled. On macOS and Linux they
    /// still need Steam's launch option to run.
    public bool DoorstopInstalled { get; set; }

    /// The UnityDoorstop version in the game folder, from its .doorstop_version file.
    public string? DoorstopVersion { get; set; }

    /// <summary>
    /// The old assembly patch still starts UMM on purpose, beside UMM's own Doorstop files that
    /// wait for Steam's launch option. Writing the option (or updating with it) removes the patch.
    /// </summary>
    public bool AssemblyPatchKept { get; set; }
    public string OriginalBackupPath { get; set; } = "";
    public string? Warning { get; set; }
}

public sealed record Payload(IReadOnlyDictionary<string, string> Files, bool IsBundled = false);

/// Versions of the UMM payload bundled with the app, and of its UnityDoorstop.
public sealed record BundledPayload(Version? Manager, Version? Harmony, string? Doorstop = null)
{
    /// <summary>
    /// True when installing this payload would upgrade the game's UnityModManager or its Harmony,
    /// replace either one that is missing or unreadable, or move it to UnityDoorstop. Mods built for
    /// a newer UMM need its Harmony, so an older Harmony alone also counts. An install that still
    /// patches the game assembly, or lacks the bundled Doorstop, also needs the update.
    /// </summary>
    public bool Upgrades(InstallStatus installed) =>
        installed.ManagerInstalled && Manager is not null && Harmony is not null &&
        (IsOlder(installed.ManagerVersion, Manager) || IsOlder(installed.HarmonyVersion, Harmony) ||
         NeedsDoorstop(installed));

    private bool NeedsDoorstop(InstallStatus installed) =>
        Doorstop is not null &&
        (installed.HookInstalled || !installed.DoorstopInstalled || installed.DoorstopVersion != Doorstop);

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
