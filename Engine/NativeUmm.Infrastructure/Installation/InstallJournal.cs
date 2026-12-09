using NativeUmm.Application.Abstractions;

namespace NativeUmm.Infrastructure.Installation;

/// Remembers each game file an install is about to change so a failed install
/// can put the game back the way it was.
internal sealed class InstallJournal(IOperationLog log, Func<string, string?> backup)
{
    private readonly List<(string Path, string? Backup)> changes = [];

    /// Call before changing <paramref name="path"/>. Copies the current file aside when it exists.
    public void Track(string path)
    {
        if (changes.Any(change => change.Path == path))
            return;
        changes.Add((path, File.Exists(path) ? backup(path) : null));
    }

    /// Null when nothing was changed yet, otherwise whether every file came back.
    public bool? Rollback()
    {
        if (changes.Count == 0)
            return null;

        var restored = true;
        for (var i = changes.Count - 1; i >= 0; i--)
        {
            var (path, copy) = changes[i];
            try
            {
                if (copy is not null)
                {
                    ClearReadOnly(path);
                    File.Copy(copy, path, overwrite: true);
                }
                else if (File.Exists(path))
                {
                    ClearReadOnly(path);
                    File.Delete(path);
                }
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                restored = false;
                log.Warn($"Could not restore {path}: {ex.Message}");
            }
        }

        log.Info(restored ? "Restored the files changed before the failure." : "Some changed files could not be restored.");
        return restored;
    }

    /// A read-only attribute left by another tool would otherwise make the copy fail.
    public static void ClearReadOnly(string path)
    {
        if (!File.Exists(path))
            return;
        var attributes = File.GetAttributes(path);
        if (attributes.HasFlag(FileAttributes.ReadOnly))
            File.SetAttributes(path, attributes & ~FileAttributes.ReadOnly);
    }
}
