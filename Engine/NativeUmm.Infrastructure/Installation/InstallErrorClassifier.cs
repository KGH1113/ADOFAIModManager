using System.Runtime.Versioning;
using Microsoft.Win32;
using NativeUmm.Domain.Games;
using NativeUmm.Domain.Installation;

namespace NativeUmm.Infrastructure.Installation;

/// Turns the exception an install step threw into an <see cref="InstallFailure"/> the app can explain.
internal static class InstallErrorClassifier
{
    public static InstallFailure Classify(Exception error, GameInstallation layout, string? path)
    {
        if (error is InstallFailure failure)
            return failure;

        var target = path ?? layout.ManagerPath;
        if (error is DirectoryNotFoundException or FileNotFoundException)
        {
            // The whole game moved or Steam is reinstalling it; a single missing game
            // file is damage that Steam's file check repairs.
            var code = !Directory.Exists(layout.GameRoot) || !Directory.Exists(layout.ManagedPath)
                ? InstallFailureCode.GameNotFound
                : InstallFailureCode.GameFilesInvalid;
            return new InstallFailure(code, error.Message, target, error);
        }

        if (error is UnauthorizedAccessException || (error is IOException access && IsAccessDenied(access)))
            return new InstallFailure(AccessCode(target, layout), error.Message, target, error);

        if (error is IOException io)
        {
            if (IsFileInUse(io.HResult))
                return new InstallFailure(InstallFailureCode.FileInUse, error.Message, target, error);
            if (IsDiskFull(io.HResult))
                return DiskFull(target, requiredBytes: null, error);
            // dnlib reports a truncated or corrupt assembly as DataReaderException, an IOException.
            if (error is dnlib.IO.DataReaderException)
                return new InstallFailure(InstallFailureCode.GameFilesInvalid, error.Message, target, error);
            return new InstallFailure(InstallFailureCode.Unknown, error.Message, target, error);
        }

        // dnlib reports an unreadable game assembly with its own exception types.
        if (PathsEqual(target, layout.EntryAssemblyPath) || error is BadImageFormatException)
            return new InstallFailure(InstallFailureCode.GameFilesInvalid, error.Message, target, error);

        return new InstallFailure(InstallFailureCode.Unknown, error.Message, target, error);
    }

    public static InstallFailure DiskFull(string path, long? requiredBytes, Exception? error = null)
    {
        var drive = FindDrive(path);
        return new InstallFailure(InstallFailureCode.DiskFull, error?.Message ?? "Not enough free space.", path, error)
        {
            Drive = drive?.Name,
            FreeBytes = drive is null ? null : SafeFreeBytes(drive),
            RequiredBytes = requiredBytes
        };
    }

    /// Free space on the drive that holds <paramref name="path"/>, or null when unknown.
    public static long? FreeBytes(string path)
    {
        var drive = FindDrive(path);
        return drive is null ? null : SafeFreeBytes(drive);
    }

    internal static string AccessCode(string path, GameInstallation layout) =>
        AccessCode(path, layout.AppPath,
            OperatingSystem.IsWindows(), OperatingSystem.IsMacOS(),
            OperatingSystem.IsWindows() && ControlledFolderAccess.MayBlock(path));

    /// Separate from the host checks so every platform's rule can be tested anywhere.
    internal static string AccessCode(string path, string appPath, bool windows, bool mac, bool controlledFolderAccess)
    {
        if (windows && controlledFolderAccess)
            return InstallFailureCode.ControlledFolderAccess;
        // macOS App Management stops other developers' apps from changing a signed app bundle.
        if (mac && appPath.EndsWith(".app", StringComparison.OrdinalIgnoreCase) && IsUnder(path, appPath))
            return InstallFailureCode.AppManagement;
        return InstallFailureCode.AccessDenied;
    }

    // Windows reports HRESULT_FROM_WIN32 codes; Unix reports the raw errno.
    private const int AccessDeniedHResult = unchecked((int)0x80070005);

    /// <summary>
    /// An IOException that means "access denied". .NET's Directory.Move on macOS and Linux reports
    /// a refused rename (EACCES, or EPERM from macOS App Management) as an IOException with the
    /// errno instead of an UnauthorizedAccessException.
    /// </summary>
    internal static bool IsAccessDenied(IOException error) =>
        error.HResult == AccessDeniedHResult || (!OperatingSystem.IsWindows() && error.HResult is 1 or 13);

    internal static bool IsFileInUse(int hresult) =>
        IsWin32(hresult, 32) || IsWin32(hresult, 33) || hresult is 16 or 26; // sharing/lock violation, EBUSY, ETXTBSY

