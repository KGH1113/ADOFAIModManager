namespace NativeUmm.Domain.Installation;

/// Whether Steam starts ADOFAI through UnityDoorstop. Only macOS and Linux (including Proton) need a launch option.
public static class LaunchOptionState
{
    public const string NotRequired = "notRequired";
    public const string Set = "set";
    public const string Missing = "missing";
    public const string Unknown = "unknown";
}

/// Why AMM cannot write the launch option itself, so the person has to paste it in Steam.
public static class LaunchOptionReason
{
    public const string SteamNotFound = "steam_not_found";
    public const string AccountAmbiguous = "steam_account_ambiguous";
    public const string AccountMissing = "steam_account_missing";
    public const string ConfigUnreadable = "steam_config_unreadable";
    public const string ConfigUnwritable = "steam_config_unwritable";
    public const string OptionConflict = "steam_option_conflict";
}

/// What an install or a launch option request did about Steam's launch option.
public static class LaunchOptionOutcome
{
    public const string Set = "set";
    public const string Manual = "manual";
    public const string NotRequired = "notRequired";

    /// Steam was running and the request did not ask for the option, so it was left for later.
    public const string Skipped = "skipped";
}

/// A Steam account on this computer. <see cref="Id"/> is the 32-bit account ID used for userdata folders.
/// <param name="Avatar">The profile picture Steam cached for the account, as a data URI, or null.</param>
public sealed record SteamAccount(string Id, string? AccountName, string? PersonaName, bool MostRecent, bool HasGame,
    string? Avatar = null);

public sealed record LaunchStatus(
    bool Required,
    bool Proton,
    string State,
    bool SteamFound,
    bool SteamRunning,
    IReadOnlyList<SteamAccount> Accounts,
    string? SelectedAccount,
    bool AccountAmbiguous,
    string? Current,
    string? Option,
    string? Reason);

public sealed record LaunchOptionResult(string Outcome, string? Reason = null);

/// <param name="LaunchOptionRequested">The app quit Steam to write the option, so a running Steam is an error.</param>
/// <param name="SkipLaunchOption">Install without touching Steam's launch option; the person pastes it themselves.</param>
public sealed record InstallOptions(bool LaunchOptionRequested = false, string? AccountId = null, bool SkipLaunchOption = false);

/// <param name="GameFilesRestored">False when the patched game assembly could only be unhooked, not restored from its original copy.</param>
/// <param name="AssemblyPatchKept">An earlier assembly patch still starts UMM because Steam's launch option is not in place yet.</param>
public sealed record InstallResult(LaunchOptionResult LaunchOption, bool GameFilesRestored, bool AssemblyPatchKept = false);
