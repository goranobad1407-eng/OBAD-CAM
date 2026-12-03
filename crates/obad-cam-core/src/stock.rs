use serde::{Deserialize, Serialize};
use solidcraft_kernel_api::Vec3;

use crate::{CamError, LengthMm, usable, usable_non_negative};

/// A rectangular stock block in world millimetres.
///
/// `center` is the block's centre in the world frame. `size` is its full extent along the world
/// X, Y and Z axes (not a half extent). `allowance` is the material added on each side when the
/// block was derived from a body; it is kept so the setup can be recalculated and shown, and it
/// does not change a manually entered `size`.
///
/// Every length is finite and positive (allowances: finite and non-negative), and the block is
/// never degenerate: a stock cannot have a zero or negative extent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoxStock {
    pub center: Vec3,
    pub size: [LengthMm; 3],
    pub allowance: [LengthMm; 3],
}

impl BoxStock {
    /// A block with explicit centre, full size and recorded allowance.
    pub fn new(center: Vec3, size: [LengthMm; 3], allowance: [LengthMm; 3]) -> Result<Self, CamError> {
        let stock = BoxStock { center, size, allowance };
        stock.validate()?;
        Ok(stock)
    }

    /// Derive a block from exact body bounds: `min` and `max` in world millimetres, grown by
    /// `allowance` on each side. The caller reads these bounds from the kernel (never from a
    /// display mesh). A body that is flat along an axis needs a positive allowance there.
    pub fn from_bounds(min: Vec3, max: Vec3, allowance: [f64; 3]) -> Result<Self, CamError> {
        if !usable(min.x) || !usable(min.y) || !usable(min.z) || !usable(max.x) || !usable(max.y) || !usable(max.z) {
            return Err(CamError::InvalidStockCenter);
        }
        if min.x > max.x || min.y > max.y || min.z > max.z {
            return Err(CamError::DegenerateStock);
        }
        let allowance = [LengthMm::non_negative(allowance[0])?, LengthMm::non_negative(allowance[1])?, LengthMm::non_negative(allowance[2])?];
        let raw = [max.x - min.x + 2.0 * allowance[0].get(), max.y - min.y + 2.0 * allowance[1].get(), max.z - min.z + 2.0 * allowance[2].get()];
        if raw.iter().any(|value| !usable(*value) || *value <= 0.0) {
            return Err(CamError::DegenerateStock);
        }
        let size = [LengthMm::positive(raw[0])?, LengthMm::positive(raw[1])?, LengthMm::positive(raw[2])?];
        let center = Vec3::new((min.x + max.x) * 0.5, (min.y + max.y) * 0.5, (min.z + max.z) * 0.5);
        BoxStock::new(center, size, allowance)
    }

    /// A block grown by `allowance` on each side of `self`, keeping its centre.
    pub fn recalculated(&self, allowance: [f64; 3]) -> Result<Self, CamError> {
        let center = self.center;
        let half = Vec3::new(self.size[0].get() * 0.5, self.size[1].get() * 0.5, self.size[2].get() * 0.5);
        BoxStock::from_bounds(
            Vec3::new(center.x - half.x, center.y - half.y, center.z - half.z),
            Vec3::new(center.x + half.x, center.y + half.y, center.z + half.z),
            allowance,
        )
    }

    /// The full extents in millimetres.
    pub fn size_mm(&self) -> [f64; 3] {
        [self.size[0].get(), self.size[1].get(), self.size[2].get()]
    }

    /// The allowances in millimetres.
    pub fn allowance_mm(&self) -> [f64; 3] {
        [self.allowance[0].get(), self.allowance[1].get(), self.allowance[2].get()]
    }

    /// The lowest and highest corners of the block in world millimetres.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let half = Vec3::new(self.size[0].get() * 0.5, self.size[1].get() * 0.5, self.size[2].get() * 0.5);
        (
            Vec3::new(self.center.x - half.x, self.center.y - half.y, self.center.z - half.z),
            Vec3::new(self.center.x + half.x, self.center.y + half.y, self.center.z + half.z),
        )
    }

    /// The eight corners, in binary order: bit 0 is X, bit 1 is Y, bit 2 is Z; clear is the low
    /// side and set is the high side.
    pub fn corners(&self) -> [Vec3; 8] {
        let (min, max) = self.bounds();
        let x = [min.x, max.x];
        let y = [min.y, max.y];
        let z = [min.z, max.z];
        [
            Vec3::new(x[0], y[0], z[0]),
            Vec3::new(x[1], y[0], z[0]),
            Vec3::new(x[0], y[1], z[0]),
            Vec3::new(x[1], y[1], z[0]),
            Vec3::new(x[0], y[0], z[1]),
            Vec3::new(x[1], y[0], z[1]),
            Vec3::new(x[0], y[1], z[1]),
            Vec3::new(x[1], y[1], z[1]),
        ]
    }

    /// The twelve edges as corner pairs (indices into [`BoxStock::corners`]).
    pub const EDGES: [(usize, usize); 12] = [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];

    /// Validate every stored value. Loading a hostile or damaged file must not reach the viewport
    /// with a non-finite or degenerate block.
    pub fn validate(&self) -> Result<(), CamError> {
        if !usable(self.center.x) || !usable(self.center.y) || !usable(self.center.z) {
            return Err(CamError::InvalidStockCenter);
        }
        for length in self.size {
            let v = length.get();
            if !usable(v) || v <= 0.0 {
                return Err(CamError::InvalidStockSize);
            }
        }
        for length in self.allowance {
            if !usable_non_negative(length.get()) {
                return Err(CamError::InvalidStockAllowance);
            }
        }
        Ok(())
    }

    /// One axis's extent in millimetres.
    pub fn axis(&self, axis: usize) -> Option<f64> {
        self.size.get(axis).map(|l| l.get())
    }
}
