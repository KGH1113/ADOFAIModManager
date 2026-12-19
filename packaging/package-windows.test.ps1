# Run with Windows PowerShell or pwsh. This compiles only the fixture build
# of the production installer. All registry and shell paths are isolated.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$testId = "AMM-NsisTests-$([guid]::NewGuid().ToString('N'))"
$root = Join-Path ([IO.Path]::GetTempPath()) $testId
$base = "HKCU:\Software\$testId"
$key = "$base\Product"
$uninstall = "$base\Uninstall"
$classes = "$base\Classes"
$files = "$root\files"
$installer = "$root\amm-test-setup.exe"
$korean = ([string][char]0xD55C) + [char]0xAE00 + " QA"
$exe = 'adofai-mod-manager.exe'
$nsis = @(
    $env:MAKENSIS
    "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
    "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe"
    (Get-Command makensis.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source)
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (!$nsis) { throw "NSIS 3 is required" }

# WScript.Shell shortcuts reject paths outside the ANSI code page, so the
# Korean fixture paths fail on English runners. IShellLinkW is Unicode.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
public static class TestShortcut {
    [ComImport, Guid("00021401-0000-0000-C000-000000000046")] class ShellLink {}
    [ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("000214F9-0000-0000-C000-000000000046")]
    interface IShellLinkW {
        void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] System.Text.StringBuilder f, int c, IntPtr d, int fl);
        void GetIDList(out IntPtr p);
        void SetIDList(IntPtr p);
        void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] System.Text.StringBuilder n, int c);
        void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string n);
        void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] System.Text.StringBuilder d, int c);
        void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string d);
        void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] System.Text.StringBuilder a, int c);
        void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string a);
        void GetHotkey(out short h);
        void SetHotkey(short h);
        void GetShowCmd(out int s);
        void SetShowCmd(int s);
        void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] System.Text.StringBuilder p, int c, out int i);
        void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string p, int i);
        void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string p, int r);
        void Resolve(IntPtr h, int f);
        void SetPath([MarshalAs(UnmanagedType.LPWStr)] string f);
    }
    public static void Create(string link, string target) {
        var shell = (IShellLinkW)new ShellLink();
        shell.SetPath(target);
        ((IPersistFile)shell).Save(link, true);
    }
}
'@

function New-TestShortcut($link, $target) {
    [TestShortcut]::Create($link, $target)
}

function Assert-Equal($actual, $expected, $label) {
    if ($actual -ne $expected) { throw "$label expected [$expected], got [$actual]" }
}

function Invoke-Setup($program, $arguments, $exitCode = 0) {
    $process = Start-Process -FilePath $program -ArgumentList $arguments -PassThru
    if (!$process.WaitForExit(15000)) {
        $process.Kill()
        throw "Installer blocked on $arguments"
    }
    Assert-Equal $process.ExitCode $exitCode $arguments
}

function Invoke-Uninstall($dest, $flags = '/S') {
    # NSIS creates a second executable under TEMP. An unrelated NSIS
    # uninstaller with the same basename must not be swept up.
    $tempDir = "$root\$korean temp"
    $other = "$tempDir\~nsu9.tmp\Un.exe"
    New-Item -ItemType Directory -Path (Split-Path $other) -Force | Out-Null
    [IO.File]::WriteAllText($other, 'other')
    $previousTemp, $previousTmp = $env:TEMP, $env:TMP
    try {
        $env:TEMP = $env:TMP = $tempDir
        Invoke-Setup "$dest\uninstall.exe" $flags
        for ($i = 0; $i -lt 150; $i++) {
            $left = @(Get-ChildItem -LiteralPath $tempDir -Force | Where-Object Name -ne '~nsu9.tmp')
            if (!(Test-Path $uninstall) -and !$left.Count) { break }
            Start-Sleep -Milliseconds 100
        }
        Assert-Equal (Test-Path $uninstall) $false 'uninstall completion'
        Assert-Equal (($left | ForEach-Object Name) -join ',') '' 'uninstaller leftovers'
        Assert-Equal ([IO.File]::ReadAllText($other)) 'other' 'unrelated NSIS copy'
    } finally {
        $env:TEMP, $env:TMP = $previousTemp, $previousTmp
    }
}

function Reset-Product {
    if (Test-Path $base) { Remove-Item -Recurse -Force $base }
    New-Item -Path $key -Force | Out-Null
}

function Build-Installer {
    & $nsis /V2 '/DVERSION=0.4.1' "/DFILES=$files" "/DOUTPUT=$installer" "/DTEST_ID=$testId" "/DTEST_ROOT=$root" "$PSScriptRoot\package-windows.nsi"
    Assert-Equal $LASTEXITCODE 0 'makensis'
}

