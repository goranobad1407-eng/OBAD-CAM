//! A design may keep OBAD-CAM machining setups in `cam`: each has a stable `id`, a name, a
//! process (`milling` or the reserved `turning`), the stable names of the CAD bodies it works on,
//! a validated right-handed work coordinate system (`G54`-style label, origin and three unit
//! axes) and a box stock (centre, full size and the allowance it was grown by, all in
//! millimetres). `cam.setup.*` commands create, list, edit and delete them; they undo and save
//! with the design. A design without the field has no setups and opens as it always did, so older
//! designs need no rewrite. A later release that knows this field keeps the setups; the last
//! release warns about the newer format number, opens everything it can read and keeps the rest
//! rather than silently discarding it.
