namespace NativeUmm.Infrastructure.Installation;

/// What the protocol layer needs to know about UnityDoorstop and Steam outside an install.
public static class LaunchEnvironment
{
    /// The UnityDoorstop version bundled in <paramref name="payloadDir"/>, or null without one.
    public static string? BundledDoorstopVersion(string? payloadDir) => DoorstopFiles.BundledVersion(payloadDir);

    public static bool SteamIsRunning() => SteamLaunchOptions.SteamIsRunning();
}
