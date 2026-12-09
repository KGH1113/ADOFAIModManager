using NativeUmm.Application.Abstractions;
using NativeUmm.Domain.Games;
using NativeUmm.Domain.Installation;

namespace NativeUmm.Infrastructure.Installation;

public sealed class DnlibUmmInstaller(IOperationLog log, IAppDataPaths appData) : IUmmInstaller
{
    private readonly IReadOnlyList<string>? steamClientRoots;
    private readonly Func<bool>? steamRunning;
    private readonly bool? unixHost;

    internal DnlibUmmInstaller(IOperationLog log, IAppDataPaths appData, IReadOnlyList<string> steamClientRoots,
        Func<bool>? steamRunning = null, bool? unixHost = null)
        : this(log, appData)
    {
        this.steamClientRoots = steamClientRoots;
        this.steamRunning = steamRunning;
        this.unixHost = unixHost;
    }

    private Installer For(GameInstallation installation) =>
        new(installation, log, appData, steamClientRoots, steamRunning, unixHost);

    public InstallStatus ReadStatus(GameInstallation installation) => For(installation).ReadStatus();

    public Task<InstallResult> InstallAsync(GameInstallation installation, string? payloadDirectory, bool forcePayload,
        InstallOptions? options = null) =>
        For(installation).InstallAsync(payloadDirectory, forcePayload, options ?? new InstallOptions());

    public LaunchStatus ReadLaunch(GameInstallation installation, string? accountId) =>
        For(installation).ReadLaunch(accountId);

    public LaunchOptionResult SetLaunchOption(GameInstallation installation, string? accountId) =>
        For(installation).SetLaunchOption(accountId);

    public void RemoveHook(GameInstallation installation) => For(installation).RemoveHook();

    public void RestoreOriginal(GameInstallation installation) => For(installation).RestoreOriginal();
}
