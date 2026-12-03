# OBAD-CAM Windows packaging

## Local development deployment

```powershell
pwsh -NoProfile -File packaging/windows/deploy-obad-cam.ps1
```

This runs an incremental Cargo build of `solidcraft.exe` with timing output, installs it as
`%LOCALAPPDATA%\Programs\OBAD-CAM\OBAD-CAM.exe`, converts a Debug build to the Windows GUI
subsystem (no console window), copies the licences/notices, runs the branding gate in
Development mode and creates exactly one `OBAD-CAM.lnk` on the desktop reported by Windows.
It never launches the application.

Use `-Configuration Release` for a release build; Release already has the GUI subsystem.
`-Jobs N` limits Cargo parallelism (default 4) so other work on the machine is not starved.
Use `-SkipBuild` only with a verified binary already in the selected target directory.
The script validates a staged payload before replacing the installed executable. The last
installed executable is retained alongside it as `OBAD-CAM.exe.previous`. If Windows
holds the installed file open, the candidate stays in `.pending`. Close OBAD-CAM and rerun
the script with `-ActivatePending` to validate and install the staged candidate without rebuilding.

### Local development builds

Keep the existing `target` directory and the workspace's standard Cargo profile. A profile or
linker change can make Cargo rebuild the dependency graph and keep a second set of artifacts.
The default dev profile already uses level 1 optimisation and line tables for workspace crates,
and level 2 optimisation without debug info for dependencies. The release build keeps its
existing settings.

- Use `cargo test --locked -j 4 -p obad-cam-core --lib --timings` for setup and stock logic.
  This builds the independent CAM crate without the app, UI, document or modelling kernel.
- Use `cargo check --locked -j 4 -p solidcraft-ui-egui --lib --timings` while changing the
  UI. For behaviour checks, run `cargo test --locked -j 4 -p solidcraft-ui-egui --lib cam_workspace_tests`
  once the change is ready. The filter selects tests at runtime. It still links the whole UI
  unit-test binary, so prefer `cargo check` for routine edits.
- Run the deployment script once the focused checks pass. Its Cargo timing report lives under
  `target/cargo-timings`. Keep Cargo build and maintenance commands serial on this target.
- For disk maintenance, inspect `target/debug/deps`, `target/debug/incremental` and available
  space first. Retire only confirmed obsolete artifacts after Cargo exits. Keep reusable
  dependency and incremental artifacts for the next build.

For short iterations in the CAM core, these per-invocation options affect only that crate:

```powershell
cargo test --locked -j 4 -p obad-cam-core --lib --timings `
  --config 'profile.dev.package.obad-cam-core.opt-level=0' `
  --config 'profile.dev.package.obad-cam-core.debug=false'
```

In the Windows M3.1 run on a 12-thread Ryzen 5 3600, the eight core tests took
5.25 seconds wall time with the default profile and 1.78 seconds with these overrides.
One full UI test build with the previous incremental cache removed took 41 minutes.
Cargo reported 10 minutes for the document crate, 17 minutes for the engine and 22 minutes
for the UI test binary, with overlapping work. Rebuilding after a test-only edit took
15 minutes with cached dependencies. The eight UI regressions ran in about one second.
The deployment uses the standard interactive CAD optimisation and linker settings.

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
