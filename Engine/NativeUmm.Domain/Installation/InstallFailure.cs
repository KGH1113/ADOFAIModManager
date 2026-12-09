namespace NativeUmm.Domain.Installation;

/// Why an install or update stopped. The desktop app turns each code into
/// guidance. Keep in sync with frontend/src/models/installation/umm-update-failure.ts.
public static class InstallFailureCode
{
    public const string GameRunning = "game_running";
    public const string ControlledFolderAccess = "controlled_folder_access";
    public const string AccessDenied = "access_denied";
    public const string AppManagement = "app_management";
    public const string FileInUse = "file_in_use";
    public const string DiskFull = "disk_full";
    public const string GameNotFound = "game_not_found";
    public const string GameFilesInvalid = "game_files_invalid";
    public const string AppFilesMissing = "app_files_missing";
    public const string LaunchUnverified = "launch_unverified";

    /// Steam has to be closed while its launch option is written, or it overwrites it on exit.
    public const string SteamRunning = "steam_running";

    /// Another mod loader (such as BepInEx) already uses UnityDoorstop in this game folder.
    public const string LoaderConflict = "loader_conflict";
    public const string Unknown = "unknown";
}

public sealed class InstallFailure(string code, string message, string? path = null, Exception? inner = null)
    : Exception(message, inner)
{
    public string Code { get; } = code;

    /// The file or folder the install was working on.
    public string? Path { get; } = path;

    /// True when every change was put back, false when some could not be,
    /// null when the install had not changed anything yet.
    public bool? RolledBack { get; init; }

    public string? Drive { get; init; }
    public long? FreeBytes { get; init; }
    public long? RequiredBytes { get; init; }

    public InstallFailure WithRollback(bool? rolledBack) =>
        new(Code, Message, Path, InnerException)
        {
            RolledBack = rolledBack,
            Drive = Drive,
            FreeBytes = FreeBytes,
            RequiredBytes = RequiredBytes
        };
}
