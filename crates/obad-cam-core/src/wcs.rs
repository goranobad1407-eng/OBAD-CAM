use serde::{Deserialize, Serialize};
use solidcraft_kernel_api::Vec3;

use crate::{CamError, MAX_WCS_LABEL_CHARS, usable};

/// How far a stored axis may be from unit length or exactly perpendicular and still be accepted.
const AXIS_TOLERANCE: f64 = 1.0e-6;

/// A right-handed work coordinate system in world millimetres.
///
/// The three axes are stored explicitly because that is what the document must keep: a later
/// postprocessor addresses the setup by its label, and a later machining operation transforms
/// toolpaths into this frame. `x_axis`, `y_axis` and `z_axis` must be finite, unit length,
/// mutually orthogonal, and right-handed (`x × y = z`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkCoordinateSystem {
    pub origin: Vec3,
    pub x_axis: Vec3,
    pub y_axis: Vec3,
    pub z_axis: Vec3,
    pub label: String,
}

impl WorkCoordinateSystem {
    /// The identity frame at `origin` (`X` right, `Y` back, `Z` up), labelled `G54`.
    pub fn identity(origin: Vec3, label: impl Into<String>) -> Self {
        WorkCoordinateSystem {
            origin,
            x_axis: Vec3::new(1.0, 0.0, 0.0),
            y_axis: Vec3::new(0.0, 1.0, 0.0),
            z_axis: Vec3::new(0.0, 0.0, 1.0),
            label: label.into(),
        }
    }

    /// Validate the frame. The label is the postprocessor's choice (`G54`…`G59`, or a name),
    /// non-blank and bounded so a hostile file cannot make menus unbounded.
    pub fn validate(&self) -> Result<(), CamError> {
        if !usable(self.origin.x) || !usable(self.origin.y) || !usable(self.origin.z) {
            return Err(CamError::NonFiniteWcs { what: "origin" });
        }
        for axis in [self.x_axis, self.y_axis, self.z_axis] {
            if !usable(axis.x) || !usable(axis.y) || !usable(axis.z) {
                return Err(CamError::NonFiniteWcs { what: "axis" });
            }
            let len = (axis.x * axis.x + axis.y * axis.y + axis.z * axis.z).sqrt();
            if (len - 1.0).abs() > AXIS_TOLERANCE {
                return Err(CamError::WcsNotUnit);
            }
        }
        let (x, y, z) = (self.x_axis, self.y_axis, self.z_axis);
        if (x.x * y.x + x.y * y.y + x.z * y.z).abs() > AXIS_TOLERANCE
            || (x.x * z.x + x.y * z.y + x.z * z.z).abs() > AXIS_TOLERANCE
            || (y.x * z.x + y.y * z.y + y.z * z.z).abs() > AXIS_TOLERANCE
        {
            return Err(CamError::WcsNotOrthogonal);
        }
        // x × y must equal +z, which both proves right-handedness and rejects a reflected frame.
        let cross = Vec3::new(x.y * y.z - x.z * y.y, x.z * y.x - x.x * y.z, x.x * y.y - x.y * y.x);
        if cross.x * z.x + cross.y * z.y + cross.z * z.z < 1.0 - AXIS_TOLERANCE {
            return Err(CamError::WcsNotRightHanded);
        }
        let label = self.label.trim();
        if label.is_empty() {
            return Err(CamError::EmptyWcsLabel);
        }
        if label.chars().count() > MAX_WCS_LABEL_CHARS {
            return Err(CamError::WcsLabelTooLong { max: MAX_WCS_LABEL_CHARS });
        }
        Ok(())
    }
}
