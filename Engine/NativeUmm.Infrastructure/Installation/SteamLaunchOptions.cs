using System.Diagnostics;
using System.Globalization;
using System.Text;
using NativeUmm.Domain.Games;
using NativeUmm.Domain.Installation;

namespace NativeUmm.Infrastructure.Installation;

/// <summary>
/// Reads and writes ADOFAI's Steam launch option, which macOS and Linux need for UnityDoorstop:
/// <c>"&lt;game&gt;/run.sh" %command%</c> for the native game, or a WINEDLLOVERRIDES entry under Proton.
/// Steam keeps the option in userdata/&lt;account&gt;/config/localconfig.vdf and overwrites that file when it
/// exits, so the file is only written while Steam is closed.
/// </summary>
internal static class SteamLaunchOptions
{
    private const string AppId = "977950";
    private const string Command = "%command%";
    internal const string ProtonOverride = "WINEDLLOVERRIDES=\"winhttp=n,b\"";
    internal static readonly string[] AppPath = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps", AppId];

    public static bool SteamIsRunning()
    {
        var name = OperatingSystem.IsMacOS() ? "steam_osx" : "steam";
        try
        {
            var processes = Process.GetProcessesByName(name);
            foreach (var process in processes)
                process.Dispose();
            return processes.Length > 0;
        }
        catch (Exception ex) when (ex is InvalidOperationException or PlatformNotSupportedException or System.ComponentModel.Win32Exception)
        {
            return false;
        }
    }

    /// <param name="unixHost">Overrides the host OS check, so checks can test either platform.</param>
    public static LaunchStatus Read(GameInstallation layout, IReadOnlyList<string>? steamClientRoots, string? accountId,
        Func<bool> steamRunning, bool? unixHost = null)
    {
        var running = steamRunning();
        var client = FindClient(layout, steamClientRoots);
        var steamFound = client is not null;
        if (!(unixHost ?? !OperatingSystem.IsWindows()))
            return new(false, false, LaunchOptionState.NotRequired, steamFound, running, [], null, false, null, null, null);

        var proton = DoorstopProbe.RuntimeOf(layout) == GameRuntime.Windows;
        var fallback = Compose("", layout, proton);
        if (client is null)
            return new(true, proton, LaunchOptionState.Unknown, false, running, [], null, false, null, fallback,
                LaunchOptionReason.SteamNotFound);

        var accounts = Accounts(client);
        var selected = accountId is not null && accounts.Any(a => a.Id == accountId && HasConfig(client, a.Id))
            ? accountId
            : AutoAccount(accounts, client);
        if (selected is null)
        {
            var ambiguous = accounts.Count(a => HasConfig(client, a.Id)) > 1;
            return new(true, proton, LaunchOptionState.Unknown, true, running, accounts, null, ambiguous, null, fallback,
                ambiguous ? LaunchOptionReason.AccountAmbiguous : LaunchOptionReason.AccountMissing);
        }

        var current = ReadCurrent(ConfigPath(client, selected));
        if (current is null)
            return new(true, proton, LaunchOptionState.Unknown, true, running, accounts, selected, false, null, fallback,
                LaunchOptionReason.ConfigUnreadable);

        var state = State(current, layout, proton);
        var option = state == LaunchOptionState.Set ? current : Compose(current, layout, proton);
        return new(true, proton, state, true, running, accounts, selected, false, current, option ?? fallback,
            option is null ? LaunchOptionReason.OptionConflict : null);
    }

    /// <summary>
    /// Writes <see cref="LaunchStatus.Option"/> for the selected account. Returns what happened instead of
    /// throwing when the person has to paste it themselves; throws only when Steam is running and
    /// <paramref name="requested"/> says the app expected it to be closed.
    /// </summary>
    public static LaunchOptionResult Write(GameInstallation layout, IReadOnlyList<string>? steamClientRoots, LaunchStatus status,
        bool requested, Func<bool> steamRunning, Action<string> track)
    {
        if (!status.Required)
            return new(LaunchOptionOutcome.NotRequired);
        if (status.State == LaunchOptionState.Set)
            return new(LaunchOptionOutcome.Set);
        if (status.Reason is not null || status.Option is null || status.SelectedAccount is null)
            return new(LaunchOptionOutcome.Manual, status.Reason ?? LaunchOptionReason.SteamNotFound);

        var client = FindClient(layout, steamClientRoots);
        if (client is null)
            return new(LaunchOptionOutcome.Manual, LaunchOptionReason.SteamNotFound);
        if (steamRunning())
        {
            if (requested)
                throw new InstallFailure(InstallFailureCode.SteamRunning,
                    "Steam is running, so it would overwrite the launch option when it quits.", client);
            return new(LaunchOptionOutcome.Skipped);
        }

        var path = ConfigPath(client, status.SelectedAccount);
        string text;
        byte[] raw;
        try
        {
            raw = File.ReadAllBytes(path);
            text = Decode(raw);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return new(LaunchOptionOutcome.Manual, LaunchOptionReason.ConfigUnreadable);
        }

        string edited;
        try
        {
            edited = VdfEditor.SetValue(text, AppPath, "LaunchOptions", status.Option);
        }
        catch (FormatException)
        {
            return new(LaunchOptionOutcome.Manual, LaunchOptionReason.ConfigUnreadable);
        }

        try
        {
            track(path);
            WriteAtomically(path, edited, HasBom(raw));
            var written = VdfEditor.GetValue(Decode(File.ReadAllBytes(path)), AppPath, "LaunchOptions");
            return written == status.Option
                ? new(LaunchOptionOutcome.Set)
                : new(LaunchOptionOutcome.Manual, LaunchOptionReason.ConfigUnwritable);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or FormatException)
        {
            return new(LaunchOptionOutcome.Manual, LaunchOptionReason.ConfigUnwritable);
        }
    }

