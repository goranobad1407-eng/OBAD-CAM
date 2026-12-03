# OBAD-CAM manufacturing architecture

A modular Rust plan for CNC manufacturing inside the existing SolidCraft-derived CAD
application. It extends the current document, command and kernel architecture; it does not
start a second CAD engine.

**Nothing in this document is implemented as a working CAM engine yet.** No NC output may
be called verified, safe or production-ready until it passes the validation gates below.

## What already exists (verified in this tree)

| Capability | Where | Relevance to CAM |
|---|---|---|
| Exact B-rep kernel behind a trait | `crates/kernel-api`, `crates/kernel` (`solidcore`) | Face/edge queries, intersections, offsets, booleans, tessellation for display only |
| Parametric document and timeline | `crates/doc`, `crates/engine` | Operations must become persistent timeline features |
| Stable face/edge names | `crates/doc` feature naming rules | Associative re-selection after CAD edits |
| Commands with schemas | `crates/engine`, `crates/engine/src/schema` | Every CAM action must be a command; no dialogs in programmatic calls |
| Selection and picking | `crates/engine`, `crates/ui-egui` | Body/face/edge selection for setups and operations |
| Machinability checks | `crates/features-fabrication/src/machinability.rs` | Design-for-manufacturing hints; **not** toolpath generation |
| Assemblies and motion | `crates/dynamics` | Machine/fixture kinematics reference, not a CNC simulator |
| STEP/IGES/STL import-export | `crates/io`, `crates/exchange` | Stock/part exchange; never the source of model decisions |

`crates/features-cam` is **not** a CNC module. Its name means "lift cam": multi-stage radial
cam kinematics and roller-follower profiles for mechanical design. It must not be reused or
renamed for CNC machining; doing so would confuse both upstream and manufacturing work.

There is no existing toolpath, postprocessor, stock-removal or NC verification engine in the
tree. WerkFab is a feature reference only (see `docs/OBAD-CAM-WERKFAB-TRANSITION.md`).

## Proposed crate boundaries

New crates use the `obad-cam-*` prefix so upstream `solidcraft-*` crates stay untouched.
They follow the project's layer rules: geometry from the kernel interface, feature math in
OBAD-CAM crates, commands at the engine layer, UI in `ui-egui`.

| Crate | Layer | Responsibility | May depend on |
|---|---|---|---|
| `obad-cam-core` | feature math | IDs, setups, stock, WCS, tools/holders, operation descriptors, toolpath IR, errors, units | `solidcraft-geom`, `solidcraft-kernel-api`, serde |
| `obad-cam-mill` | feature math | 2D/2.5D, 3D roughing/finishing, drilling, rest machining, 3+2 indexing | `obad-cam-core`, kernel-api |
| `obad-cam-turn` | feature math | turning roughing/finishing, facing, grooving, threading, boring, live-tool interfaces | `obad-cam-core`, kernel-api |
| `obad-cam-sim` | feature math | toolpath sampling, stock removal, collision/gouge/limit checks, time estimation | `obad-cam-core`, display tessellation types |
| `obad-cam-post` | feature math | postprocessor trait and FANUC/Heidenhain implementations; extensible machine profiles | `obad-cam-core` only |
| `obad-cam-features` | document integration | persistent machining setup/operation feature types, evaluation hooks, cache keys | `solidcraft-doc`, `obad-cam-*`, kernel-api |
| `obad-cam-ui` (or a module in `ui-egui`) | UI | CAM workspace panels, dialogs, toolpath overlays | engine commands, `ui-kit`, theme tokens |

Rules:

- `obad-cam-core` holds **no UI and no kernel implementation**; it defines data and traits.
- Algorithms query geometry through `kernel-api`/`solidcraft-geom`. Mesh data is for display,
  simulation preview and export only; it never decides a model operation.
- Persistent operations live in the document as versioned features. Any format change gets
  a new file under `crates/doc/src/format/pending/` per the project rules.
- All CAM operations are engine commands with input/output schemas. The UI calls commands.
- No GPL dependency may enter `Cargo.lock`. Postprocessors are original Rust.

## Stable interfaces (draft, not yet code)

