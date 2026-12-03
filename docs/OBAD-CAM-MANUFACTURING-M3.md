# OBAD-CAM Manufacturing M3: persistent setup foundation

Status: implemented in `crates/obad-cam-core`, the design document, `cam.setup.*` engine commands and
the Manufacturing workspace of the existing egui application.

## Scope

This milestone implements the first real machining setup, not a toolpath generator. A setup holds:

- a stable `SetupId` allocated by the document's manufacturing data and never reused;
- a name and a process (`milling`; `turning` is reserved in the data model);
- one or more stable CAD body names (this milestone's UI creates one);
- a work coordinate system (world origin, label, explicit unit axes);
- a box stock (world centre, full X/Y/Z size, recorded allowance);
- an empty operation list, reserved for later milestones.

The Manufacturing workspace is the fourth workspace over the same design document, model view,
camera, viewport, selection, ribbon and renderer. Switching does not open a window, copy the model or
start a second rendering engine.

## Conventions and mathematics

- Model space is right-handed, Z up, in millimetres. Stock dimensions are full extents, not half
  extents. Allowances are added on each side: `size = body_size + 2 * allowance`.
- A work coordinate system stores an origin and three vectors `X`, `Y`, `Z`. Validation requires
  finite components, unit length (`|axis - 1| <= 1e-6`), pairwise orthogonality
  (`|dot| <= 1e-6`) and right-handedness (`dot(cross(X, Y), Z) >= 1 - 1e-6`).
- Automatic stock bounds come from the kernel's exact body outline bounds
  (`ModelBody::outline_bounds`), never from a display mesh or tessellation.
- The default frame is `G54` at the stock's top centre (centre X/Y, maximum Z), with the world axes.
  A user can edit the origin and label; commands also accept explicit axes.
- Box corners are generated in binary order (bit 0 X, bit 1 Y, bit 2 Z) and the twelve edges are
  fixed pairs of those corners.

## Algorithm sources

The methods are elementary vector algebra and axis-aligned bounding boxes:

- orthonormal-frame validation: dot products, Euclidean norms and the right-hand rule;
- box-stock derivation: component-wise minimum/maximum, centre `(min + max) / 2`, full extents
  `max - min`, then per-side allowance;
- no tolerance fitting, spline approximation or mesh-derived decisions are used.

These definitions are independently implemented from standard linear algebra. No GPL or other
copyleft implementation source was read, translated or incorporated. WerkFab is used only as a
functional reference; its code, artwork and assets are not copied.

## Persistence and compatibility

`Document` gains one optional field, `cam`, serialized only when setups exist. Older designs open
with an empty `Manufacturing`. A later build that knows the field keeps it. Upstream SolidCraft does
not know the field: it warns about the newer format number, opens what it can read and keeps the
unrestored data rather than silently discarding it. Upstream does not draw or edit the setups.

## Validation and errors

The domain returns typed `CamError` values. Commands return structured parameter errors. Production
code has no `unwrap`, `expect`, `panic`, `unsafe` or mesh-based geometry decision. A setup that fails
validation is listed as invalid and is not drawn by the viewport overlay.

## Future path

The setup data is deliberately the root for later independent Rust work: 2D/2.5D milling, drilling,
3D roughing/finishing, adaptive and rest machining, tool/holder libraries, turning, stock-removal
simulation, collision/gouge checks, machine kinematics, 3+2 and simultaneous 4/5-axis machining, NC
editor/backplot, Heidenhain TNC640 and FANUC 31i postprocessors. None of those are presented as
functional in this milestone and no NC code is generated.
