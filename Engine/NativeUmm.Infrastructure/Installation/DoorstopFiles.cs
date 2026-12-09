using System.Buffers.Binary;
using System.Text;
using NativeUmm.Domain.Games;
using NativeUmm.Domain.Installation;

namespace NativeUmm.Infrastructure.Installation;

/// <summary>
/// The UnityDoorstop 4 files that make the game load UnityModManager without patching
/// UnityEngine.CoreModule.dll. They are bundled in the payload's Doorstop folder:
/// winhttp-x64.dll and winhttp-x86.dll (Windows and Proton), libdoorstop.dylib (macOS, universal),
/// libdoorstop.so (Linux x64), Doorstop's own run.sh, and VERSION.
/// All of them go in the game folder, outside the macOS app bundle, so its signature stays intact.
/// </summary>
internal static class DoorstopFiles
{
    public const string Folder = "Doorstop";
    private const string PlaceholderTarget = "target_assembly=\"Doorstop.dll\"";

    internal sealed record Planned(string Destination, byte[] Content, bool Executable);

    /// <summary>
    /// The bundled Doorstop folder: beside the requested payload, beside the payload the resolver
    /// found, or in the engine's own payload folder, as the UMM payload itself is searched.
    /// </summary>
    public static string? Locate(string? payloadDir, Payload? payload)
    {
        var candidates = new List<string?>();
        if (!string.IsNullOrWhiteSpace(payloadDir))
            candidates.Add(Path.Combine(payloadDir, Folder));
        if (payload is { IsBundled: true } && payload.Files.TryGetValue("UnityModManager.dll", out var manager))
            candidates.Add(Path.Combine(Path.GetDirectoryName(manager) ?? "", Folder));
        candidates.Add(Path.Combine(AppContext.BaseDirectory, "payload", Folder));
        return candidates.FirstOrDefault(path => path is not null && File.Exists(Path.Combine(path, "VERSION")));
    }

    /// The proxy DLLs AMM bundles, so a winhttp.dll AMM wrote earlier is not taken for another tool's.
    public static IReadOnlyList<byte[]> OwnProxies(string? bundle)
    {
        if (bundle is null)
            return [];
        return new[] { "winhttp-x64.dll", "winhttp-x86.dll" }
            .Select(name => Path.Combine(bundle, name))
            .Where(File.Exists)
            .Select(File.ReadAllBytes)
            .ToArray();
    }

    public static string? BundledVersion(string? payloadDir)
    {
        var bundle = Locate(payloadDir, null);
        if (bundle is null)
            return null;
        var path = Path.Combine(bundle, "VERSION");
        try
        {
            return File.Exists(path) ? File.ReadAllText(path).Trim() : null;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return null;
        }
    }

    public static string? InstalledVersion(GameInstallation layout)
    {
        var path = Path.Combine(layout.GameRoot, ".doorstop_version");
        try
        {
            return File.Exists(path) ? File.ReadAllText(path).Trim() : null;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return null;
        }
    }

    /// The files to write for this game's runtime. Throws <see cref="InstallFailure"/> when the bundle is incomplete.
    public static IReadOnlyList<Planned> Plan(GameInstallation layout, string? bundle)
    {
        if (bundle is null || !Directory.Exists(bundle))
            throw new InstallFailure(InstallFailureCode.AppFilesMissing, "The bundled UnityDoorstop files are missing.", bundle);

        var root = layout.GameRoot;
        var runtime = DoorstopProbe.RuntimeOf(layout);
        var target = Path.GetRelativePath(root, Path.Combine(layout.ManagerPath, "UnityModManager.dll"));
        var files = new List<Planned>();
        if (runtime == GameRuntime.Windows)
        {
            var library = Is32Bit(layout.AppPath) ? "winhttp-x86.dll" : "winhttp-x64.dll";
            files.Add(new(Path.Combine(root, "winhttp.dll"), Read(bundle, library), false));
            files.Add(new(Path.Combine(root, "doorstop_config.ini"), Encoding.UTF8.GetBytes(Ini(target.Replace('/', '\\'))), false));
        }
        else
        {
            var library = runtime == GameRuntime.Mac ? "libdoorstop.dylib" : "libdoorstop.so";
            files.Add(new(Path.Combine(root, library), Read(bundle, library), false));
            var core = Path.GetRelativePath(root, layout.EntryAssemblyPath).Replace('\\', '/');
            files.Add(new(Path.Combine(root, "run.sh"), Encoding.UTF8.GetBytes(Script(bundle, target.Replace('\\', '/'), core)), true));
        }
        files.Add(new(Path.Combine(root, ".doorstop_version"), Read(bundle, "VERSION"), false));
        return files;
    }

