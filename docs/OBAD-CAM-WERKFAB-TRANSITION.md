# WerkFab transition and licensing analysis

[WerkFab](https://github.com/vbleich-lab/WerkFab) is a CAD/CAM reference for **features**,
not a source of code for OBAD-CAM. This document records what may be learned from its public
documentation and where a licensing decision is required.

## What WerkFab is

From its public README (user-facing documentation, not implementation source):

- A parametric CAD/CAM application with sketches, a timeline, assemblies, drawings and
  rendering, plus integrated CAM.
- CAM includes setups, stock and fixtures, 2D/2.5D/3D milling, drilling and hole
  recognition, 3+2 and 4-axis machining, turning with live tools, simulation, NC checking,
  tool libraries, and postprocessors for Heidenhain Klartext, Fanuc, Sinumerik, Okuma,
  LinuxCNC, GRBL and others.
- Implemented mainly in JavaScript ES modules and Electron, with OpenCascade through
  replicad/WebAssembly and an experimental Rust kernel.
- Licensed **GPL-3.0-or-later**. Its README explicitly warns that NC programs must be dry-run
  and independently verified, and that posts have not run on real machines.

## Licensing finding

| Item | WerkFab | SolidCraft / OBAD-CAM |
|---|---|---|
| Application licence | GPL-3.0-or-later | MIT OR Apache-2.0 |
| Kernel | OpenCascade (LGPL) via WebAssembly; experimental Rust | `solidcore` (Apache-2.0), vendored |
| Frontend | JavaScript/Electron | Rust/egui |
| GPL compatibility | — | Project rules forbid GPL/LGPL/AGPL code, including reading it |

Consequences:

1. WerkFab source **must not** be copied, translated, mechanically ported, or used as a
   reference implementation. Translating JavaScript to Rust is a derivative work and does
   not remove GPL obligations.
2. The SolidCraft rules also forbid reading GPL implementation source while working under
   this project. Only public user-facing documentation, screenshots' described behaviour
   and public format/control specifications may inform an independent design.
3. Importing a GPL crate or vendoring GPL code would make OBAD-CAM distributions subject to
   GPL-3.0. That contradicts the current MIT/Apache project and its dependency policy.
4. The SolidCraft name/logo licence (`LICENSE-BRAND`) is separate; it does not grant rights
   to WerkFab material either.

## Clean-room process for manufacturing work

Allowed:

- Read public feature lists, user manuals, tutorials, release notes and control programming
  manuals (FANUC, Heidenhain, ISO).
- Write independent Rust specifications, data models and algorithms from first principles,
  geometry textbooks and public standards.
- Use open, permissively licensed numerical/geometry libraries already allowed by the
  project (`deny.toml`).
- Test against parts whose expected result is computed analytically or by an independent
  permissive tool.

Forbidden:

- Reading WerkFab `.js`/`.cps` implementation files or its postprocessor source.
- Copying comments, identifiers, postprocessor templates, UI text or presets.
- "Translating" an algorithm line by line.
- Importing GPL code behind a feature flag or as a separate binary without an explicit
  project licensing decision.

If an engineer has seen GPL implementation source, that person should not implement the
corresponding OBAD-CAM module; use a separate clean-room implementer and review.

## Feature-to-Rust mapping

| WerkFab capability (documented) | OBAD-CAM requirement | Status |
|---|---|---|
| CAD sketches, timeline, assemblies, drawings | Already provided by the SolidCraft foundation | **Existing, verified by upstream tests** |
| Setups, stock, WCS, fixtures, 3+2 | New Rust data model and document features | Required new |
| 2D/2.5D facing, contour, pocket, slot, engrave, chamfer | New Rust algorithms over exact B-rep | Required new |
| 3D adaptive/parallel/contour/scallop/rest | New Rust algorithms | Required new |
| Drilling and hole recognition | New Rust recognition + tool assignment | Required new |
| Turning roughing/finishing/grooving/threading | New Rust turning module | Required new |
| Live tooling / C-axis | Future interface extension | Unverified, later |
| Tool/holder library and cutting data | New Rust model + persistence | Required new |
| Simulation, stock removal, collision/gouge, time | New Rust simulator | Required new |
| NC editor/backplot | New UI over toolpaths and NC IR | Required new |
| Heidenhain/Fanuc posts and cycles | Original Rust postprocessors from public manuals | Required new, unverified |
| More controls (Sinumerik, Okuma, LinuxCNC, GRBL) | Extensible post trait, added later | Documented-only in WerkFab |
| Python/JS scripting, `adsk` compatibility | Not part of OBAD-CAM | Rejected: no new JS/Python CAM engine |
| Browser/Electron packaging | Not part of OBAD-CAM desktop | Rejected: Rust native app |

No WerkFab feature is considered "available" in OBAD-CAM merely because it is documented
there. Each needs its own Rust implementation and validation.

## Licensing alternatives (decision required)

| Option | Effect | Assessment |
|---|---|---|
| **A. Keep OBAD-CAM MIT/Apache and implement CAM independently** | Preserves upstream compatibility, commercial freedom and the project's GPL ban | **Recommended.** All work in this session assumes A. |
| B. Isolate a GPL component behind a process boundary | Would still require distributing GPL source and a compliance review; may taint the combined work | Not recommended; requires explicit maintainer/legal decision and probably a product split |
| C. Relicense all of OBAD-CAM under GPL-3.0 | Permits GPL reuse but ends permissive distribution and conflicts with the inherited project rules | Only with explicit written decision by the project owner; not assumed here |
| D. Obtain a separate permissive licence from WerkFab's author | Would allow reuse if granted in writing | Would require verified written permission; not assumed |

**Decision point:** before any GPL code, crate, postprocessor template or documentation text
is imported, the project owner must choose A/B/C/D in writing. This repository currently
chooses **A**: no GPL material enters the tree.

## Transition phases

1. **Foundation (this session):** branding, upstream sync, architecture and licence audit.
   No CAM algorithms, no NC output, no installer release.
2. **Seam:** `obad-cam-core` types plus one persistent `cam.setup.create` command.
3. **First usable milling subset:** facing, 2D contour, drilling, with analytic tests and a
   simulation check.
4. **First postprocessors:** FANUC and Heidenhain, labelled experimental until machine dry
   runs; NC output remains unverified.
5. **Broader milling/turning**, then simulation and post extensibility.
6. **Release gate:** branding audit complete, updater and signing verified, CAM validation
   evidence published, and every NC limitation stated in the UI.

## Safety statement for all phases

Every generated NC program is a draft. It must be verified in an external simulator and by a
dry run on the actual machine (single block, reduced rapid, safe Z, first in air), with the
operator confirming work offsets, tool lengths, fixtures and machine limits. OBAD-CAM's own
simulation does not replace that check and comes with no warranty.
