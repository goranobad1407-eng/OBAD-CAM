# OBAD-CAM branding audit

Status of the independent product identity. This file is the release gate: **no OBAD-CAM
installer is published until the "Requires replacement" items below are resolved.**

## Implemented in this foundation

| Surface | Location | Behaviour |
|---|---|---|
| Window title | `apps/solidcraft/src/main.rs`, `crates/ui-egui/src/documents.rs` | `OBAD-CAM`, and `<design> — OBAD-CAM` |
| Application bar / splash | `crates/ui-egui/src/{toolbar,view_windows,starting}.rs` | `brand::PRODUCT_NAME` |
| About window | `crates/ui-egui/src/help.rs`, `crates/theme/src/brand.rs` | `About OBAD-CAM`, OBAD-CAM description, upstream credit |
| Window app id | `crates/theme/src/brand.rs` | `io.obadcam.ObadCam` (Linux Flatpak and macOS bundle ids still upstream, see below) |
| Settings folder | `apps/solidcraft/src/main.rs` | eframe storage `OBAD-CAM` |
| Data / cache / recovery | `crates/engine/src/recovery.rs` | `%LOCALAPPDATA%\OBAD-CAM`, macOS `OBAD-CAM`, `obad-cam` on Linux |
| Application icon and app bar mark | `crates/viewport/src/app_icon.rs`, `crates/look/src/glyphs.rs` | Original OBAD-CAM chamfered four-segment ring; no SolidCraft faces |
| Committed package icon | `assets/branding/obad-cam/obad-cam.ico`, `obad-cam-256.png` | Generated from the code mark by `crates/viewport/examples/export_icon.rs` |
| Windows executable metadata | `apps/solidcraft/build.rs` | Company `OBAD-CAM contributors`, Product/Description `OBAD-CAM`, new icon; `solidcraft.exe` stays the internal filename |
| Windows installer identity | `assets/platforms/windows/solidcraft.wxs`, `.en-us.wxl`, `-registry.wxi` | Package `OBAD-CAM`, new UpgradeCode `259A04FB-15C1-4805-B909-ACF6FB0F6848`, `Program Files\OBAD-CAM`, Start-menu shortcut `OBAD-CAM`, `Software\OBAD-CAM` |
| Update feed | `crates/ui-egui/src/update.rs`, `crates/theme/src/brand.rs` | Checks only `goranobad1407-eng/OBAD-CAM`; SolidCraft release URLs are rejected |
| README | `README.md` | OBAD-CAM mark, no upstream download badges, explicit "no installer yet" warning |
| About labels | `assets/locales/pending/obad-cam-brand.json` | English and Croatian labels ready for catalogue merge |

Internal `solidcraft*` crate, package, binary, file-extension and schema names are kept on
purpose so upstream merges stay small and designs remain compatible.

## Brand licence boundary

SolidCraft's `LICENSE-BRAND` covers the SolidCraft name, logo, app icon and brand kit
(`assets/branding`, `assets/icons/app`) and the designated interface icon artwork whose
`ATTRIBUTION.md` row names `LicenseRef-SolidCraft-Brand`. The MIT/Apache licences grant no
trademark rights. OBAD-CAM must therefore not use that material as its own identity.

The new application mark and the new README icon are original OBAD-CAM artwork, listed in
`attribution/pending/obad-cam-brand.md`. They were drawn for this fork; no SolidCraft brand
file was copied or modified to make them.

## Requires replacement before an installer release

The upstream artwork is still present in the tree for merge compatibility. It is **not**
used by the branded window or the new package icon, but it must be audited or removed from
any distributed OBAD-CAM package:

| Asset | Why it is protected | Planned action |
|---|---|---|
| `assets/branding/solidcraft-*` | SolidCraft name/logo brand kit | Remove from OBAD-CAM release payloads; keep for upstream merges or replace with OBAD-CAM kit |
| `assets/icons/app/**` | SolidCraft app icons (Windows, macOS, Linux, Flatpak, Snap) | Replace with OBAD-CAM exports for macOS/Linux packaging |
| `crates/look/icons/design/svg/**` rows under `LicenseRef-SolidCraft-Brand` | Designated interface icon artwork | Audit rows; replace protected masters or obtain written permission |
| `docs/screenshots/**`, README media, `docs/book` images | Screenshots of the SolidCraft-branded UI | Re-shoot with OBAD-CAM branding before publishing product documentation |
| `assets/platforms/macos/Info.plist.in`, `assets/platforms/linux/**`, Flatpak/Snap manifests | Upstream French names, icons, app id and desktop files | Brand for macOS/Linux before those packages are built |
| `assets/platforms/windows/solidcraft.wxs` component IDs and `solidcraft://` scheme | Internal IDs are intentionally stable | Keep internal IDs; decide whether to add an `obadcam://` scheme in a later format-compatible change |

