//! OBAD-CAM's manufacturing domain.
//!
//! This crate holds the persistent data of a machining setup and nothing else: stable ids, the
//! work coordinate system, box stock, the referenced CAD bodies and their validation. It has no
//! UI, no kernel implementation and no toolpath generation. Geometry is named through the
//! document's stable body names; exact stock bounds are computed by the caller through the kernel
//! interface and handed to [`BoxStock::from_bounds`].
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod error;
mod setup;
mod stock;
mod units;
mod wcs;

pub use error::CamError;
pub use setup::{BodyRef, MachiningProcess, Manufacturing, OperationId, Setup, SetupId};
pub use stock::BoxStock;
pub use units::LengthMm;
pub use wcs::WorkCoordinateSystem;

/// The most setups one design may hold. A hostile or damaged file cannot make the panel or a
/// command iterate without bound.
pub const MAX_SETUPS: usize = 1000;

/// The most CAD bodies one setup may name in this milestone.
pub const MAX_BODY_REFS: usize = 64;

/// The longest setup name, in characters.
pub const MAX_SETUP_NAME_CHARS: usize = 64;

/// The longest work-coordinate-system label, in characters (`G54`, `G54.1 P1`, `TOP`...).
pub const MAX_WCS_LABEL_CHARS: usize = 32;

/// The largest absolute coordinate or length accepted from a file or a command, in millimetres.
pub const MAX_ABS_MM: f64 = 1.0e9;

/// Whether `value` is a usable finite number within [`MAX_ABS_MM`].
pub(crate) fn usable(value: f64) -> bool {
    value.is_finite() && value.abs() <= MAX_ABS_MM
}

/// Whether `value` is a finite, non-negative number within [`MAX_ABS_MM`].
pub(crate) fn usable_non_negative(value: f64) -> bool {
    usable(value) && value >= 0.0
}

#[cfg(test)]
mod tests;
