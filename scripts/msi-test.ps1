# msi-test.ps1 <msi> <msi-next> <version>: installs, upgrades and uninstalls Catav's .msi on this
# machine (CI's windows runner, as an administrator), printing each step and the evidence it checked.
# The first check that fails stops it with "FAIL: ..." (and the end of that step's Windows Installer
# log) and exit code 1.
#   1. The packaged exe, from an administrative image of <msi>: its imports (dumpbin /dependents, found
#      with vswhere) name no vcruntime* or msvcp* DLL (a static C runtime, so it runs without the
#      Visual C++ Redistributable), and its ProductVersion is <version>.
#   2. Install <msi> silently: exit 0; the exe, the notices and the Start Menu shortcut are there;
#      Apps lists Catav <version>.
#   3. With the app running and "Open at login" on (the value Catav = "<exe>" under HKCU's Run key, as
#      the app writes it), install <msi-next> silently. <msi-next> is the same exe packaged as the
#      next version (Catav-<next>-windows-x86_64.msi), so "the version" here is the installed
#      product's: Apps lists only Catav <next>. Exit 0, not 3010 (Restart Manager closed the app, and
#      nothing waits for a restart); the app has quit; the Run value is still there.
#   4. With the app running, uninstall silently: exit 0, not 3010; no catav-desktop process; the
#      folder and the shortcut are gone; Apps lists no Catav; the Run value is gone.
param(
    [Parameter(Mandatory = $true)][string]$Msi,
    [Parameter(Mandatory = $true)][string]$MsiNext,
    [Parameter(Mandatory = $true)][string]$Version
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$InstallDir = Join-Path $env:ProgramFiles 'Catav'
$InstalledExe = Join-Path $InstallDir 'catav-desktop.exe'
$Shortcut = Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs\Catav.lnk'
$RunKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$Logs = Join-Path ([IO.Path]::GetTempPath()) 'catav-msi-test'
New-Item -ItemType Directory -Force -Path $Logs | Out-Null

# A Windows Installer log's lines (written as UTF-16 or as 8-bit text).
function Read-Log([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return @() }
    $bytes = [IO.File]::ReadAllBytes($Path)
    $utf16 = $bytes.Length -ge 2 -and ($bytes[1] -eq 0 -or ($bytes[0] -eq 0xFF -and $bytes[1] -eq 0xFE))
    $encoding = if ($utf16) { [Text.Encoding]::Unicode } else { [Text.Encoding]::UTF8 }
    return $encoding.GetString($bytes) -split "`r?`n"
}

# The part of a log that tells why: the 40 lines up to the first failed action ("Return value 3"),
# else its last 60 lines without the property dumps that end each session; then the lines that
# name the outcome or a file in use.
function Show-LogEnd([string]$Log) {
    $lines = @(Read-Log $Log)
    $at = -1
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match 'Return value 3\.') { $at = $i; break }
    }
    if ($at -ge 0) {
        Write-Host "--- $Log, up to the first failed action ---"
        $lines[[Math]::Max(0, $at - 40)..$at] | ForEach-Object { Write-Host $_ }
    } else {
        Write-Host "--- $Log, its last 60 lines (the property dumps left out) ---"
        $lines | Where-Object { $_ -notmatch '^Property\(' } | Select-Object -Last 60 | ForEach-Object { Write-Host $_ }
    }
    Write-Host "--- $Log, the outcome and any file in use ---"
    $lines | Where-Object { $_ -match 'Product: Catav|error status|in use|reboot' } | Select-Object -First 20 | ForEach-Object { Write-Host $_ }
}

function Fail([string]$Message, [string]$Log = '') {
    Write-Host "FAIL: $Message"
    if ($Log -and (Test-Path -LiteralPath $Log)) { Show-LogEnd $Log }
    Get-Process -Name 'catav-desktop' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    exit 1
}

