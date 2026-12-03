# OBAD-CAM upstream synchronization

OBAD-CAM is a native GitHub fork of
[`tangency-labs/solidcraft`](https://github.com/tangency-labs/solidcraft). The fork
relationship is what lets Git merge future SolidCraft history without rebuilding it.

## Foundation

| Item | Value |
|---|---|
| Fork | `goranobad1407-eng/OBAD-CAM` (`isFork: true`, parent `tangency-labs/solidcraft`) |
| Upstream revision at fork time | `ba0189f952e1c9165557c3a3623f53a75763655c` (2026-12-03 05:28:26 +0000) |
| Product branch | `main` |
| Feature branches | `obad/*` (for example `obad/branding-foundation`) |
| Remotes | `origin` = fork, `upstream` = SolidCraft |

Verify the relationship and remotes before every sync:

```powershell
gh repo view goranobad1407-eng/OBAD-CAM --json isFork,parent,defaultBranchRef
git remote -v
git rev-parse upstream/main
git merge-base --is-ancestor <old-upstream-sha> main
```

`origin` must never point at `tangency-labs/solidcraft`. OBAD-CAM branches are pushed only
to `origin`.

In this clone the `upstream` **push** URL is deliberately set to `no_push`, so an accidental
`git push upstream` fails before reaching SolidCraft. Fetching still works. If a maintainer
explicitly wants to contribute a change upstream, restore the push URL for that operation
only:

```powershell
git remote set-url --push upstream https://github.com/tangency-labs/solidcraft.git
# ... open a pull request through the normal contributor process ...
git remote set-url --push upstream no_push
```

## Source updates are not application updates

| Mechanism | What changes | How it is delivered |
|---|---|---|
| **Upstream source update** | Rust source, kernel, commands, docs merged from `tangency-labs/solidcraft` | Git merge into OBAD-CAM, then an OBAD-CAM build |
| **OBAD-CAM application update** | An installed OBAD-CAM binary | OBAD-CAM's own GitHub releases, checked by the app's updater |

Merging SolidCraft source does **not** install a SolidCraft binary, and installing an
OBAD-CAM release does **not** merge upstream history. The two processes are independent.
See `docs/book/src/guide/updates.md` for the user-facing update behaviour.

## Branch model

- `main` is the OBAD-CAM product branch. It always builds and carries the branding and
  manufacturing work that has passed verification.
- Every change starts on a topic branch named `obad/<topic>`.
- A sync starts on `sync/upstream-YYYYMMDD`, never directly on `main`.
- Tags are OBAD-CAM release tags. Do not reuse SolidCraft tags for OBAD-CAM releases.

## Safe update procedure

1. **Fetch.** `git fetch upstream --prune --no-tags` and record the new `upstream/main` SHA.
2. **Inspect.** List new commits (`git log --oneline main..upstream/main`) and read release
   notes, `docs/compatibility.md`, `docs/formats/`, and changes to files OBAD-CAM owns
   (branding, updater, Windows packaging, manufacturing crates).
3. **Branch.** `git switch -c sync/upstream-YYYYMMDD main`.
4. **Merge.** `git merge --no-ff upstream/main`. Never use `git reset --hard`, force-push,
   or rewrite published history to make a merge disappear.
5. **Resolve.** Keep OBAD-CAM branding and manufacturing changes. Prefer adapting to a
   new upstream extension point over permanently patching upstream internals.
6. **Test.** Run the narrowest useful set first:
   `cargo check --locked -p solidcraft`, the changed crates' tests, and
   `cargo xtask ci` when the change touches shared code. Run OBAD-CAM's identity checks
   (below) whenever branding or packaging files conflict.
7. **Integrate.** Merge the verified sync branch into `main` with a merge commit. Push
   `main` and the sync branch to `origin`; never to `upstream`.

## Recorded revision and automated commands

`docs/OBAD-CAM-UPSTREAM.json` records the SolidCraft commit currently integrated into
OBAD-CAM, its upstream version and when it was recorded. It is the comparison point for the
check command and is updated on the sync branch, not on `main` until that branch is merged.

```powershell
# Read-only detection: fetches upstream/main (no tags), never edits the tree or main.
cargo xtask upstream check
cargo xtask upstream check --json     # machine-readable, used by the scheduled workflow

# Isolated integration: requires clean main, creates sync/upstream-<sha>, merges, records the
# new revision on that branch, then runs targeted checks. It never merges main and never pushes.
cargo xtask upstream integrate
cargo xtask upstream integrate --branch sync/upstream-20261204 --jobs 4
cargo xtask upstream integrate --no-verify   # only after a justified manual check

# What does the record say, and what branch is checked out?
cargo xtask upstream status
```

`check` prints new commit subjects, a short diffstat, the latest upstream release tag and the
files that touch OBAD-CAM boundaries (brand constants, Windows packaging, updater, visible
identity, localization, icon artwork). It does not interpret upstream release tags as OBAD-CAM
releases.

`integrate` is intentionally non-destructive:

- it refuses a dirty tree or any branch other than `main`;
- it creates the sync branch before merging;
- on conflicts it stops, leaves the merge on the sync branch for a person to resolve, and
  leaves `main` untouched (it does not auto-abort and lose conflict context);
- it records the upstream SHA in `docs/OBAD-CAM-UPSTREAM.json` with a follow-up commit on the
  sync branch;
- it runs `cargo check -p solidcraft`, the theme tests, the app-icon tests and
  `cargo xtask lists`; a failure stops the process and leaves `main` unchanged;
- it prints the explicit merge command for `main` and never runs it, never pushes, and never
  publishes.

## Scheduled detection workflow

`.github/workflows/obad-upstream-check.yml` runs once a day and on manual dispatch. It:

- has only `contents: read` and `issues: write`;
- builds and runs **only** the small `xtask` package, not the workspace;
- runs `cargo xtask upstream check --json` (check-only);
- writes the result to the job summary;
- creates or updates one tracking issue, keyed by the upstream SHA, so the same revision does
  not generate duplicate issue updates;
- never merges, never pushes to `main`, never runs the inherited release workflow and never
  publishes anything.

Integration is always a person running `cargo xtask upstream integrate` and reviewing the
result. Release detection and binary distribution remain separate.

Verified 2026-12-03: workflow runs `47075600213` and `47076052591` passed. The first created
tracking issue #1 for 134 new upstream commits; the second reported the same SHA as already
reported and did not create a duplicate. The integration command was tested on `main` and
stopped at the expected `README.md` conflict without changing `main`; the test branch was
then aborted and deleted.

At that check the recorded revision was `ba0189f952e1c9165557c3a3623f53a75763655c`
(SolidCraft 0.54.0), upstream was `1a7ba4b495a92282f3fefa7cd28a95531ad1a93a` and the latest
non-nightly upstream tag was `v0.54.1`. Nothing from that update has been integrated yet.

## Conflict hotspots and intended policy

| Area | Files | Policy |
|---|---|---|
| Brand constants | `crates/theme/src/brand.rs` | Single OBAD-CAM source of truth; re-apply on top of upstream |
| UI call sites | `apps/solidcraft/src/main.rs`, `crates/ui-egui/src/{documents,help,starting,toolbar,titlebar,view_windows}.rs` | Use `solidcraft_theme::brand::*`; follow upstream refactors |
| Artwork | `crates/viewport/src/app_icon.rs`, `crates/look/src/glyphs.rs`, `assets/branding/obad-cam/` | Original OBAD-CAM artwork only; never restore SolidCraft marks |
| Updater | `crates/ui-egui/src/update.rs` | OBAD-CAM feed and OBAD-CAM-only release URL prefixes |
| Windows installer | `assets/platforms/windows/solidcraft.wxs`, `.wxl`, `-registry.wxi` | OBAD-CAM Package/UpgradeCode/shortcut/registry; keep internal component IDs |
| Settings and data | `apps/solidcraft/src/main.rs`, `crates/engine/src/recovery.rs` | `OBAD-CAM` / `obad-cam` directories |
| Tests that pin names | title, About, startup and document-title tests | Assert `brand::PRODUCT_NAME`, not a literal |

Keep internal crate, package, binary and file-format identifiers as `solidcraft*`. Renaming
them would create large, permanent conflicts and break upstream-compatible file formats.
User-visible identity is translated at the small set of call sites above.

## Verifying a sync

```powershell
git fsck --connectivity-only
git status --short
cargo metadata --no-deps --format-version 1 > $null
cargo check --locked -p solidcraft-theme -p solidcraft-viewport -p solidcraft-ui-egui -p solidcraft
cargo test --locked -p solidcraft-viewport app_icon
cargo test --locked -p solidcraft-ui-egui window_title
```

Identity checks (no GUI required):

```powershell
# The feed must be OBAD-CAM, never SolidCraft.
Select-String crates/ui-egui/src/update.rs -Pattern 'OBAD-CAM'
# Windows metadata and installer identity.
Select-String apps/solidcraft/build.rs,assets/platforms/windows/solidcraft.wxs -Pattern 'OBAD-CAM'
```

## Rollback

If a sync fails verification, delete the sync branch and keep `main` as it was:

```powershell
git switch main
git branch -D sync/upstream-YYYYMMDD
```

No published commit is removed. A bad sync that already reached `main` is corrected by a
new commit or a revert, not by force-pushing `main`.

## Solidcore subtree

The kernel lives in `solidcore/`, vendored with history. Upstream owns that subtree and
mirrors it to its own repository. OBAD-CAM kernel changes should go through the kernel
interface (`kernel-api`) or be proposed upstream; do not rewrite `solidcore/` merely for
branding. A sync may update the whole subtree as one unit.
