using NativeUmm.Domain.Games;

namespace NativeUmm.Infrastructure.Installation;

/// <summary>
/// Where ADOFAI writes Player.log for this copy of the game. On Linux that depends on how Steam
/// runs it: the native game writes under the home folder Steam gives it, which is the Flatpak
/// sandbox's own home for Flatpak Steam, and Proton writes inside the game's Wine prefix.
/// </summary>
public static class GameLogLocator
{
    private const string AppId = "977950";
    // Built with the OS separator so the engine checks can run this on every OS.
    private static readonly string FlatpakHome =
        Path.DirectorySeparatorChar + Path.Combine(".var", "app", "com.valvesoftware.Steam");
    private static readonly string[] Company = ["7th Beat Games", "A Dance of Fire and Ice", "Player.log"];

    public static string PlayerLog(GameInstallation layout, IReadOnlyList<string>? steamClientRoots = null)
    {
        var home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        if (OperatingSystem.IsMacOS())
            return Path.Combine([home, "Library", "Logs", .. Company]);
        if (OperatingSystem.IsWindows())
            return Path.Combine([home, "AppData", "LocalLow", .. Company]);
        return LinuxPlayerLog(layout, home, steamClientRoots);
    }

    internal static string LinuxPlayerLog(GameInstallation layout, string home, IReadOnlyList<string>? steamClientRoots)
    {
        try
        {
            if (DoorstopProbe.RuntimeOf(layout) == GameRuntime.Windows &&
                SteamLaunchProbe.GameLibrary(layout.GameRoot) is { } library)
                return Path.Combine([library, "steamapps", "compatdata", AppId, "pfx", "drive_c", "users", "steamuser",
                    "AppData", "LocalLow", .. Company]);

            // A Flatpak library can sit outside the sandbox, so the Steam that owns it decides.
            var owner = SteamLaunchOptions.FindClient(layout, steamClientRoots) ?? layout.GameRoot;
            var at = owner.IndexOf(FlatpakHome + Path.DirectorySeparatorChar, StringComparison.Ordinal);
            if (at < 0 && owner.EndsWith(FlatpakHome, StringComparison.Ordinal))
                at = owner.Length - FlatpakHome.Length;
            if (at >= 0)
                return Path.Combine([owner[..(at + FlatpakHome.Length)], ".config", "unity3d", .. Company]);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException or NotSupportedException)
        {
            // The usual location below still names the right file for a native Steam.
        }
        return Path.Combine([home, ".config", "unity3d", .. Company]);
    }
}
