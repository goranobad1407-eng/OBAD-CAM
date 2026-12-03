# Build and deploy a local OBAD-CAM Windows desktop installation, then create exactly
# one desktop shortcut. This is a development deployment, not a release: the branding gate still
# reports the compiled SolidCraft interface-icon blocker, so no installer is published.
#
# Usage (from the repository root):
#   pwsh -NoProfile -File packaging/windows/deploy-obad-cam.ps1
#   pwsh -NoProfile -File packaging/windows/deploy-obad-cam.ps1 -Configuration Release
#
# The app is never launched. The shortcut is written to the desktop path Windows reports.
[CmdletBinding()]
param(
    [ValidateSet('Debug', 'Release')][string] $Configuration = 'Debug',
    [string] $InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\OBAD-CAM'),
    [int] $Jobs = 4,
    [switch] $SkipBuild,
    [switch] $ActivatePending
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$config = $Configuration.ToLowerInvariant()
$target = Join-Path $repo 'target'
$source = Join-Path $target "$config\solidcraft.exe"
if (!$SkipBuild -and !$ActivatePending) {
    $buildArgs = @('build', '--locked', '--manifest-path', (Join-Path $repo 'Cargo.toml'), '--target-dir', $target, '-j', $Jobs, '-p', 'solidcraft', '--timings')
    if ($Configuration -eq 'Release') { $buildArgs += '--release' }
    Write-Host "building target\$config\solidcraft.exe with -j $Jobs"
    & cargo @buildArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build exited with $LASTEXITCODE" }
}
$InstallDir = [IO.Path]::GetFullPath($InstallDir)
$exe = Join-Path $InstallDir 'OBAD-CAM.exe'
$pending = Join-Path $InstallDir '.pending'
$candidate = Join-Path $pending 'OBAD-CAM.exe'
$previous = Join-Path $InstallDir 'OBAD-CAM.exe.previous'
$notices = @('LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'THIRD-PARTY-LICENSES.txt', 'ATTRIBUTION.md', 'LICENSE-BRAND')
$desktop = [Environment]::GetFolderPath('Desktop')
if (!(Test-Path -LiteralPath $desktop -PathType Container)) { throw "Windows did not report a desktop folder: $desktop" }

# Debug builds are compiled as console programs for developer output. The deployed copy is a GUI
# program so a desktop shortcut never opens a console window. Release builds already carry
# `windows_subsystem = "windows"` (apps/solidcraft/src/main.rs) and do not need this step.
function Set-GuiSubsystem([string] $Path) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vs = if (Test-Path -LiteralPath $vswhere) {
        (& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1)
    } else { $null }
    $editbin = if ($vs) {
        Get-ChildItem -LiteralPath (Join-Path $vs 'VC\Tools\MSVC') -Recurse -Filter editbin.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match 'Hostx64\\x64\\editbin\.exe$' } | Select-Object -First 1 -ExpandProperty FullName
    } else { $null }
    if (!$editbin) { throw 'editbin.exe was not found; install the MSVC x64 build tools or deploy a Release build' }
    & $editbin /SUBSYSTEM:WINDOWS $Path | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "editbin exited with $LASTEXITCODE" }
}

if (!$ActivatePending) {
    if (!(Test-Path -LiteralPath $source -PathType Leaf)) { throw "missing build output: $source" }
    New-Item -ItemType Directory -Force -Path $pending | Out-Null
    Copy-Item -LiteralPath $source -Destination $candidate -Force
    if ($Configuration -eq 'Debug') { Set-GuiSubsystem $candidate }
    foreach ($notice in $notices) {
        Copy-Item -LiteralPath (Join-Path $repo $notice) -Destination (Join-Path $pending $notice) -Force
    }
}

# Validate the exact candidate before touching the working installation.
& (Join-Path $PSScriptRoot 'check-branding.ps1') -Payload $pending -Mode Development
foreach ($notice in $notices) {
    Copy-Item -LiteralPath (Join-Path $pending $notice) -Destination (Join-Path $InstallDir $notice) -Force
}
if (Test-Path -LiteralPath $exe -PathType Leaf) {
    try {
        [IO.File]::Replace($candidate, $exe, $previous)
    } catch [IO.IOException] {
        throw "The candidate is staged at $candidate. The executable could not be replaced. If OBAD-CAM is open, close it and run this script with -ActivatePending. $($_.Exception.Message)"
    }
} else {
    [IO.File]::Move($candidate, $exe)
}
foreach ($notice in $notices) {
    Remove-Item -LiteralPath (Join-Path $pending $notice)
}
Remove-Item -LiteralPath $pending

$shortcutPath = Join-Path $desktop 'OBAD-CAM.lnk'
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $InstallDir
$shortcut.IconLocation = "$exe,0"
$shortcut.Description = 'OBAD-CAM'
$shortcut.WindowStyle = 1
$shortcut.Save()
# Keep the canonical shortcut while retiring older OBAD-CAM shortcuts.
Get-ChildItem -LiteralPath $desktop -Filter 'OBAD-CAM*.lnk' -File |
    Where-Object { $_.FullName -ne $shortcutPath } | Remove-Item -Force

$links = @(Get-ChildItem -LiteralPath $desktop -Filter 'OBAD-CAM*.lnk' -File)
if ($links.Count -ne 1) { throw "expected exactly one OBAD-CAM shortcut, found $($links.Count)" }
$check = $shell.CreateShortcut($shortcutPath)
if ($check.TargetPath -ne $exe) { throw "shortcut target is '$($check.TargetPath)', expected '$exe'" }
if ($check.WorkingDirectory -ne $InstallDir) { throw "shortcut working directory is '$($check.WorkingDirectory)', expected '$InstallDir'" }

Write-Host ''
Write-Host "executable:      $exe"
if (Test-Path -LiteralPath $previous) { Write-Host "rollback:        $previous" }
Write-Host "desktop shortcut: $shortcutPath"
Write-Host 'launch manually from the shortcut; this script does not start the application.'
Write-Host 'status:          development payload only; the release branding gate still blocks distribution.'
