using System.Reflection;
using System.Security.Cryptography;
using System.Xml.Linq;
using dnlib.DotNet;
using dnlib.DotNet.Emit;
using DnMethodAttributes = dnlib.DotNet.MethodAttributes;
using DnMethodImplAttributes = dnlib.DotNet.MethodImplAttributes;
using DnTypeAttributes = dnlib.DotNet.TypeAttributes;
using NativeUmm.Application.Abstractions;
using NativeUmm.Domain.Games;
using NativeUmm.Domain.Installation;

namespace NativeUmm.Infrastructure.Installation;

internal sealed class Installer(
    GameInstallation layout,
    IOperationLog log,
    IAppDataPaths appData,
    IReadOnlyList<string>? steamClientRoots = null)
{
    public InstallStatus ReadStatus()
    {
        var entryAssemblyPath = layout.EntryAssemblyPath;
        var managerDll = Path.Combine(layout.ManagerPath, "UnityModManager.dll");
        var doorstop = DoorstopProbe.Inspect(layout, steamClientRoots);
        var warnings = new List<string>();
        if (doorstop.NeedsLaunchConfirmation)
            warnings.Add(DoorstopProbe.UnverifiedLaunchWarning);
        var status = new InstallStatus
        {
            ManagerInstalled = File.Exists(managerDll),
            HasOriginalBackup = File.Exists(layout.OriginalBackupPath),
            OriginalBackupPath = layout.OriginalBackupPath,
            Injection = doorstop.Active ? InjectionMethod.Doorstop : InjectionMethod.None
        };

        status.ManagerVersion = ReadAssemblyVersion(managerDll);
        status.HarmonyVersion = ReadAssemblyVersion(Path.Combine(layout.ManagerPath, "0Harmony.dll"));

        try
        {
            using var module = ModuleDefMD.Load(File.ReadAllBytes(entryAssemblyPath));
            status.HookInstalled = HasStarterHook(module);
            status.Injection = DescribeInjection(status.HookInstalled, doorstop.Active);
            if (!doorstop.Active && ValidateEntryPoint(module, createMissing: false) is null)
                warnings.Add("Target entry method missing; installer can create static constructor during install.");

            if (status.HasOriginalBackup && !OriginalBackupMatches(module, layout.OriginalBackupPath))
                warnings.Add("Original backup does not match current game assembly; install/repair will refresh it.");

            var configWarning = ReadConfigWarning();
            if (configWarning is not null)
                warnings.Add(configWarning);
        }
        catch (Exception ex)
        {
            status.HookInstalled = false;
            status.Injection = doorstop.Active ? InjectionMethod.Doorstop : InjectionMethod.None;
            warnings.Add($"Could not inspect hook: {ex.Message}");
        }

        status.Warning = warnings.Count == 0 ? null : string.Join(Environment.NewLine, warnings);
        return status;
    }

    /// Changes made by the install in progress, so a failure can undo them.
    private InstallJournal? journal;

    /// The file or folder the install is working on, reported when it fails.
    private string? currentPath;

    public async Task InstallAsync(string? payloadDir, bool forcePayload)
    {
        var doorstop = DoorstopProbe.Inspect(layout, steamClientRoots);
        if (doorstop.NeedsLaunchConfirmation)
            throw new InstallFailure(InstallFailureCode.LaunchUnverified, DoorstopProbe.UnverifiedLaunchWarning, layout.GameRoot);

        // Check what can be checked before the first file changes.
        if (!Directory.Exists(layout.GameRoot) || !Directory.Exists(layout.ManagedPath))
            throw new InstallFailure(InstallFailureCode.GameNotFound, $"Game files not found: {layout.ManagedPath}", layout.ManagedPath);
        if (!doorstop.Active && !File.Exists(layout.EntryAssemblyPath))
            throw new InstallFailure(InstallFailureCode.GameFilesInvalid, $"Game file missing: {layout.EntryAssemblyPath}", layout.EntryAssemblyPath);

        Payload payload;
        try
        {
            payload = await PayloadResolver.ResolveAsync(layout, payloadDir, forceDownload: forcePayload, log, appData);
        }
        catch (Exception error) when (error is not InstallFailure)
        {
            throw new InstallFailure(InstallFailureCode.AppFilesMissing, error.Message, payloadDir, error);
        }
        EnsureFreeSpace(payload);

        journal = new InstallJournal(log, BackupTimestamped);
        try
        {
            currentPath = layout.ManagerPath;
            Directory.CreateDirectory(layout.ManagerPath);
            currentPath = layout.ModsPath;
            Directory.CreateDirectory(layout.ModsPath);

            CopyPayload(payload, forcePayload);
            WriteGameConfig();
            if (doorstop.Active)
                log.Info("UnityDoorstop is already set to launch UnityModManager; left UnityEngine.CoreModule.dll unchanged.");
            else
                PatchEntryAssembly();
        }
        catch (Exception error)
        {
            var failure = InstallErrorClassifier.Classify(error, layout, currentPath);
            log.Fail($"Install stopped ({failure.Code}) at {failure.Path}: {failure.Message}");
            throw failure.WithRollback(journal.Rollback());
        }
        finally
        {
            journal = null;
            currentPath = null;
        }
        log.Info("Install / repair complete.");
    }

    /// Each replaced file is copied aside first, so the install needs room for both copies.
    private void EnsureFreeSpace(Payload payload)
    {
        long required = payload.Files.Values.Sum(source => new FileInfo(source).Length) * 2;
        if (File.Exists(layout.EntryAssemblyPath))
            required += new FileInfo(layout.EntryAssemblyPath).Length * 3;
        if (InstallErrorClassifier.FreeBytes(layout.ManagedPath) is { } free && free < required)
            throw InstallErrorClassifier.DiskFull(layout.ManagedPath, required);
    }

    /// Records <paramref name="path"/> before it changes so a failed install can restore it.
    private void Track(string path)
    {
        currentPath = path;
        if (journal is not null)
            journal.Track(path);
        else
            BackupTimestamped(path);
        InstallJournal.ClearReadOnly(path);
    }

    public void RemoveHook()
    {
        var removedDoorstop = RemoveOwnedDoorstop();
        var removedHook = RemoveAssemblyHook();
        if (!removedHook && !removedDoorstop)
            log.Warn("No hook found.");
    }

    private bool RemoveAssemblyHook()
    {
        if (!File.Exists(layout.EntryAssemblyPath))
            return false;

        using var module = ModuleDefMD.Load(File.ReadAllBytes(layout.EntryAssemblyPath));
        if (!RemoveStarterHook(module))
            return false;

        BackupTimestamped(layout.EntryAssemblyPath);
        WriteModuleAtomically(module, layout.EntryAssemblyPath);
        log.Info("Hook removed.");
        return true;
    }

    private bool RemoveOwnedDoorstop()
    {
        var inspection = DoorstopProbe.Inspect(layout, steamClientRoots);
        if (!inspection.OwnedByUmm)
            return false;

        var removed = false;
        foreach (var path in inspection.Files)
        {
            if (!File.Exists(path))
                continue;
            BackupTimestamped(path);
            File.Delete(path);
            log.Info($"Removed {Path.GetFileName(path)}");
            removed = true;
        }

        if (removed)
            log.Info("Removed UnityDoorstop files that launch UnityModManager.");
        return removed;
    }

    /// Null when the file is missing, "unreadable" when it is not a .NET assembly.
    private static string? ReadAssemblyVersion(string path)
    {
        if (!File.Exists(path))
            return null;
        try
        {
            using var module = ModuleDefMD.Load(File.ReadAllBytes(path));
            return module.Assembly?.Version?.ToString();
        }
        catch
        {
            return "unreadable";
        }
    }

    private static InjectionMethod DescribeInjection(bool assembly, bool doorstop) => (assembly, doorstop) switch
    {
        (true, true) => InjectionMethod.Both,
        (true, false) => InjectionMethod.Assembly,
        (false, true) => InjectionMethod.Doorstop,
        _ => InjectionMethod.None
    };

    public void RestoreOriginal()
    {
        if (!File.Exists(layout.OriginalBackupPath))
        {
            log.Warn("No .original_ backup exists.");
            return;
        }

        BackupTimestamped(layout.EntryAssemblyPath);
        File.Copy(layout.OriginalBackupPath, layout.EntryAssemblyPath, overwrite: true);
        log.Info("Original assembly restored.");
    }

    private void PatchEntryAssembly()
    {
        Track(layout.EntryAssemblyPath);

        using (var cleanModule = ModuleDefMD.Load(File.ReadAllBytes(layout.EntryAssemblyPath)))
        {
            var cleanModuleWasMutated = RemoveStarterHook(cleanModule);
            cleanModuleWasMutated |= RemoveMarker(cleanModule);
            RefreshOriginalBackup(cleanModule, cleanModuleWasMutated);
        }

        currentPath = layout.EntryAssemblyPath;
        using var module = ModuleDefMD.Load(File.ReadAllBytes(layout.EntryAssemblyPath));
        RemoveStarterHook(module);

        var method = ValidateEntryPoint(module, createMissing: true)
                     ?? throw new InstallFailure(InstallFailureCode.GameFilesInvalid,
                         "Could not create or find target entry method.", layout.EntryAssemblyPath);

        EnsureMarker(module);
        var starter = EnsureStarter(module);
        var start = starter.Methods.First(m => m.Name == "Start");
        var call = OpCodes.Call.ToInstruction(start);

        if (UmmSpecification.EntryPoint.Place == InsertPlace.Before)
            method.Body.Instructions.Insert(0, call);
        else
            method.Body.Instructions.Insert(Math.Max(0, method.Body.Instructions.Count - 1), call);

        WriteModuleAtomically(module, layout.EntryAssemblyPath);
    }

    private void RefreshOriginalBackup(ModuleDefMD cleanModule, bool cleanModuleWasMutated)
    {
        if (File.Exists(layout.OriginalBackupPath) && OriginalBackupMatches(cleanModule, layout.OriginalBackupPath))
            return;

        Track(layout.OriginalBackupPath);

        if (cleanModuleWasMutated)
            WriteModuleAtomically(cleanModule, layout.OriginalBackupPath);
        else
            File.Copy(layout.EntryAssemblyPath, layout.OriginalBackupPath, overwrite: true);

        log.Info("Refreshed UnityEngine.CoreModule.dll.original_");
    }

    private void CopyPayload(Payload payload, bool force)
    {
        foreach (var name in UmmSpecification.PayloadFiles)
        {
            if (name == "System.Xml.dll" && File.Exists(Path.Combine(layout.ManagedPath, name)))
                continue;

            if (!payload.Files.TryGetValue(name, out var source))
                throw new InstallFailure(InstallFailureCode.AppFilesMissing, $"Payload file missing: {name}", name);

            var dest = Path.Combine(layout.ManagerPath, name);
            var shouldCopy = force || payload.IsBundled || !File.Exists(dest) || !FilesEqual(source, dest);
            if (!shouldCopy)
                continue;

            Track(dest);
            File.Copy(source, dest, overwrite: true);
            log.Info($"Copied {name}");
        }
    }

    private static bool FilesEqual(string a, string b)
    {
        try
        {
            var infoA = new FileInfo(a);
            var infoB = new FileInfo(b);
            if (infoA.Length != infoB.Length)
                return false;
            using var streamA = File.OpenRead(a);
            using var streamB = File.OpenRead(b);
            using var sha = SHA256.Create();
            return sha.ComputeHash(streamA).SequenceEqual(sha.ComputeHash(streamB));
        }
        catch
        {
            return false;
        }
    }

    private void WriteGameConfig()
    {
        var configPath = Path.Combine(layout.ManagerPath, "Config.xml");
        var xml = BuildGameConfig();

        if (File.Exists(configPath) && ReadsAsGameConfig(configPath, xml))
            return;

        // An unreadable Config.xml is rewritten like a mismatched one.
        Track(configPath);
        xml.Save(configPath);
        log.Info("Wrote Config.xml");
    }

    private static bool ReadsAsGameConfig(string configPath, XDocument expected)
    {
        try
        {
            return ConfigMatches(expected, XDocument.Load(configPath));
        }
        catch (System.Xml.XmlException)
        {
            return false;
        }
    }

    private string? ReadConfigWarning()
    {
        var configPath = Path.Combine(layout.ManagerPath, "Config.xml");
        if (!File.Exists(configPath))
            return "UnityModManager/Config.xml missing; install/repair will create it.";

        try
        {
            var existing = XDocument.Load(configPath);
            return ConfigMatches(BuildGameConfig(), existing)
                ? null
                : "UnityModManager/Config.xml does not match the required ADOFAI settings; install/repair will rewrite it.";
        }
        catch (Exception ex)
        {
            return $"UnityModManager/Config.xml unreadable; install/repair will rewrite it. {ex.Message}";
        }
    }

    internal static XDocument BuildGameConfig()
    {
        return new XDocument(
            new XElement("Config",
                new XAttribute("Name", "A Dance of Fire and Ice"),
                new XElement("Folder", "ADOFAI"),
                new XElement("ModsDirectory", "Mods"),
                new XElement("ModInfo", "Info.json"),
                new XElement("GameExe", "A Dance of Fire and Ice.exe"),
                new XElement("EntryPoint", UmmSpecification.EntryPoint.ToConfigString()),
                new XElement("StartingPoint", UmmSpecification.StartingPoint.ToConfigString()),
                new XElement("UIStartingPoint", UmmSpecification.UIStartingPoint.ToConfigString()),
                new XElement("MinimalManagerVersion", "0.22.14"),
                new XElement("Comment", "Required minimum game version 2.7.0")));
    }

    private static bool ConfigMatches(XDocument expected, XDocument actual)
    {
        var expectedRoot = expected.Root;
        var actualRoot = actual.Root;
        if (expectedRoot is null || actualRoot is null)
            return false;

        if (actualRoot.Attribute("Name")?.Value != expectedRoot.Attribute("Name")?.Value)
            return false;

        foreach (var element in expectedRoot.Elements())
        {
            if (actualRoot.Element(element.Name)?.Value != element.Value)
                return false;
        }

        return true;
    }

    private MethodDef? ValidateEntryPoint(ModuleDefMD module, bool createMissing)
    {
        var type = module.Types.FirstOrDefault(t => t.FullName == UmmSpecification.EntryPoint.TypeName);
        if (type is null)
            return null;

        var method = type.Methods.FirstOrDefault(m => m.Name == UmmSpecification.EntryPoint.MethodName);
        if (method is not null)
            return method;

        if (!createMissing || UmmSpecification.EntryPoint.MethodName != ".cctor")
            return null;

        method = new MethodDefUser(
            ".cctor",
            MethodSig.CreateStatic(module.CorLibTypes.Void),
            DnMethodImplAttributes.IL | DnMethodImplAttributes.Managed,
            DnMethodAttributes.Private | DnMethodAttributes.Static | DnMethodAttributes.HideBySig |
            DnMethodAttributes.SpecialName | DnMethodAttributes.RTSpecialName);
        method.Body = new CilBody();
        method.Body.Instructions.Add(OpCodes.Ret.ToInstruction());
        type.Methods.Add(method);
        return method;
    }

    private static bool HasStarterHook(ModuleDefMD module)
    {
        return module.Types.Any(t => t.FullName == "UnityModManagerNet.Injection.UnityModManagerStarter") &&
               module.GetTypes().SelectMany(t => t.Methods)
                   .Where(m => m.HasBody)
                   .SelectMany(m => m.Body.Instructions)
                   .Any(IsStarterCall);
    }

    private static bool RemoveStarterHook(ModuleDefMD module)
    {
        var removed = false;
        foreach (var method in module.GetTypes().SelectMany(t => t.Methods).Where(m => m.HasBody))
        {
            for (var i = method.Body.Instructions.Count - 1; i >= 0; i--)
            {
                if (!IsStarterCall(method.Body.Instructions[i]))
                    continue;

                method.Body.Instructions.RemoveAt(i);
                removed = true;
            }
        }

        foreach (var type in module.Types
                     .Where(t => t.FullName == "UnityModManagerNet.Injection.UnityModManagerStarter")
                     .ToList())
        {
            module.Types.Remove(type);
            removed = true;
        }

        return removed;
    }

    private static bool RemoveMarker(ModuleDefMD module)
    {
        var removed = false;
        foreach (var type in module.Types
                     .Where(t => t.FullName == "UnityModManagerNet.Marks.IsDirty")
                     .ToList())
        {
            module.Types.Remove(type);
            removed = true;
        }

        return removed;
    }

    private static bool IsStarterCall(Instruction instruction)
    {
        if (instruction.OpCode != OpCodes.Call || instruction.Operand is not IMethod method)
            return false;

        var typeName = method.DeclaringType.FullName;
        return method.Name == "Start" &&
               (typeName == "UnityModManagerNet.Injection.UnityModManagerStarter" ||
                typeName == "UnityModManagerNet.UnityModManager");
    }

    private static void EnsureMarker(ModuleDefMD module)
    {
        if (module.Types.Any(t => t.FullName == "UnityModManagerNet.Marks.IsDirty"))
            return;

        var marker = new TypeDefUser(
            "UnityModManagerNet.Marks",
            "IsDirty",
            module.CorLibTypes.Object.TypeDefOrRef)
        {
            Attributes = DnTypeAttributes.Public | DnTypeAttributes.Abstract |
                         DnTypeAttributes.Sealed | DnTypeAttributes.BeforeFieldInit
        };
        module.Types.Add(marker);
    }

    private static TypeDef EnsureStarter(ModuleDefMD module)
    {
        var existing = module.Types.FirstOrDefault(t => t.FullName == "UnityModManagerNet.Injection.UnityModManagerStarter");
        if (existing is not null)
            return existing;

        var starter = new TypeDefUser(
            "UnityModManagerNet.Injection",
            "UnityModManagerStarter",
            module.CorLibTypes.Object.TypeDefOrRef)
        {
            Attributes = DnTypeAttributes.Public | DnTypeAttributes.AutoLayout |
                         DnTypeAttributes.Class | DnTypeAttributes.AnsiClass |
                         DnTypeAttributes.BeforeFieldInit
        };

        starter.Methods.Add(BuildStarterMethod(module));
        module.Types.Add(starter);
        return starter;
    }

    private static MethodDef BuildStarterMethod(ModuleDefMD module)
    {
        var corlib = module.CorLibTypes.AssemblyRef;
        var consoleType = new TypeRefUser(module, "System", "Console", corlib);
        var pathType = new TypeRefUser(module, "System.IO", "Path", corlib);
        var assemblyType = new TypeRefUser(module, "System.Reflection", "Assembly", corlib);
        var bindingFlagsType = new TypeRefUser(module, "System.Reflection", "BindingFlags", corlib);
        var typeType = new TypeRefUser(module, "System", "Type", corlib);
        var methodInfoType = new TypeRefUser(module, "System.Reflection", "MethodInfo", corlib);
        var exceptionType = new TypeRefUser(module, "System", "Exception", corlib);
        var objectType = module.CorLibTypes.Object.ToTypeDefOrRef();

        MemberRefUser Method(IMemberRefParent type, string name, MethodSig sig) => new(module, name, sig, type);

        var getExecutingAssembly = Method(assemblyType, "GetExecutingAssembly", MethodSig.CreateStatic(new ClassSig(assemblyType)));
        var getLocation = Method(assemblyType, "get_Location", MethodSig.CreateInstance(module.CorLibTypes.String));
        var loadFrom = Method(assemblyType, "LoadFrom", MethodSig.CreateStatic(new ClassSig(assemblyType), module.CorLibTypes.String));
        var getAssemblyType = Method(assemblyType, "GetType", MethodSig.CreateInstance(new ClassSig(typeType), module.CorLibTypes.String));
        var getMethod = Method(typeType, "GetMethod", MethodSig.CreateInstance(new ClassSig(methodInfoType), module.CorLibTypes.String, new ValueTypeSig(bindingFlagsType)));
        var invoke = Method(methodInfoType, "Invoke", MethodSig.CreateInstance(module.CorLibTypes.Object, module.CorLibTypes.Object, new SZArraySig(module.CorLibTypes.Object)));
        var getDirectoryName = Method(pathType, "GetDirectoryName", MethodSig.CreateStatic(module.CorLibTypes.String, module.CorLibTypes.String));
        var combine = Method(pathType, "Combine", MethodSig.CreateStatic(module.CorLibTypes.String, module.CorLibTypes.String, module.CorLibTypes.String));
        var writeLine = Method(consoleType, "WriteLine", MethodSig.CreateStatic(module.CorLibTypes.Void, module.CorLibTypes.String));
        var concat = Method(new TypeRefUser(module, "System", "String", corlib), "Concat", MethodSig.CreateStatic(module.CorLibTypes.String, module.CorLibTypes.String, module.CorLibTypes.String));
        var exceptionToString = Method(exceptionType, "ToString", MethodSig.CreateInstance(module.CorLibTypes.String));

        var start = new MethodDefUser(
            "Start",
            MethodSig.CreateStatic(module.CorLibTypes.Void),
            DnMethodImplAttributes.IL | DnMethodImplAttributes.Managed,
            DnMethodAttributes.Public | DnMethodAttributes.Static | DnMethodAttributes.HideBySig);

        var body = new CilBody { InitLocals = true, MaxStack = 5 };
        start.Body = body;
        var fileLocal = new Local(module.CorLibTypes.String);
        var assemblyLocal = new Local(new ClassSig(assemblyType));
        var typeLocal = new Local(new ClassSig(typeType));
        var methodLocal = new Local(new ClassSig(methodInfoType));
        var exceptionLocal = new Local(new ClassSig(exceptionType));
        body.Variables.Add(fileLocal);
        body.Variables.Add(assemblyLocal);
        body.Variables.Add(typeLocal);
        body.Variables.Add(methodLocal);
        body.Variables.Add(exceptionLocal);

        var done = Instruction.Create(OpCodes.Ret);
        var tryStart = Instruction.Create(OpCodes.Call, getExecutingAssembly);
        var tryEnd = Instruction.Create(OpCodes.Leave_S, done);
        var catchStart = Instruction.Create(OpCodes.Stloc, exceptionLocal);

        body.Instructions.Add(tryStart);
        body.Instructions.Add(Instruction.Create(OpCodes.Callvirt, getLocation));
        body.Instructions.Add(Instruction.Create(OpCodes.Call, getDirectoryName));
        body.Instructions.Add(Instruction.Create(OpCodes.Ldstr, "UnityModManager"));
        body.Instructions.Add(Instruction.Create(OpCodes.Call, combine));
        body.Instructions.Add(Instruction.Create(OpCodes.Ldstr, "UnityModManager.dll"));
        body.Instructions.Add(Instruction.Create(OpCodes.Call, combine));
        body.Instructions.Add(Instruction.Create(OpCodes.Stloc, fileLocal));
        body.Instructions.Add(Instruction.Create(OpCodes.Ldstr, "[Assembly] Loading UnityModManager by "));
        body.Instructions.Add(Instruction.Create(OpCodes.Ldloc, fileLocal));
        body.Instructions.Add(Instruction.Create(OpCodes.Call, concat));
        body.Instructions.Add(Instruction.Create(OpCodes.Call, writeLine));
        body.Instructions.Add(Instruction.Create(OpCodes.Ldloc, fileLocal));
        body.Instructions.Add(Instruction.Create(OpCodes.Call, loadFrom));
        body.Instructions.Add(Instruction.Create(OpCodes.Stloc, assemblyLocal));
        body.Instructions.Add(Instruction.Create(OpCodes.Ldloc, assemblyLocal));
        body.Instructions.Add(Instruction.Create(OpCodes.Ldstr, "UnityModManagerNet.Injector"));
        body.Instructions.Add(Instruction.Create(OpCodes.Callvirt, getAssemblyType));
        body.Instructions.Add(Instruction.Create(OpCodes.Stloc, typeLocal));
        body.Instructions.Add(Instruction.Create(OpCodes.Ldloc, typeLocal));
        body.Instructions.Add(Instruction.Create(OpCodes.Ldstr, "Run"));
        body.Instructions.Add(Instruction.CreateLdcI4((int)(BindingFlags.Static | BindingFlags.Public)));
        body.Instructions.Add(Instruction.Create(OpCodes.Callvirt, getMethod));
        body.Instructions.Add(Instruction.Create(OpCodes.Stloc, methodLocal));
        body.Instructions.Add(Instruction.Create(OpCodes.Ldloc, methodLocal));
        body.Instructions.Add(Instruction.Create(OpCodes.Ldnull));
        body.Instructions.Add(Instruction.CreateLdcI4(1));
        body.Instructions.Add(Instruction.Create(OpCodes.Newarr, objectType));
        body.Instructions.Add(Instruction.Create(OpCodes.Dup));
        body.Instructions.Add(Instruction.CreateLdcI4(0));
        body.Instructions.Add(Instruction.CreateLdcI4(0));
        body.Instructions.Add(Instruction.Create(OpCodes.Box, module.CorLibTypes.Boolean.ToTypeDefOrRef()));
        body.Instructions.Add(Instruction.Create(OpCodes.Stelem_Ref));
        body.Instructions.Add(Instruction.Create(OpCodes.Callvirt, invoke));
        body.Instructions.Add(Instruction.Create(OpCodes.Pop));
        body.Instructions.Add(tryEnd);
        body.Instructions.Add(catchStart);
        body.Instructions.Add(Instruction.Create(OpCodes.Ldloc, exceptionLocal));
        body.Instructions.Add(Instruction.Create(OpCodes.Callvirt, exceptionToString));
        body.Instructions.Add(Instruction.Create(OpCodes.Call, writeLine));
        body.Instructions.Add(Instruction.Create(OpCodes.Leave_S, done));
        body.Instructions.Add(done);

        body.ExceptionHandlers.Add(new ExceptionHandler(ExceptionHandlerType.Catch)
        {
            TryStart = tryStart,
            TryEnd = catchStart,
            HandlerStart = catchStart,
            HandlerEnd = done,
            CatchType = exceptionType
        });

        return start;
    }

    /// Copies <paramref name="path"/> aside and returns the copy, or null when there is no file.
    private static string? BackupTimestamped(string path)
    {
        if (!File.Exists(path))
            return null;

        var stem = $"{path}.nativeumm_backup_{DateTime.Now:yyyyMMdd_HHmmss_fff}";
        var backup = stem;
        var suffix = 1;
        while (File.Exists(backup))
            backup = $"{stem}-{suffix++}";
        File.Copy(path, backup, overwrite: false);
        return backup;
    }

    private static bool OriginalBackupMatches(ModuleDefMD module, string backupPath)
    {
        if (!File.Exists(backupPath))
            return false;

        try
        {
            using var backup = ModuleDefMD.Load(File.ReadAllBytes(backupPath));
            return backup.Mvid == module.Mvid;
        }
        catch
        {
            return false;
        }
    }

    private static void WriteModuleAtomically(ModuleDefMD module, string path)
    {
        var temp = $"{path}.nativeumm_tmp_{Environment.ProcessId}";
        try
        {
            module.Write(temp);
            InstallJournal.ClearReadOnly(path);
            File.Copy(temp, path, overwrite: true);
        }
        finally
        {
            // Never let cleanup hide the error that stopped the write.
            try { File.Delete(temp); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
        }
    }
}
