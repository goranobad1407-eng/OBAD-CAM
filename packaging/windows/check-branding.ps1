# Windows distribution branding gate for OBAD-CAM.
#
# Checks the actual payload that would be shipped (the installed folder or a staging folder), not
# only the source tree. It is deliberately independent of the MSI build: call it on the files that
# would be packaged.
#
# Usage:
#   pwsh -NoProfile -File packaging/windows/check-branding.ps1 -Payload <dir> -Mode Release
#   pwsh -NoProfile -File packaging/windows/check-branding.ps1 -Payload <dir> -Mode Development
#
# Release mode is the shipping gate. Development mode is for a local test install: it still checks
# metadata, the subsystem, updater URLs and payload file names, but reports the known compiled
# interface-icon blocker as a warning. It never turns that blocker into permission to distribute.
param(
    [Parameter(Mandatory)][string] $Payload,
    [ValidateSet('Release', 'Development')][string] $Mode = 'Release'
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$failures = [Collections.Generic.List[string]]::new()
$warnings = [Collections.Generic.List[string]]::new()
function Fail([string] $message) { $script:failures.Add($message) }
function Warn([string] $message) { $script:warnings.Add($message) }
function U16([byte[]] $bytes, [int] $at) {
    if ($at -lt 0 -or $at + 2 -gt $bytes.Length) { throw 'truncated PE' }
    [BitConverter]::ToUInt16($bytes, $at)
}
function U32([byte[]] $bytes, [int] $at) {
    if ($at -lt 0 -or $at + 4 -gt $bytes.Length) { throw 'truncated PE' }
    [BitConverter]::ToUInt32($bytes, $at)
}

$root = (Resolve-Path -LiteralPath $Payload).Path
if (!(Test-Path -LiteralPath $root -PathType Container)) { throw "payload is not a directory: $root" }
$exe = Join-Path $root 'OBAD-CAM.exe'

# 1. The payload must have exactly the independent executable name.
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { Fail "missing $exe (the payload must contain OBAD-CAM.exe)" }
if (Test-Path -LiteralPath (Join-Path $root 'solidcraft.exe')) { Fail 'payload contains the internal solidcraft.exe; the shipped executable must be OBAD-CAM.exe' }
$otherExes = @(Get-ChildItem -LiteralPath $root -Recurse -File -Filter '*.exe' | Where-Object { $_.FullName -ne $exe })
if ($otherExes.Count -gt 0) { Fail "payload contains unexpected executable(s): $($otherExes.Name -join ', ')" }

# 2. Windows metadata: the product identity, not the internal crate name, is what users see.
if (Test-Path -LiteralPath $exe) {
    $vi = (Get-Item -LiteralPath $exe).VersionInfo
    if ($vi.ProductName -ne 'OBAD-CAM') { Fail "ProductName is '$($vi.ProductName)', expected 'OBAD-CAM'" }
    if ($vi.CompanyName -notlike 'OBAD-CAM*') { Fail "CompanyName is '$($vi.CompanyName)', expected OBAD-CAM contributors" }
    if ($vi.FileDescription -notlike 'OBAD-CAM*') { Fail "FileDescription is '$($vi.FileDescription)', expected OBAD-CAM" }
    if ($vi.OriginalFilename -ne 'solidcraft.exe') { Warn "OriginalFilename is '$($vi.OriginalFilename)' (internal name may remain solidcraft.exe)" }

    # 3. No visible console window: a GUI-subsystem executable (2), not a console one (3).
    try {
        $bytes = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $exe))
        if ((U16 $bytes 0) -ne 0x5A4D) { throw 'not an executable' }
        $pe = U32 $bytes 0x3C
        if ((U32 $bytes $pe) -ne 0x4550) { throw 'missing PE signature' }
        $subsystem = U16 $bytes ($pe + 0x5C)
        if ($subsystem -ne 2) { Fail "PE subsystem is $subsystem, expected 2 (Windows GUI); a shortcut would show a console window" }
    } catch { Fail "cannot read PE subsystem: $_" }

    try {
        & (Join-Path $PSScriptRoot 'check-icon.ps1') -Path $exe | Out-Host
    } catch { Fail "embedded application icon check failed: $_" }
}

