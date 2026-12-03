//! Contracts and result types for `cmd/cam_setup.rs`: OBAD-CAM machining setups.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The machining process a setup is for.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SetupProcess {
    #[default]
    Milling,
    Turning,
}

/// How the box stock is given.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schemars(deny_unknown_fields)]
pub enum StockParam {
    /// Derive the block from the exact bounds of the setup's body, grown by `allowance` on each
    /// side (mm).
    Auto {
        #[serde(default = "zero3")]
        allowance: [f64; 3],
    },
    /// Fit a box to another solid in the same design, with an allowance on each side.
    FromBody {
        body: String,
        #[serde(default = "zero3")]
        allowance: [f64; 3],
    },
    /// An explicit block: `center` and full `size` in world millimetres, with the allowance
    /// recorded for recalculation.
    #[serde(rename = "box")]
    Box {
        center: [f64; 3],
        size: [f64; 3],
        #[serde(default)]
        allowance: Option<[f64; 3]>,
    },
}

fn zero3() -> [f64; 3] {
    [0.0, 0.0, 0.0]
}

/// A work coordinate system: its origin (stock top centre by default), label (`G54` by default) and
/// unit axes (`X`, `Y`, `Z` by default). Supplied axes must be finite, unit length, orthogonal
/// and right-handed.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct WcsParam {
    #[serde(default)]
    pub origin: Option<[f64; 3]>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub x_axis: Option<[f64; 3]>,
    #[serde(default)]
    pub y_axis: Option<[f64; 3]>,
    #[serde(default)]
    pub z_axis: Option<[f64; 3]>,
}

/// Parameters for `cam.setup.create`.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct CamSetupCreateParams {
    /// The setup's name.
    pub name: String,
    /// The stable CAD body name the setup works on.
    pub body: String,
    /// The process (default: `milling`). `turning` is reserved; this milestone implements the
    /// milling setup data only.
    #[serde(default)]
    pub process: SetupProcess,
    /// The stock block. Without it, the exact body bounds are used with no allowance.
    #[serde(default)]
    pub stock: Option<StockParam>,
    /// The work coordinate system. Without it, a `G54` frame at the stock's top centre is used.
    #[serde(default)]
    pub wcs: Option<WcsParam>,
}

/// Parameters for `cam.setup.update`. Give at least one of the optional fields.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct CamSetupUpdateParams {
    /// The setup's stable id.
    pub setup: u64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub process: Option<SetupProcess>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub stock: Option<StockParam>,
    #[serde(default)]
    pub wcs: Option<WcsParam>,
}

/// Parameters for `cam.setup.delete`.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct CamSetupDeleteParams {
    pub setup: u64,
}

/// Parameters for `cam.setup.list` (takes nothing).
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct CamSetupListParams {}

/// A setup's work coordinate system as `cam.setup.list` returns it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WcsItem {
    pub origin: [f64; 3],
    pub x_axis: [f64; 3],
    pub y_axis: [f64; 3],
    pub z_axis: [f64; 3],
    pub label: String,
}

/// A setup's box stock as `cam.setup.list` returns it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StockItem {
    pub center: [f64; 3],
    pub size: [f64; 3],
    pub allowance: [f64; 3],
}

/// One setup as `cam.setup.list` returns it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SetupItem {
    pub setup: u64,
    pub name: String,
    pub process: String,
    /// The first referenced CAD body (this milestone's single-body setup).
    pub body: String,
    /// Whether that body still exists in the current model.
    pub body_exists: bool,
    /// Whether every persisted value passes validation.
    pub valid: bool,
    /// The validation failure, when `valid` is false.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub wcs: WcsItem,
    pub stock: StockItem,
    pub operations: Vec<u64>,
}

/// The result of `cam.setup.list`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SetupList {
    pub setups: Vec<SetupItem>,
}

/// The result of `cam.setup.create` and `cam.setup.update`: the setup's id.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SetupIdReply {
    pub setup: u64,
}

/// The result of `cam.setup.delete`: the id that was removed.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SetupDeleted {
    pub deleted: u64,
}
