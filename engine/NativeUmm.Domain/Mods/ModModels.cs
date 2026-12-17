namespace NativeUmm.Domain.Mods;

public sealed record ModRequirement(string Id, string? Version, string State);

public sealed record ModInfo(
    string Id,
    string DisplayName,
    string Version,
    string? ManagerVersion,
    string? HomePage,
    string Status,
    string Path,
    bool Installed,
    bool Enabled,
    IReadOnlyList<ModRequirement> Requirements);

public sealed record ModInspection(
    string Id,
    string DisplayName,
    string Version,
    bool AlreadyInstalled);

/// <summary>
/// A mod folder that UMM's own macOS installer put inside the app bundle
/// (ADanceOfFireAndIce.app/Mods) instead of the game folder's Mods.
/// </summary>
/// <param name="Folder">The folder's name inside the bundle's Mods.</param>
/// <param name="AlreadyInstalled">The game folder's Mods already holds this mod, by folder name or Id.</param>
public sealed record AppBundleMod(
    string Folder,
    string Id,
    string DisplayName,
    string Version,
    bool AlreadyInstalled);

/// <param name="Moved">Mods moved into the game folder's Mods.</param>
/// <param name="Kept">Copies left out because the game folder already had the mod; kept in removed-mods.</param>
public sealed record AppModsMove(int Moved, int Kept);