    /// <summary>
    /// Turns off UMM's Unix Doorstop without deleting run.sh: Steam keeps starting the game
    /// through it, and a missing script would stop the game from launching at all.
    /// </summary>
    public static string Disable(string script) =>
        string.Join('\n', script.Split('\n').Select(line =>
            line.StartsWith("enabled=", StringComparison.Ordinal) ? "enabled=\"0\"" : line));

    private static byte[] Read(string bundle, string name)
    {
        var path = Path.Combine(bundle, name);
        if (!File.Exists(path))
            throw new InstallFailure(InstallFailureCode.AppFilesMissing, $"Bundled UnityDoorstop file missing: {name}", path);
        return File.ReadAllBytes(path);
    }

    private const string ResolveTarget = "target_assembly=\"$(abs_path \"$target_assembly\")\"";

    private static string Script(string bundle, string target, string core)
    {
        var template = Encoding.UTF8.GetString(Read(bundle, "run.sh")).Replace("\r\n", "\n", StringComparison.Ordinal);
        var lines = template.Split('\n');
        var index = Array.FindIndex(lines, line => line.Trim() == PlaceholderTarget);
        if (index < 0)
            throw new InstallFailure(InstallFailureCode.AppFilesMissing, "The bundled run.sh has no target_assembly line.",
                Path.Combine(bundle, "run.sh"));
        lines[index] = "target_assembly=" + SteamLaunchOptions.ShellQuote(target);
        for (var i = 0; i < lines.Length; i++)
        {
            // Only the top-level setting; indented ones parse command-line overrides.
            if (lines[i].StartsWith("enabled=", StringComparison.Ordinal))
                lines[i] = "enabled=\"1\"";
        }

        // While an older AMM's assembly patch is still in the game it starts UMM itself, and
        // Doorstop would start it a second time. AMM removes that patch once this launch works.
        var resolve = Array.FindIndex(lines, line => line.Trim() == ResolveTarget);
        if (resolve >= 0)
        {
            var guard = new[]
            {
                "# Added by ADOFAI Mod Manager: an older assembly patch still starts UMM, so Doorstop stays off.",
                "if grep -q UnityModManagerStarter \"${BASEDIR}/\"" + SteamLaunchOptions.ShellQuote(core) + " 2>/dev/null; then enabled=\"0\"; fi",
            };
            lines = [.. lines[..resolve], .. guard, .. lines[resolve..]];
        }
        return string.Join('\n', lines);
    }

    private static string Ini(string target) => string.Join("\r\n",
        "# Written by ADOFAI Mod Manager. UnityDoorstop loads UnityModManager when the game starts.",
        "[General]",
        "enabled=true",
        "target_assembly=" + target,
        "redirect_output_log=false",
        "boot_config_override=",
        "ignore_disable_switch=false",
        "",
        "[UnityMono]",
        "dll_search_path_override=",
        "debug_enabled=false",
        "debug_address=127.0.0.1:10000",
        "debug_suspend=false",
        "");

    /// True for a 32-bit Windows executable; anything unreadable is treated as 64-bit, which ADOFAI ships.
    internal static bool Is32Bit(string exe)
    {
        try
        {
            using var file = File.OpenRead(exe);
            Span<byte> header = stackalloc byte[64];
            if (file.Read(header) != header.Length || header[0] != 'M' || header[1] != 'Z')
                return false;
            var offset = BinaryPrimitives.ReadInt32LittleEndian(header[0x3C..]);
            if (offset <= 0 || offset > file.Length - 6)
                return false;
            file.Position = offset;
            Span<byte> pe = stackalloc byte[6];
            if (file.Read(pe) != pe.Length || pe[0] != 'P' || pe[1] != 'E' || pe[2] != 0 || pe[3] != 0)
                return false;
            return BinaryPrimitives.ReadUInt16LittleEndian(pe[4..]) == 0x014c;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return false;
        }
    }
}
