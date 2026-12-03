# Build (if needed) and deploy a local OBAD-CAM Windows desktop installation, then create exactly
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
    [switch] $SkipBuild
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$config = $Configuration.ToLowerInvariant()
$source = Join-Path $repo "target\$config\solidcraft.exe"
if (!(Test-Path -LiteralPath $source -PathType Leaf)) {
    if ($SkipBuild) { throw "missing $source and -SkipBuild was given" }
    Write-Host "building target\$config\solidcraft.exe with -j $Jobs"
    & cargo build --locked -j $Jobs -p solidcraft
    if ($LASTEXITCODE -ne 0) { throw "cargo build exited with $LASTEXITCODE" }
}
if (!(Test-Path -LiteralPath $source -PathType Leaf)) { throw "build did not produce $source" }

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
$exe = Join-Path $InstallDir 'OBAD-CAM.exe'
Copy-Item -LiteralPath $source -Destination $exe -Force

# Debug builds are compiled as console programs for developer output. The deployed copy is a GUI
# program so a desktop shortcut never opens a console window. Release builds already carry
# `windows_subsystem = "windows"` (apps/solidcraft/src/main.rs) and do not need this step.
if ($Configuration -eq 'Debug') {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vs = if (Test-Path -LiteralPath $vswhere) {
        (& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1)
    } else { $null }
    $editbin = if ($vs) {
        Get-ChildItem -LiteralPath (Join-Path $vs 'VC\Tools\MSVC') -Recurse -Filter editbin.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match 'Hostx64\\x64\\editbin\.exe$' } | Select-Object -First 1 -ExpandProperty FullName
    } else { $null }
    if (!$editbin) { throw 'editbin.exe was not found; install the MSVC x64 build tools or deploy a Release build' }
    & $editbin /SUBSYSTEM:WINDOWS $exe | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "editbin exited with $LASTEXITCODE" }
}

foreach ($notice in @('LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'THIRD-PARTY-LICENSES.txt', 'ATTRIBUTION.md', 'LICENSE-BRAND')) {
    $from = Join-Path $repo $notice
    if (!(Test-Path -LiteralPath $from)) { throw "missing repository notice: $notice" }
    Copy-Item -LiteralPath $from -Destination (Join-Path $InstallDir $notice) -Force
}

# The gate inspects the actual installed payload, including the PE subsystem and metadata.
& (Join-Path $PSScriptRoot 'check-branding.ps1') -Payload $InstallDir -Mode Development

$desktop = [Environment]::GetFolderPath('Desktop')
if (!(Test-Path -LiteralPath $desktop -PathType Container)) { throw "Windows did not report a desktop folder: $desktop" }
# Exactly one OBAD-CAM shortcut: remove only our own previous shortcut(s), never other files.
Get-ChildItem -LiteralPath $desktop -Filter 'OBAD-CAM*.lnk' -File -ErrorAction SilentlyContinue | Remove-Item -Force
$shortcutPath = Join-Path $desktop 'OBAD-CAM.lnk'
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $InstallDir
$shortcut.IconLocation = "$exe,0"
$shortcut.Description = 'OBAD-CAM'
$shortcut.WindowStyle = 1
$shortcut.Save()

$links = @(Get-ChildItem -LiteralPath $desktop -Filter 'OBAD-CAM*.lnk' -File)
if ($links.Count -ne 1) { throw "expected exactly one OBAD-CAM shortcut, found $($links.Count)" }
$check = $shell.CreateShortcut($shortcutPath)
if ($check.TargetPath -ne $exe) { throw "shortcut target is '$($check.TargetPath)', expected '$exe'" }
if ($check.WorkingDirectory -ne $InstallDir) { throw "shortcut working directory is '$($check.WorkingDirectory)', expected '$InstallDir'" }

Write-Host ''
Write-Host "executable:      $exe"
Write-Host "desktop shortcut: $shortcutPath"
Write-Host 'launch manually from the shortcut; this script does not start the application.'
Write-Host 'status:          development payload only; the release branding gate still blocks distribution.'