The presence of these files in the source repository is not permission to redistribute them
as OBAD-CAM branding. Release artifacts must be checked, not only the working tree.

## Windows identity details

- The MSI's `UpgradeCode` is new, so OBAD-CAM does not silently replace an installed
  SolidCraft and SolidCraft does not replace OBAD-CAM. Existing SolidCraft installs are
  not upgraded into OBAD-CAM.
- The installed executable is still `solidcraft.exe` (internal name) but Explorer's Details
  tab, Product Name, Company Name and the shortcut read OBAD-CAM.
- The updater looks for `Software\OBAD-CAM` when detecting the MSI install folder.
- Release assets keep internal `solidcraft-*` filenames until the release workflow is
  rebranded; they are served only from OBAD-CAM's repository and the updater accepts only
  that repository.

## Release automation disabled in the fork

`.github/workflows/release.yml` no longer runs on a schedule or on a `release` branch push.
The inherited nightly built and published SolidCraft-identified packages, which must not be
distributed as OBAD-CAM. Releases can only be started manually now, and must stay disabled
until the audit, an OBAD-CAM release workflow and signing are ready. Other inherited
workflows that push or deploy (generated files, Pages, Snap, PyPI) need repository secrets
and/or Pages configuration that this fork does not have; do not enable them before the
branding work is complete.

## Windows development deployment and release gate

`packaging/windows/deploy-obad-cam.ps1` creates a local development payload under
`%LOCALAPPDATA%\Programs\OBAD-CAM`:

- copies the built app to `OBAD-CAM.exe` (the internal Cargo binary stays `solidcraft.exe`);
- converts a Debug build to the Windows GUI subsystem with the MSVC `editbin` tool, so the
  shortcut never opens a console window;
- copies the required licences and notices next to the executable;
- runs `packaging/windows/check-branding.ps1 -Mode Development`;
- resolves the desktop through `[Environment]::GetFolderPath('Desktop')` and creates exactly
  one `OBAD-CAM.lnk` with the install folder as its working directory.

`packaging/windows/check-branding.ps1 -Mode Release` is the shipping gate. It checks the
actual payload's executable name, PE version metadata, GUI subsystem, embedded icon,
SolidCraft release/update URLs, protected asset filenames and required notices. It also audits
the compiled icon set: **428 SVG masters under `crates/look/icons/design/svg` are compiled into
the application and are SolidCraft Brand Material under `LICENSE-BRAND` 3a**. The release gate
therefore **fails today** and no installer may be published. The development deployment is a
local test install, not a release.

Replacing those 428 compiled icon masters, or obtaining written permission from the SolidCraft
maintainers, is the remaining hard branding blocker for Windows distribution.

## Asset classes for the Windows target

| Class | Examples | State |
|---|---|---|
| Original upstream assets retained in Git history | `assets/icons/app/**`, `assets/branding/solidcraft-*`, screenshots, `docs/design/**` | Present for upstream compatibility; not used by the branded window or the new executable icon |
| Development-only assets | docs screenshots, mockups, upstream icon exports | Not copied into the Windows payload |
| Compiled into the application | OBAD-CAM app mark (new, MIT/Apache); 428 SolidCraft brand-licensed SVG interface masters | The app mark is cleared; the 428 icons block release under `LICENSE-BRAND` 3a |
| Included in the development Windows payload | `OBAD-CAM.exe`, `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `THIRD-PARTY-LICENSES.txt`, `ATTRIBUTION.md`, `LICENSE-BRAND` | Local test install only; Release gate fails until the compiled icon row is resolved |

## Remaining work

1. Replace or remove every protected asset row above and re-run the asset audit.
2. Re-shoot documentation screenshots against a branded build.
3. Brand macOS (`Info.plist`, bundle name, icon, notarization identity) and Linux
   (desktop entry, AppStream, Flatpak/Snap id) packages, or stop shipping those targets.
4. Decide whether `io.tangencylabs.solidcraft` remains the Flatpak id (it currently does)
   or migrates with a documented compatibility shim.
5. Add an automated release check that fails if protected brand files are inside the
   installer payload.
6. Only then publish an OBAD-CAM release and enable self-update confidence.