```rust
// obad-cam-core
pub struct SetupId(pub u64);
pub struct OperationId(pub u64);
pub struct ToolId(pub u64);

pub struct Setup {
    pub name: String,
    pub stock: Stock,
    pub wcs: WorkCoordinateSystem,
    pub fixtures: Vec<TopologyRef>,
    pub machine: MachineId,
}

pub enum Stock {
    Box { frame: Frame, size: [f64; 3] },
    Cylinder { frame: Frame, diameter: f64, length: f64 },
    FromBody { body: TopologyRef },
    Rest { previous: SetupId },
}

pub struct WorkCoordinateSystem {
    pub origin: Frame,          // exact geometry, part coordinates
    pub label: String,          // G54..G59 where the post supports it
}

pub struct Tool {
    pub kind: ToolKind,
    pub diameter: f64,
    pub corner_radius: f64,
    pub flute_length: f64,
    pub holder: Option<HolderId>,
    pub cutting_data: CuttingData,
}

pub enum ToolKind {
    FlatEndMill, BallEndMill, BullNose, Drill, Tap, ThreadMill,
    TurningRough, TurningFinish, Groove, Parting, BoringBar,
}

pub struct Toolpath {
    pub moves: Vec<Move>,
    pub source_operation: OperationId,
    pub rapid_clearance: f64,
}

pub enum Move {
    Rapid { to: Point3 },
    Feed { to: Point3, feed: f64 },
    Arc { to: Point3, centre: Point3, clockwise: bool, feed: f64 },
    Plunge { to: Point3, feed: f64 },
    Dwell { seconds: f64 },
}

pub trait Operation {
    fn id(&self) -> OperationId;
    fn references(&self) -> Vec<TopologyRef>;
    fn tool(&self) -> ToolId;
    fn generate(&self, ctx: &CamContext) -> Result<Toolpath, CamError>;
}

pub trait PostProcessor {
    fn id(&self) -> &'static str;
    fn capabilities(&self) -> PostCapabilities;
    fn post(&self, program: &Program, opts: &PostOptions) -> Result<NcProgram, PostError>;
}

pub struct NcProgram {
    pub blocks: Vec<String>,
    pub warnings: Vec<NcWarning>,
    pub verified: bool,      // always false until the validation gate passes
}
```

`TopologyRef` must use the document's stable body/face/edge identity, never a triangle or
mesh index. `CamContext` gives read-only kernel queries and the document revision; it does
not hold UI state.

## Associativity and rebuild

1. A machining operation stores topology references and parameters, not a frozen copy of
   the CAD geometry.
2. On a document rebuild, affected operations are invalidated by dependency on their
   referenced bodies/faces and on the setup stock.
3. Toolpaths are cached by `(document revision, operation parameters, tool, post config)`.
4. A lost face/edge reference is reported as a repairable operation error, never a panic and
   never a silent toolpath against the wrong face.
5. Changes to a stock, WCS, fixture or tool invalidate every operation that uses it.

## Milling scope

| Phase | Content | Gate |
|---|---|---|
| M1 | Facing, 2D contour, 2D pocket, drilling, simple 2.5D | Unit geometry tests + stock-removal check |
| M2 | Adaptive/rest, hole recognition, 3+2 indexed setups | Gouge/collision checks + representative parts |
| M3 | 3D roughing/finishing (parallel, contour, scallop, rest) | Analytic test parts and independent simulation |
| M4 | Simultaneous 5-axis | Machine kinematics, full collision model, control-specific posts |

All strategies must be defined against the exact B-rep, with tolerance and stock-to-leave
reported explicitly. Bull-nose and ball cutters use their real shape, not a point.

## Turning scope

Facing, roughing, finishing, grooving, threading, parting, axial drilling and boring in
Rust first. Live tooling and C-axis are an interface extension, not an early implementation.
Threading and grooving need dedicated gouge and insert-shape checks.

## Simulation scope

- Sample moves into a display mesh; stock removal is a separate exact-enough voxel or
  dexel model, never the CAD model itself.
- Compare removed stock with the finished part (rest material and over-cut).
- Check holder/shank/rapid collisions, fixture and table contact, axis limits.
- Report machining time per operation and setup.
- Simulation informs the operator; it does not certify a machine program.

## Postprocessors

The trait is machine-independent. A postprocessor declares:

- units, arc plane conventions, decimal format, supported cycles;
- tool-change and spindle behaviour, coolant, work offsets, subprograms;
- maximum spindle/feed/axis travel from a machine profile.

Initial targets: FANUC (including 31i family) and Heidenhain (including TNC640). Every post
must be tested block-by-block against published programming rules and then on the real
control. A post that has not run on its control is labelled experimental in the UI and in
the generated program header.

## Validation gate (mandatory before NC is called usable)

1. Analytic test parts with exactly known material removal (no gouge, no over-cut beyond
   tolerance).
2. Independent toolpath/simulation comparison, not only the generator's own simulator.
3. Postprocessor syntax tests from public control documentation.
4. Dry run on the real machine: single block, reduced rapid, safe Z, first in air.
5. Machine-specific limits, work offsets, tool lengths and fixture collisions checked by the
   operator.
6. Every generated program carries a machine-readable "unverified" marker until these pass
   for that post/machine combination.

## Explicit non-goals for the first implementation

- No JavaScript/TypeScript/Python CAM engine and no Electron frontend.
- No copying or translating WerkFab code or GPL-derived algorithms.
- No mesh-based decisions for model operations.
- No automatic machine execution, no unattended production claim.
- No broad placeholder crates: create each crate only when its first real feature lands.

## Next smallest implementation step

Add `obad-cam-core` with the data types above (no algorithms), plus one command
`cam.setup.create` that persists a box stock and a named WCS in the document, and one
round-trip test. This proves the document/command/persistence seam before any toolpath work.