try {
    New-Item -ItemType Directory -Path "$files\UMMPayload", "$files\ThirdPartyNotices" -Force | Out-Null
    foreach ($item in 'UMMPayload\payload.dll','ThirdPartyNotices\notice.txt','UMMInstallerEngine.exe') {
        [IO.File]::WriteAllText("$files\$item", 'new')
    }
    Add-Type -AssemblyName System.Drawing
    $icon = [Drawing.Icon]::ExtractAssociatedIcon("$env:WINDIR\System32\notepad.exe")
    $stream = [IO.File]::Create("$files\AMM.ico")
    try { $icon.Save($stream) } finally { $stream.Dispose(); $icon.Dispose() }
    # A harmless stand-in lets us verify /R and /ARGS without launching AMM.
    [IO.File]::WriteAllText("$root\fixture.cs", @'
using System;
using System.IO;
class Fixture {
    static void Main(string[] args) {
        File.WriteAllLines(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "args.txt"), args);
    }
}
'@)
    & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/out:$files\$exe" "$root\fixture.cs"
    Assert-Equal $LASTEXITCODE 0 'fixture compiler'
    Build-Installer

    Add-Type 'using System.Runtime.InteropServices; public class AmmTestLocale { [DllImport("kernel32.dll")] public static extern ushort GetUserDefaultUILanguage(); }'
    $fallback = [AmmTestLocale]::GetUserDefaultUILanguage()
    if ($fallback -notin 1042,2052) { $fallback = 1033 }
    $n = 0
    foreach ($flags in '/S','/P','/UPDATE','/S /P','/S /UPDATE','/P /UPDATE','/S /P /UPDATE') {
        foreach ($language in '', '1042') {
            foreach ($folder in 'English QA', $korean) {
                foreach ($override in $true, $false) {
                    Reset-Product
                    $dest = "$root\$folder $n"
                    $argsLine = $flags
                    if ($override) { $argsLine += " /D=$dest" }
                    else { Set-Item -Path $key -Value $dest }
                    if ($language) { Set-ItemProperty $key 'Installer Language' $language }
                    Invoke-Setup $installer $argsLine
                    Assert-Equal (Test-Path "$dest\$exe") $true "Missing executable for $argsLine"
                    Assert-Equal (Get-ItemPropertyValue $uninstall DisplayVersion) '0.4.1' 'version'
                    $expected = if ($language) { $language } else { [string]$fallback }
                    Assert-Equal (Get-ItemPropertyValue $key 'Installer Language') $expected 'language'
                    $n++
                }
            }
        }
    }
    Write-Output "Passed $n silent and passive combinations"
    Reset-Product
    Invoke-Setup $installer '/S'
    Assert-Equal (Test-Path "$root\Default\$exe") $true 'fresh /S'
    $dest = "$root\Default"
    Remove-ItemProperty $key 'Installer Language'
    Invoke-Setup $installer ('/P /UPDATE /R /ARGS "' + "$root\$korean" + '"')
    for ($i = 0; $i -lt 50 -and !(Test-Path "$dest\args.txt"); $i++) { Start-Sleep -Milliseconds 100 }
    Assert-Equal ([IO.File]::ReadAllText("$dest\args.txt").Trim()) "$root\$korean" 'bridge relaunch arguments'
    Write-Output 'Passed fresh /S and Tauri passive relaunch'

    # Tauri takeover, a fresh handler, and a later user change. Never use
    # the real .zip or UserChoice keys, including when running on ROY.
    foreach ($case in 'self', 'other', 'changed', 'fresh') {
        Reset-Product
        $dest = "$root\$korean $case"
        $zip = "$classes\.zip"
        $progId = 'UMM Mod Archive'
        New-Item -Path $zip -Force | Out-Null
        if ($case -eq 'fresh') {
            Set-Item -Path $zip -Value 'OtherZip'
        } else {
            Set-Item -Path $zip -Value $progId
            $backup = if ($case -eq 'self') { $progId } else { 'OtherZip' }
            Set-ItemProperty $zip 'UMM Mod Archive_backup' $backup
        }
        New-TestShortcut "$root\Desktop.lnk" "$dest\$exe"
        Invoke-Setup $installer "/S /UPDATE /D=$dest"
        Assert-Equal (Get-Item $zip).GetValue('') $progId 'association'
        if ($case -eq 'changed') {
            Set-Item -Path $zip -Value 'NewZip'
            foreach ($name in 'Desktop', 'Menu') {
                New-TestShortcut "$root\$name.lnk" "$env:WINDIR\System32\notepad.exe"
            }
        }
        Invoke-Uninstall $dest
        Assert-Equal (Test-Path "$classes\$progId") $false 'stale class'
        $expected = switch ($case) { 'self' { '' } 'changed' { 'NewZip' } default { 'OtherZip' } }
        Assert-Equal ([string](Get-Item $zip).GetValue('')) $expected "zip after $case"
        foreach ($name in 'Desktop', 'Menu') {
            $path = "$root\$name.lnk"
            Assert-Equal (Test-Path $path) ($case -eq 'changed') "$name ownership"
            if (Test-Path $path) { Remove-Item $path }
        }
    }
    Write-Output 'Passed uninstaller self-cleanup, ZIP restoration and shortcut ownership'

    Reset-Product
    $dest = "$root\$korean locked"
    Invoke-Setup $installer "/S /D=$dest"
    [IO.File]::WriteAllText("$dest\UMMPayload\payload.dll", 'old')
    [IO.File]::WriteAllText("$dest\ThirdPartyNotices\notice.txt", 'old')
    $before = Get-ChildItem $dest -File -Recurse | Get-FileHash
    $handle = [IO.File]::Open("$dest\UMMInstallerEngine.exe", 'Open', 'Read', 'Read')
    try {
        Invoke-Setup $installer '/S /P /UPDATE /R' 1
    } finally {
        $handle.Dispose()
    }
    Assert-Equal (Test-Path "$dest\args.txt") $false 'failed update relaunch'
    Assert-Equal @(Get-ChildItem $dest -Force -Filter '*.tmp*').Count 0 'stage and recovery after rollback'
    foreach ($old in $before) {
        Assert-Equal (Get-FileHash $old.Path).Hash $old.Hash $old.Path
    }
    Invoke-Setup $installer '/S /UPDATE'
    Assert-Equal ([IO.File]::ReadAllText("$dest\UMMPayload\payload.dll")) 'new' 'subsequent update'
    Assert-Equal @(Get-ChildItem $dest -Force -Filter '*.tmp*').Count 0 'stage after retry'
    Write-Output 'Passed locked engine rollback, staging cleanup and retry'

    $appCache = "$root\LocalAppData\com.kgh.ADOFAIModManager"
    $prod = "$appCache\updates\x86_64\nsis"
    $test = "$appCache\test-updates\x86_64\nsis"
    $owned = 'cache.lock', 'copying', 'verified-0.4.1', 'verified-10.21.100'
    New-Item -ItemType Directory -Path $appCache -Force | Out-Null
    [IO.File]::WriteAllText("$appCache\settings.json", 'settings')
    foreach ($flags in '/S', '/TEST_NON_SILENT') {
        foreach ($dir in $prod, $test) {
            New-Item -ItemType Directory -Path $dir -Force | Out-Null
            foreach ($item in $owned) { [IO.File]::WriteAllText("$dir\$item", 'owned') }
        }
        $staged = "$root\updates\amm-nsis-AB1234567890abcd"
        New-Item -ItemType Directory -Path $staged -Force | Out-Null
        foreach ($item in 'download.lock', 'verified-setup.exe', 'AMM-setup.exe') {
            [IO.File]::WriteAllText("$staged\$item", 'owned')
        }
        Invoke-Setup $installer "/S /UPDATE /D=$dest"
        Assert-Equal (Test-Path "$prod\verified-0.4.1") $true 'installer update protects cache'
        Invoke-Uninstall $dest '/S /UPDATE'
        foreach ($dir in $prod, $test) {
            foreach ($item in $owned) {
                Assert-Equal ([IO.File]::ReadAllText("$dir\$item")) 'owned' "uninstaller /UPDATE protects $item"
            }
        }
        Assert-Equal (Test-Path "$staged\verified-setup.exe") $true 'update preserves stage'
        Invoke-Setup $installer "/S /D=$dest"
        # The lock may already have been removed after an interrupted cleanup.
        if ($flags -ne '/S') { Remove-Item -LiteralPath "$test\cache.lock" }
        # The fixture omits the confirmation click and auto-closes on success.
        Invoke-Uninstall $dest $flags
        Assert-Equal (Test-Path "$appCache\updates") $false "production cache after $flags"
        Assert-Equal (Test-Path "$appCache\test-updates") $false "test cache after $flags"
        Assert-Equal (Test-Path $staged) $false "abandoned installers after $flags"
        Assert-Equal ([IO.File]::ReadAllText("$appCache\settings.json")) 'settings' 'preferences'
    }
    Write-Output 'Passed silent and non-silent cache cleanup and /UPDATE preservation'

    Invoke-Setup $installer "/S /D=$dest"
    $external = "$root\unrelated\x86_64\nsis"
    New-Item -ItemType Directory -Path $prod, $external -Force | Out-Null
    [IO.File]::WriteAllText("$external\verified-0.4.1", 'external')
    New-Item -ItemType Junction -Path "$appCache\test-updates" -Target "$root\unrelated" | Out-Null
    [IO.File]::WriteAllText("$prod\verified-0.4.1", 'busy')
    $cacheLock = [IO.File]::Open("$prod\cache.lock", 'CreateNew', 'Write', 'ReadWrite, Delete')
    try {
        Invoke-Uninstall $dest
        Assert-Equal ([IO.File]::ReadAllText("$prod\verified-0.4.1")) 'busy' 'active cache'
        Assert-Equal ([IO.File]::ReadAllText("$external\verified-0.4.1")) 'external' 'cache junction'
    } finally {
        $cacheLock.Dispose()
        [IO.Directory]::Delete("$appCache\test-updates")
    }
    $unrelated = 'user.txt', 'verified-other', 'verified-1.2.3.bak', 'verified-1..3', 'verified-1.2'
    foreach ($item in $unrelated) { [IO.File]::WriteAllText("$prod\$item", 'unrelated') }
    Invoke-Setup $installer "/S /D=$dest"
    $old = "$root\updates\amm-nsis-hFpbQV2MgQSo2SqW"
    $partial = "$root\updates\amm-nsis-1234567890abcdef"
    $ready = "$root\updates\amm-nsis-0123456789abcdef"
    $active = "$root\updates\amm-nsis-A123456789abcdef"
    $other = "$root\updates\amm-nsis-unrelated"
    $junction = "$root\updates\amm-nsis-abcdefghijklmnop"
    $name = 'ADOFAI.Mod.Manager_0.4.1_x64-setup.exe'
    foreach ($stage in $old, $partial, $active, $other) {
        New-Item -ItemType Directory -Path "$stage\download" -Force | Out-Null
        [IO.File]::WriteAllText("$stage\download\$name", 'partial')
    }
    New-Item -ItemType Directory -Path "$ready\download", $junction -Force | Out-Null
    New-Item -ItemType Junction -Path "$junction\download" -Target "$other\download" | Out-Null
    [IO.File]::WriteAllText("$ready\verified-setup.exe", 'verified')
    [IO.File]::WriteAllText("$ready\download\unrelated.exe", 'unrelated')
    [IO.File]::WriteAllText("$partial\download.lock", 'stale')
    $mixed = "$root\updates\amm-nsis-qwerty1234567890\download"
    New-Item -ItemType Directory -Path $mixed -Force | Out-Null
    [IO.File]::WriteAllText("$mixed\$name", 'partial')
    $malformed = "$mixed\ADOFAI.Mod.Manager_1..3_x64-setup.exe"
    [IO.File]::WriteAllText($malformed, 'unrelated')
    $readyLock = [IO.File]::Open("$ready\download.lock", 'CreateNew', 'Write', 'None')
    $lock = [IO.File]::Open("$active\download.lock", 'CreateNew', 'Write', 'None')
    try {
        Invoke-Uninstall $dest
        Assert-Equal (Test-Path $old) $false 'legacy interrupted transfer'
        Assert-Equal (Test-Path $partial) $false 'interrupted transfer with released lock'
        Assert-Equal (Test-Path "$active\download\$name") $true 'active transfer'
        Assert-Equal (Test-Path "$other\download\$name") $true 'unrelated transfer and junction'
        Assert-Equal (Test-Path "$mixed\$name") $false 'partial in mixed directory'
        Assert-Equal (Test-Path $malformed) $true 'unrelated malformed installer name'
        Assert-Equal (Test-Path "$ready\download\unrelated.exe") $true 'unrelated file'
        Assert-Equal ([IO.File]::ReadAllText("$ready\verified-setup.exe")) 'verified' 'pending consent'
    } finally {
        $readyLock.Dispose()
        $lock.Dispose()
        [IO.Directory]::Delete("$junction\download")
    }
    Assert-Equal (Test-Path "$prod\verified-0.4.1") $false 'released cache'
    Assert-Equal (Test-Path "$prod\cache.lock") $false 'stale cache metadata'
    foreach ($item in $unrelated) {
        Assert-Equal ([IO.File]::ReadAllText("$prod\$item")) 'unrelated' "unrelated $item"
    }
    Write-Output 'Passed interrupted download cleanup, consent, lock, junction and unrelated file protection'
} finally {
    if (Test-Path $base) { Remove-Item -Recurse -Force $base }
    if (Test-Path $root) { Remove-Item -Recurse -Force $root }
}
