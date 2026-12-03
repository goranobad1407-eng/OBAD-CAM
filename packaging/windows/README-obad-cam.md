# OBAD-CAM Windows packaging

## Local development deployment

```powershell
pwsh -NoProfile -File packaging/windows/deploy-obad-cam.ps1
```

This builds `solidcraft.exe` if needed, installs it as
`%LOCALAPPDATA%\Programs\OBAD-CAM\OBAD-CAM.exe`, converts a Debug build to the Windows GUI
subsystem (no console window), copies the licences/notices, runs the branding gate in
Development mode and creates exactly one `OBAD-CAM.lnk` on the desktop reported by Windows.
It never launches the application.

Use `-Configuration Release` for a release build; Release already has the GUI subsystem.
`-Jobs N` limits Cargo parallelism (default 4) so other work on the machine is not starved.

## Branding gate

```powershell
# Shipping gate: fails while protected compiled artwork remains.
pwsh -NoProfile -File packaging/windows/check-branding.ps1 `
  -Payload "$env:LOCALAPPDATA\Programs\OBAD-CAM" -Mode Release

# Development payload: same payload checks, known compiled-icon blocker is a warning.
pwsh -NoProfile -File packaging/windows/check-branding.ps1 `
  -Payload "$env:LOCALAPPDATA\Programs\OBAD-CAM" -Mode Development
```

The gate checks the real payload, not the source tree: `OBAD-CAM.exe`, PE version metadata,
GUI subsystem, embedded icon, SolidCraft update/release URLs, protected asset filenames and
required notices. It also audits the compiled icon set. Release mode currently fails because
428 SolidCraft brand-licensed interface icon masters are compiled into the application
(`LICENSE-BRAND` 3a). Do not publish an installer until that is resolved or written permission
is obtained. See `docs/OBAD-CAM-BRANDING.md` and `docs/OBAD-CAM-LICENSE-AUDIT.md`.

## MSI

The inherited WiX definition has OBAD-CAM identity (`assets/platforms/windows/solidcraft.wxs`
and its `.wxl`/registry includes), but no MSI is built or published in this phase. The MSI
build must run the release gate on its payload first. The inherited automatic release workflow
is disabled in the fork.