# The lines of a log that match a pattern, under a title.
function Show-Lines([string]$Log, [string]$Pattern, [string]$Title) {
    $lines = @(Read-Log $Log | Where-Object { $_ -match $Pattern })
    if ($lines.Count -eq 0) {
        Write-Host "$Title (the log): none"
        return
    }
    Write-Host "$Title (the log):"
    $lines | Select-Object -First 15 | ForEach-Object { Write-Host "  $($_.Trim())" }
}

# msiexec, silent, never restarting the machine (with /qn a needed restart would otherwise happen at
# once), with a verbose log in $Logs\<name>.log. Its exit code and log.
function Invoke-Msiexec([string]$Name, [string[]]$Arguments) {
    $log = Join-Path $Logs "$Name.log"
    $all = @($Arguments) + @('/qn', '/norestart', '/l*v', "`"$log`"")
    $code = 0
    for ($try = 1; $try -le 3; $try++) {
        Write-Host "msiexec $($all -join ' ')"
        $code = (Start-Process -FilePath 'msiexec.exe' -ArgumentList $all -Wait -PassThru).ExitCode
        # 1618: another installation is still finishing.
        if ($code -ne 1618) { break }
        Write-Host "exit code 1618 (another installation in progress); again in 10 s"
        Start-Sleep -Seconds 10
    }
    Write-Host "exit code $code"
    return [pscustomobject]@{ Code = $code; Log = $log }
}

function Assert-Success($Result, [string]$What) {
    if ($Result.Code -eq 0) { return }
    if ($Result.Code -eq 3010) {
        Fail "$What ended with 3010 (a restart is required): a file was in use, so Windows replaces it at the next boot. Restart Manager didn't close the app." $Result.Log
    }
    Fail "$What failed with exit code $($Result.Code) (1603: a fatal error, see the log; 1618: another installation in progress; 1638: another version is installed)" $Result.Log
}

function Get-Prop($Object, [string]$Name) {
    if ($null -eq $Object) { return $null }
    $property = $Object.PSObject.Properties[$Name]
    if ($property) { return $property.Value }
    return $null
}

# Apps and Features' entries named Catav (the 64-bit Uninstall key: a per-machine x64 package), one
# object each; callers collect them with @().
function Get-CatavEntries {
    foreach ($key in Get-ChildItem -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall') {
        $values = Get-ItemProperty -LiteralPath $key.PSPath -ErrorAction SilentlyContinue
        if ((Get-Prop $values 'DisplayName') -eq 'Catav') { $values }
    }
}

function Assert-Listed([string]$Expected, [string]$Log) {
    $entries = @(Get-CatavEntries)
    foreach ($entry in $entries) {
        Write-Host "Apps lists: Catav $(Get-Prop $entry 'DisplayVersion') by $(Get-Prop $entry 'Publisher') ($($entry.PSChildName))"
    }
    if ($entries.Count -ne 1) { Fail "Apps lists Catav $($entries.Count) times, not once" $Log }
    $listed = Get-Prop $entries[0] 'DisplayVersion'
    if ($listed -ne $Expected) { Fail "Apps lists Catav $listed, not $Expected" $Log }
}

# The exe and the notices, in Program Files\Catav.
function Assert-Installed([string]$Log) {
    foreach ($name in 'catav-desktop.exe', 'LICENSE.txt', 'OFL-NotoSans.txt', 'THIRD-PARTY-NOTICES.txt') {
        $file = Join-Path $InstallDir $name
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { Fail "no $file after the install" $Log }
        Write-Host "installed: $file, $((Get-Item -LiteralPath $file).Length) bytes"
    }
}

function Get-RunValue {
    return Get-Prop (Get-ItemProperty -LiteralPath $RunKey -ErrorAction SilentlyContinue) 'Catav'
}

# Starts the installed app and waits for its windows (Restart Manager closes an app through them).
# The app quits itself when Windows' Restart Manager asks (WM_QUERYENDSESSION, then WM_ENDSESSION: it
# saves its files and leaves its event loop), and main returns ExitCode::SUCCESS: 0. A process the
# installer had to kill ends with another code (TerminateProcess says 1).
function Assert-QuitCleanly($app, $log) {
    $app.Refresh()
    if (-not $app.HasExited) { Fail "the app (pid $($app.Id)) is still running" $log }
    if ($app.ExitCode -ne 0) { Fail "the app did not quit by itself: exit code $($app.ExitCode), not 0 (it was killed, or it failed on the way out)" $log }
}

function Start-Catav {
    $app = Start-Process -FilePath $InstalledExe -PassThru
    for ($i = 0; $i -lt 20 -and -not $app.HasExited; $i++) {
        Start-Sleep -Milliseconds 500
        $app.Refresh()
        if ($app.MainWindowHandle -ne [IntPtr]::Zero) { break }
    }
    Start-Sleep -Seconds 2
    if ($app.HasExited) { Fail "the app quit by itself (exit code $($app.ExitCode))" }
    $app.Refresh()
    Write-Host "the app runs: pid $($app.Id), main window $($app.MainWindowHandle)"
    return $app
}

foreach ($path in $Msi, $MsiNext) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { Fail "no .msi at $path" }
}
$Msi = (Resolve-Path -LiteralPath $Msi).Path
$MsiNext = (Resolve-Path -LiteralPath $MsiNext).Path
$leaf = Split-Path -Leaf $MsiNext
if ($leaf -match '^Catav-(\d+\.\d+\.\d+)-windows-x86_64\.msi$') {
    $NextVersion = $Matches[1]
} else {
    Fail "the next version's .msi must be named Catav-<version>-windows-x86_64.msi, not $leaf"
}
if (@(Get-CatavEntries).Count -ne 0) { Fail "Catav is installed here already" }

Write-Host "== 1. The packaged exe: a static C runtime, and version $Version"
$image = Join-Path $Logs 'image'
if (Test-Path -LiteralPath $image) { Remove-Item -LiteralPath $image -Recurse -Force }
$r = Invoke-Msiexec 'image' @('/a', "`"$Msi`"", "TARGETDIR=`"$image`"")
Assert-Success $r 'the administrative image'
$exe = Get-ChildItem -LiteralPath $image -Recurse -Filter 'catav-desktop.exe' | Select-Object -First 1
if ($null -eq $exe) { Fail "no catav-desktop.exe in the administrative image $image" $r.Log }
Write-Host "the packaged exe: $($exe.FullName), $($exe.Length) bytes"
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere)) { Fail "no vswhere.exe at $vswhere (it finds dumpbin)" }
$dumpbin = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Select-Object -Last 1
if (-not $dumpbin) { Fail "vswhere found no dumpbin.exe (the MSVC x64 tools)" }
Write-Host "dumpbin: $dumpbin"
$dependents = @(& $dumpbin /nologo /dependents $exe.FullName)
if ($LASTEXITCODE -ne 0) { Fail "dumpbin /dependents failed with exit code $LASTEXITCODE`n$($dependents -join "`n")" }
$dlls = @($dependents | ForEach-Object { $_.Trim() } | Where-Object { $_ -match '^[\w.-]+\.dll$' })
Write-Host "the exe imports: $($dlls -join ', ')"
if ($dlls.Count -eq 0) { Fail "dumpbin listed no DLLs`n$($dependents -join "`n")" }
$crt = @($dlls | Where-Object { $_ -match '^(vcruntime|msvcp)' })
if ($crt.Count -ne 0) {
    Fail "the exe imports $($crt -join ', '): its C runtime isn't static (rust/.cargo/config.toml's +crt-static), so it needs the Visual C++ Redistributable"
}
$info = $exe.VersionInfo
Write-Host "the exe's version information: ProductName '$($info.ProductName)', FileDescription '$($info.FileDescription)', ProductVersion '$($info.ProductVersion)', FileVersion '$($info.FileVersion)'"
if ($info.ProductVersion -ne $Version) {
    Fail "the exe's ProductVersion is '$($info.ProductVersion)', not $Version (packaging/windows/catav.rc, rust/catav-desktop/build.rs)"
}

Write-Host "== 2. Install $(Split-Path -Leaf $Msi)"
$r = Invoke-Msiexec 'install' @('/i', "`"$Msi`"")
Assert-Success $r 'the install'
Assert-Installed $r.Log
if (-not (Test-Path -LiteralPath $Shortcut -PathType Leaf)) { Fail "no Start Menu shortcut at $Shortcut" $r.Log }
$target = (New-Object -ComObject WScript.Shell).CreateShortcut($Shortcut).TargetPath
Write-Host "the shortcut: $Shortcut, to $target"
if ($target -ne $InstalledExe) { Fail "the shortcut leads to '$target', not $InstalledExe" $r.Log }
Assert-Listed $Version $r.Log

Write-Host "== 3. Upgrade to $NextVersion while the app runs, with Open at login on"
$app = Start-Catav
$runValue = "`"$InstalledExe`""
# A fresh runner may have no Run key; the app creates it itself (RegCreateKeyExW), so make it only when missing.
if (-not (Test-Path -LiteralPath $RunKey)) { New-Item -Path $RunKey | Out-Null }
New-ItemProperty -LiteralPath $RunKey -Name 'Catav' -Value $runValue -PropertyType String -Force | Out-Null
Write-Host "the Run value before: $(Get-RunValue)"
$r = Invoke-Msiexec 'upgrade' @('/i', "`"$MsiNext`"")
Show-Lines $r.Log 'RESTART MANAGER' 'Restart Manager'
Show-Lines $r.Log 'ForgetOpenAtLogin' 'The Run value''s custom action (skipped in an upgrade)'
Assert-Success $r 'the upgrade'
if (-not $app.WaitForExit(15000)) { Fail "the app (pid $($app.Id)) still runs after the upgrade" $r.Log }
Write-Host "the app has quit (exit code $($app.ExitCode))"
Assert-QuitCleanly $app $r.Log
# The old version is removed before the new one is installed: every file must be back.
Assert-Installed $r.Log
Assert-Listed $NextVersion $r.Log
$after = Get-RunValue
Write-Host "the Run value after: $after"
if ($after -ne $runValue) { Fail "the upgrade changed Open at login: the Run value is '$after', not '$runValue'" $r.Log }

Write-Host "== 4. Uninstall while the app runs"
$app = Start-Catav
Write-Host "the Run value before: $(Get-RunValue)"
$r = Invoke-Msiexec 'uninstall' @('/x', "`"$MsiNext`"")
Show-Lines $r.Log 'RESTART MANAGER' 'Restart Manager'
Show-Lines $r.Log 'ForgetOpenAtLogin' 'The Run value''s custom action'
Assert-Success $r 'the uninstall'
if (-not $app.WaitForExit(15000)) { Fail "the app (pid $($app.Id)) still runs after the uninstall" $r.Log }
Write-Host "the app has quit (exit code $($app.ExitCode))"
Assert-QuitCleanly $app $r.Log
$running = @(Get-Process -Name 'catav-desktop' -ErrorAction SilentlyContinue)
if ($running.Count -ne 0) { Fail "catav-desktop still runs after the uninstall (pid $(($running | ForEach-Object { $_.Id }) -join ', '))" $r.Log }
Write-Host "no catav-desktop process"
if (Test-Path -LiteralPath $InstallDir) {
    $left = (Get-ChildItem -LiteralPath $InstallDir -Recurse -Force | ForEach-Object { $_.Name }) -join ', '
    Fail "the uninstall left the folder $InstallDir (holding: $left)" $r.Log
}
Write-Host "the folder $InstallDir is gone"
if (Test-Path -LiteralPath $Shortcut) { Fail "the uninstall left the shortcut $Shortcut" $r.Log }
Write-Host "the shortcut is gone"
if (@(Get-CatavEntries).Count -ne 0) { Fail "Apps still lists Catav after the uninstall" $r.Log }
Write-Host "Apps lists no Catav"
$after = Get-RunValue
if ($null -ne $after) { Fail "the uninstall left Open at login: the Run value is still '$after' (catav.wxs's ForgetOpenAtLogin)" $r.Log }
Write-Host "the Run value after: none"

Write-Host "OK: the static C runtime, the version, install, upgrade (Open at login kept) and uninstall (Open at login gone)"
exit 0