    /// The Steam client whose library holds this game. A copy outside a registered library has none.
    internal static string? FindClient(GameInstallation layout, IReadOnlyList<string>? steamClientRoots)
    {
        try
        {
            var library = SteamLaunchProbe.GameLibrary(layout.GameRoot);
            if (library is null)
                return null;
            var clients = (steamClientRoots ?? SteamLaunchProbe.DiscoverClientRoots())
                .Where(Directory.Exists)
                .Select(SteamLaunchProbe.CanonicalPath)
                .Distinct(SteamLaunchProbe.PathComparer)
                .Where(client => SteamLaunchProbe.OwnsLibrary(client, library))
                .ToArray();
            return clients.Length == 1 ? clients[0] : null;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException or NotSupportedException)
        {
            return null;
        }
    }

    internal static List<SteamAccount> Accounts(string client)
    {
        var accounts = new List<SteamAccount>();
        var users = SteamLaunchProbe.ReadVdf(Path.Combine(client, "config", "loginusers.vdf"))?.Object("users");
        foreach (var (key, user) in users?.Entries ?? [])
        {
            if (!ulong.TryParse(key, NumberStyles.None, CultureInfo.InvariantCulture, out var steamId))
                continue;
            // loginusers keys are SteamID64s; userdata folders use the low 32-bit account ID.
            var id = unchecked((uint)steamId);
            if (id == 0)
                continue;
            var account = id.ToString(CultureInfo.InvariantCulture);
            accounts.Add(new(account, user.Text("AccountName"), user.Text("PersonaName"),
                user.Text("MostRecent") == "1", HasGame(client, account)));
        }

        var userdata = Path.Combine(client, "userdata");
        if (Directory.Exists(userdata))
        {
            foreach (var directory in Directory.EnumerateDirectories(userdata))
            {
                var name = Path.GetFileName(directory);
                if (!uint.TryParse(name, NumberStyles.None, CultureInfo.InvariantCulture, out var id) || id == 0 ||
                    accounts.Any(a => a.Id == name))
                    continue;
                accounts.Add(new(name, null, null, false, HasGame(client, name)));
            }
        }
        return accounts;
    }

    /// <summary>
    /// The account Steam will launch the game with: the only one with a config, else the one marked
    /// as signed in most recently, else the only one that has played ADOFAI. Null when it is a guess.
    /// </summary>
    internal static string? AutoAccount(IReadOnlyList<SteamAccount> accounts, string client)
    {
        var configured = accounts.Where(a => HasConfig(client, a.Id)).ToArray();
        if (configured.Length == 1)
            return configured[0].Id;
        var recent = configured.Where(a => a.MostRecent).ToArray();
        if (recent.Length == 1)
            return recent[0].Id;
        var played = configured.Where(a => a.HasGame).ToArray();
        return played.Length == 1 ? played[0].Id : null;
    }

    internal static string ConfigPath(string client, string account) =>
        Path.Combine(client, "userdata", account, "config", "localconfig.vdf");

    private static bool HasConfig(string client, string account) => File.Exists(ConfigPath(client, account));

    private static bool HasGame(string client, string account)
    {
        var path = ConfigPath(client, account);
        try
        {
            var current = SteamLaunchProbe.ReadVdf(path)?.Object("UserLocalConfigStore");
            foreach (var part in AppPath.Skip(1))
                current = current?.Object(part);
            return current is not null;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return false;
        }
    }

    /// The current option, "" when none is set, or null when the file cannot be read.
    internal static string? ReadCurrent(string path)
    {
        try
        {
            return File.Exists(path) ? VdfEditor.GetValue(Decode(File.ReadAllBytes(path)), AppPath, "LaunchOptions") ?? "" : null;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or FormatException)
        {
            return null;
        }
    }

