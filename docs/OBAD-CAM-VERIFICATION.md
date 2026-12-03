# OBAD-CAM verification record

Date: 2026-12-03. Baseline product `main`: `9884e03fd3b50e85ea1d43ccefc26866c27daf22`.
Upstream baseline: `ba0189f952e1c9165557c3a3623f53a75763655c` (SolidCraft 0.54.0).

## Windows desktop

| Check | Command | Result |
|---|---|---|
| Application build (cached/incremental) | `cargo build --locked -j 4 -p solidcraft` | PASS, 4m 32s |
| Branded version | `target\debug\solidcraft.exe --version` | `OBAD-CAM 0.54.0` |
| PE metadata | `(Get-Item ...).VersionInfo` | `ProductName=OBAD-CAM`, `CompanyName=OBAD-CAM contributors`, `FileDescription=OBAD-CAM, parametric CAD/CAM` |
| Embedded icon | `packaging/windows/check-icon.ps1` | PASS, 9 images, 1 group |
| GUI subsystem | PE optional-header field | `2` (Windows GUI), no console window |
| Shortcut count | desktop `OBAD-CAM*.lnk` | exactly 1 |
| Shortcut target | `WScript.Shell` readback | `%LOCALAPPDATA%\Programs\OBAD-CAM\OBAD-CAM.exe` |
| Shortcut working directory | `WScript.Shell` readback | `%LOCALAPPDATA%\Programs\OBAD-CAM` |

The application was not launched: the user performs the visual inspection. The Debug build is
a console program, so the deployment script converts the installed copy to the GUI subsystem
with the MSVC `editbin` tool. Release builds already compile with
`windows_subsystem = "windows"`.

## Targeted tests

| Command | Result |
|---|---|
| `cargo test --locked -p solidcraft-theme` | PASS, 23 |
| `cargo test --locked -p solidcraft-viewport app_icon` | PASS, 2 |
| `cargo test --locked -p solidcraft-ui-egui window_title` | PASS, 4 |
| `cargo test --locked -p solidcraft-ui-egui --lib update::tests` | PASS, 62 |
| `cargo check --locked -j 4 -p solidcraft-ui-egui --test plugin_resource_preferences` | PASS, 4m 37s (cold check) |
| `cargo check --locked -j 4 -p solidcraft-ui-egui --test stand_up_offer` | PASS |
| `cargo check --locked -j 4 -p solidcraft-ui-egui --test joint_move_render` | PASS |
| `cargo xtask lists` | PASS |
| `cargo xtask assets` | PASS, 1357 files attributed |
| `cargo xtask layers` | PASS, 62 crates |
| `cargo xtask licences --check` | PASS |

## Earlier integration-test failures

The previous session reported errors in `plugin_resource_preferences.rs` (`SelectionMode`,
`PanelData`, `UiValue`), `stand_up_offer.rs` (`dist`) and a rustc
`STATUS_STACK_BUFFER_OVERRUN`.

Findings:

- `git diff ba0189f952 --` those three test files is empty. OBAD-CAM did not modify them.
- Each failing integration-test target compiles successfully now:
  `cargo check --test plugin_resource_preferences`, `--test stand_up_offer` and
  `--test joint_move_render` all pass against the current tree.
- The library updater tests pass 62/62 with `--lib`.
- The reported rustc `STATUS_STACK_BUFFER_OVERRUN` did not reproduce.

Conclusion: **not confirmed as an upstream defect and not caused by a source change in those
files.** The most likely cause is a stale/partial build state: the earlier session used a
pipeline that could stop a cargo child early (`Select-Object -First`) and one rustc process
crashed during a large test-target rebuild. The exact trigger is not proven; resource pressure
or a compiler transient remains possible. No upstream test or component was changed to hide
the failures. This session uses live output and `-j 4`, and the targets pass.

## Build resources

- No `cargo clean` was run.
- All builds reuse `B:\OBAD-CAM\target`; no duplicate target directory was created.
- Heavy Cargo commands are serialized; the maintenance commands default to `-j 4`
  (`cargo xtask upstream integrate --jobs N`, `deploy-obad-cam.ps1 -Jobs N`).
- The debug app build and cached checks reuse existing dependencies. The last measured app
  build was 4m 32s; the cold integration-test check was 4m 37s; xtask rebuilds took ~30s.
- A Release build has not been produced; the development shortcut uses the verified Debug
  executable with a GUI subsystem patch. This is a resource decision, not a release claim.

## Remaining release blocker

`packaging/windows/check-branding.ps1 -Mode Release` fails by design: 428 SolidCraft
brand-licensed interface icon masters are compiled into the application. No installer is
published. See `docs/OBAD-CAM-BRANDING.md` and `docs/OBAD-CAM-LICENSE-AUDIT.md`.