# 4. No inherited SolidCraft update/download feed in the payload.
$forbiddenUrls = @(
    'tangency-labs/solidcraft/releases',
    'bherbruck/solidcraft/releases',
    'api.github.com/repos/tangency-labs/solidcraft/releases',
    'api.github.com/repos/bherbruck/solidcraft/releases',
    'github.com/tangency-labs/solidcraft/releases',
    'github.com/bherbruck/solidcraft/releases'
)
$latin1 = [Text.Encoding]::GetEncoding(28591)
foreach ($file in Get-ChildItem -LiteralPath $root -Recurse -File) {
    $text = if ($file.Extension -in @('.exe', '.dll')) { $latin1.GetString([IO.File]::ReadAllBytes($file.FullName)) } else { Get-Content -LiteralPath $file.FullName -Raw }
    foreach ($url in $forbiddenUrls) {
        if ($text.Contains($url)) { Fail "$($file.Name) contains the inherited update URL '$url'" }
    }
}

# 5. Protected SolidCraft files must not be in the payload. Notices and licences are not assets.
$protectedPath = '(?i)(^|[\\/])(assets[\\/](icons[\\/]app|branding[\\/]solidcraft)|docs[\\/]screenshots)([\\/]|$)|(^|[\\/])(SolidCraft|solidcraft)[^\\/]*\.(ico|png|icns|svg)$'
foreach ($file in Get-ChildItem -LiteralPath $root -Recurse -File) {
    $relative = $file.FullName.Substring($root.Length).TrimStart('\', '/')
    if ($relative -match 'ATTRIBUTION\.md$') { continue }
    if ($relative -match $protectedPath) { Fail "payload contains protected brand/interface asset: $relative" }
}

# 6. Required notices travel with the executable.
foreach ($name in @('LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'THIRD-PARTY-LICENSES.txt', 'ATTRIBUTION.md', 'LICENSE-BRAND')) {
    $path = Join-Path $root $name
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) { Fail "missing required notice: $name" }
    elseif ((Get-Item -LiteralPath $path).Length -eq 0) { Fail "empty required notice: $name" }
}

# 7. Compiled interface artwork. The SVG masters in crates/look/icons/design/svg whose
#    ATTRIBUTION.md row names LICENSE-BRAND are not licensed for use in another product
#    (LICENSE-BRAND 3a). They are compiled into the application, so a payload scan of files
#    alone cannot clear them.
$brandIconRows = @(Select-String -Path (Join-Path $repo 'ATTRIBUTION.md') -Pattern '^\|\s*crates/look/icons/design/svg/[^|]+\|[^|]*\|[^|]*\|\s*SolidCraft Brand Licence' -ErrorAction SilentlyContinue)
if ($brandIconRows.Count -gt 0) {
    $message = "$($brandIconRows.Count) SolidCraft brand-licensed interface icon master(s) are compiled into the application; LICENSE-BRAND 3a requires written permission or replacement before distribution"
    if ($Mode -eq 'Release') { Fail $message } else { Warn $message }
}

# 8. The source packaging identity must still point at OBAD-CAM artwork, not the upstream icon.
$build = Get-Content -LiteralPath (Join-Path $repo 'apps/solidcraft/build.rs') -Raw
if ($build -notmatch 'assets/branding/obad-cam/obad-cam\.ico') { Fail 'apps/solidcraft/build.rs does not use the OBAD-CAM executable icon' }
$ours = Join-Path $repo 'assets/branding/obad-cam/obad-cam.ico'
$upstream = Join-Path $repo 'assets/icons/app/windows/exports/solidcraft-executable.ico'
if (!(Test-Path -LiteralPath $ours)) { Fail 'missing assets/branding/obad-cam/obad-cam.ico' }
elseif (Test-Path -LiteralPath $upstream) {
    $ourHash = (Get-FileHash -LiteralPath $ours -Algorithm SHA256).Hash
    $upstreamHash = (Get-FileHash -LiteralPath $upstream -Algorithm SHA256).Hash
    if ($ourHash -eq $upstreamHash) { Fail 'OBAD-CAM executable icon is byte-identical to the SolidCraft icon' }
}

Write-Host "Windows branding gate ($Mode) on $root"
foreach ($warning in $warnings) { Write-Host "WARN  $warning" -ForegroundColor Yellow }
if ($failures.Count -gt 0) {
    foreach ($failure in $failures) { Write-Host "FAIL  $failure" -ForegroundColor Red }
    throw "$($failures.Count) Windows branding gate failure(s); this payload must not be published"
}
Write-Host "PASS  Windows branding gate: metadata, GUI subsystem, updater URLs, payload assets and notices" -ForegroundColor Green
Write-Host "Release status: $(if ($Mode -eq 'Release') { 'release gate passed' } else { 'development payload only; the release gate has known warnings' })"