    internal static bool IsDiskFull(int hresult) =>
        IsWin32(hresult, 112) || IsWin32(hresult, 39) || hresult == 28; // ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL, ENOSPC

    private static bool IsWin32(int hresult, int code) => hresult == unchecked((int)0x80070000) + code;

    private static DriveInfo? FindDrive(string path)
    {
        try
        {
            var full = Path.GetFullPath(path);
            return DriveInfo.GetDrives()
                .Where(drive => drive.IsReady && IsUnder(full, drive.RootDirectory.FullName))
                .OrderByDescending(drive => drive.RootDirectory.FullName.Length)
                .FirstOrDefault();
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException)
        {
            return null;
        }
    }

    private static long? SafeFreeBytes(DriveInfo drive)
    {
        try { return drive.AvailableFreeSpace; }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { return null; }
    }

    internal static bool IsUnder(string path, string folder)
    {
        var comparison = OperatingSystem.IsLinux() ? StringComparison.Ordinal : StringComparison.OrdinalIgnoreCase;
        var root = Path.TrimEndingDirectorySeparator(folder);
        var full = Path.TrimEndingDirectorySeparator(path);
        // A drive root such as "/" or "C:\" keeps its separator after trimming.
        var rootKeepsSeparator = root.Length > 0 && (root[^1] == '/' || root[^1] == '\\');
        return full.Equals(root, comparison) ||
               full.StartsWith(root + Path.DirectorySeparatorChar, comparison) ||
               full.StartsWith(root + Path.AltDirectorySeparatorChar, comparison) ||
               (rootKeepsSeparator && full.StartsWith(root, comparison));
    }

    private static bool PathsEqual(string left, string right) =>
        string.Equals(Path.GetFullPath(left), Path.GetFullPath(right),
            OperatingSystem.IsLinux() ? StringComparison.Ordinal : StringComparison.OrdinalIgnoreCase);
}

/// Windows Security's ransomware protection. Off by default, and by default it only
/// guards the user's Documents, Pictures, Music, Videos, Favorites and Desktop folders.
[SupportedOSPlatform("windows")]
internal static class ControlledFolderAccess
{
    private const string Settings = @"SOFTWARE\Microsoft\Windows Defender\Windows Defender Exploit Guard\Controlled Folder Access";
    private const string Policy = @"SOFTWARE\Policies\Microsoft\Windows Defender\Windows Defender Exploit Guard\Controlled Folder Access";

    /// True when it is on (or its state cannot be read) and <paramref name="path"/> is in a protected folder.
    public static bool MayBlock(string path)
    {
        var state = ReadState();
        // 1 blocks, 2 only audits; 0, 3 and 4 do not block writes to protected folders.
        if (state is not (1 or null))
            return false;
        return ProtectedFolders().Any(folder => InstallErrorClassifier.IsUnder(path, folder));
    }

    private static int? ReadState()
    {
        try
        {
            foreach (var key in new[] { Policy, Settings })
            {
                using var settings = Registry.LocalMachine.OpenSubKey(key);
                if (settings?.GetValue("EnableControlledFolderAccess") is int value)
                    return value;
            }
            return 0;
        }
        catch (Exception ex) when (ex is System.Security.SecurityException or UnauthorizedAccessException or IOException)
        {
            return null;
        }
    }

    private static IEnumerable<string> ProtectedFolders()
    {
        foreach (var folder in new[]
                 {
                     Environment.SpecialFolder.MyDocuments, Environment.SpecialFolder.MyPictures,
                     Environment.SpecialFolder.MyMusic, Environment.SpecialFolder.MyVideos,
                     Environment.SpecialFolder.Favorites, Environment.SpecialFolder.Desktop,
                     Environment.SpecialFolder.CommonDocuments, Environment.SpecialFolder.CommonPictures,
                     Environment.SpecialFolder.CommonMusic, Environment.SpecialFolder.CommonVideos
                 })
        {
            var path = Environment.GetFolderPath(folder);
            if (!string.IsNullOrEmpty(path))
                yield return path;
        }

        foreach (var key in new[] { Policy, Settings })
        {
            string[] names;
            try
            {
                using var folders = Registry.LocalMachine.OpenSubKey(key + @"\ProtectedFolders");
                names = folders?.GetValueNames() ?? [];
            }
            catch (Exception ex) when (ex is System.Security.SecurityException or UnauthorizedAccessException or IOException)
            {
                continue;
            }
            foreach (var name in names.Where(name => name.Length > 0))
                yield return Environment.ExpandEnvironmentVariables(name);
        }
    }
}