    internal static string State(string current, GameInstallation layout, bool proton)
    {
        if (!SteamLaunchProbe.TryShellWords(current.Trim(), out var words))
            return LaunchOptionState.Unknown;
        var command = words.FindIndex(w => w.Text == Command);
        if (command < 0)
            return LaunchOptionState.Missing;

        if (proton)
        {
            return words.Take(command).Any(w => w.Text.StartsWith("WINEDLLOVERRIDES=", StringComparison.Ordinal) &&
                                                OverridesWinhttp(w.Text["WINEDLLOVERRIDES=".Length..]))
                ? LaunchOptionState.Set
                : LaunchOptionState.Missing;
        }

        var script = RunScript(layout);
        for (var i = 0; i < command; i++)
        {
            if (words[i].Dynamic || !IsPath(words[i].Text) || !SamePath(Path.GetFullPath(words[i].Text, layout.GameRoot), script))
                continue;
            // Doorstop options between the script and the game override run.sh's own settings.
            return words.Skip(i + 1).Take(command - i - 1).Any(w => w.Text.StartsWith("--doorstop", StringComparison.Ordinal))
                ? LaunchOptionState.Missing
                : LaunchOptionState.Set;
        }
        return LaunchOptionState.Missing;
    }

    /// <summary>
    /// <paramref name="current"/> with UnityDoorstop added and everything else kept. Null when another
    /// loader script or override is already there, which only the person can sort out.
    /// </summary>
    internal static string? Compose(string current, GameInstallation layout, bool proton)
    {
        var trimmed = current.Trim();
        if (!SteamLaunchProbe.TryShellWords(trimmed, out var words))
            return null;
        var hasCommand = words.Any(w => w.Text == Command);

        if (proton)
        {
            if (words.Any(w => w.Text.StartsWith("WINEDLLOVERRIDES=", StringComparison.Ordinal)))
                return null;
            if (trimmed.Length == 0)
                return ProtonOverride + " " + Command;
            return hasCommand ? ProtonOverride + " " + trimmed : ProtonOverride + " " + Command + " " + trimmed;
        }

        if (words.Any(w => !w.Text.StartsWith('-') && Path.GetFileName(w.Text) is "run.sh" or "run_bepinex.sh"))
            return null;
        var script = ShellQuote(RunScript(layout));
        if (trimmed.Length == 0)
            return script + " " + Command;
        if (!hasCommand)
            return script + " " + Command + " " + trimmed;
        var at = trimmed.IndexOf(Command, StringComparison.Ordinal);
        return trimmed.Insert(at, script + " ");
    }

    internal static string RunScript(GameInstallation layout) => Path.GetFullPath(Path.Combine(layout.GameRoot, "run.sh"));

    private static bool IsPath(string word) => word.Contains('/') || word.Contains('\\');

    private static bool SamePath(string left, string right)
    {
        try
        {
            return SteamLaunchProbe.SamePath(left, right);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException or NotSupportedException)
        {
            return string.Equals(left, right, StringComparison.Ordinal);
        }
    }

    private static bool OverridesWinhttp(string value) =>
        value.Split(';').Any(part =>
        {
            var eq = part.IndexOf('=');
            if (eq < 0)
                return false;
            var names = part[..eq].Split(',').Select(n => n.Trim());
            var mode = part[(eq + 1)..].Trim();
            return names.Contains("winhttp", StringComparer.OrdinalIgnoreCase) && mode.StartsWith('n');
        });

    /// Double quotes for a POSIX shell, escaping the characters that stay special inside them.
    internal static string ShellQuote(string value)
    {
        var text = new StringBuilder("\"");
        foreach (var character in value)
        {
            if (character is '"' or '\\' or '$' or '`')
                text.Append('\\');
            text.Append(character);
        }
        return text.Append('"').ToString();
    }

    private static bool HasBom(byte[] raw) => raw.Length >= 3 && raw[0] == 0xEF && raw[1] == 0xBB && raw[2] == 0xBF;

    private static string Decode(byte[] raw) =>
        HasBom(raw) ? Encoding.UTF8.GetString(raw, 3, raw.Length - 3) : Encoding.UTF8.GetString(raw);

    private static void WriteAtomically(string path, string text, bool bom)
    {
        var temp = path + ".amm_tmp_" + Environment.ProcessId.ToString(CultureInfo.InvariantCulture);
        try
        {
            File.WriteAllText(temp, text, new UTF8Encoding(bom));
            InstallJournal.ClearReadOnly(path);
            File.Move(temp, path, overwrite: true);
        }
        finally
        {
            try { File.Delete(temp); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
        }
    }
}
