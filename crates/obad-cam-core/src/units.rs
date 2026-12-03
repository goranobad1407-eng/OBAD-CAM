use serde::{Deserialize, Serialize};

use crate::{CamError, MAX_ABS_MM, usable};

/// A length in millimetres. The document stores every model dimension in millimetres; the UI
/// converts for display. The transparent representation keeps files plain: a dimension is a
/// number, not an object.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LengthMm(f64);

impl LengthMm {
    /// Zero millimetres.
    pub const ZERO: LengthMm = LengthMm(0.0);

    /// A finite length within the accepted range. The value may be negative only where the
    /// caller explicitly needs a signed coordinate (stock size and allowance use
    /// [`LengthMm::positive`] and [`LengthMm::non_negative`]).
    pub fn new(value: f64) -> Result<Self, CamError> {
        if !usable(value) {
            return Err(CamError::InvalidStockSize);
        }
        Ok(LengthMm(value))
    }

    /// A length that must be finite and greater than zero.
    pub fn positive(value: f64) -> Result<Self, CamError> {
        if !usable(value) || value <= 0.0 {
            return Err(CamError::InvalidStockSize);
        }
        Ok(LengthMm(value))
    }

    /// A length that must be finite and not negative (a stock allowance).
    pub fn non_negative(value: f64) -> Result<Self, CamError> {
        if !usable(value) {
            return Err(CamError::InvalidStockAllowance);
        }
        Ok(LengthMm(value))
    }

    /// The value in millimetres.
    pub fn get(self) -> f64 {
        self.0
    }

    /// The largest accepted absolute length.
    pub const MAX: f64 = MAX_ABS_MM;
}

impl Default for LengthMm {
    fn default() -> Self {
        LengthMm::ZERO
    }
}
