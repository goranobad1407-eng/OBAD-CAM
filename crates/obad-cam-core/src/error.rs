use crate::SetupId;

/// Everything that can make a manufacturing setup invalid. Commands map these to structured
/// parameter errors; nothing here panics or silently repairs geometry.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum CamError {
    #[error("setup name must not be blank")]
    EmptySetupName,
    #[error("setup name is too long (at most {max} characters)")]
    SetupNameTooLong { max: usize },
    #[error("a machining setup must reference at least one CAD body")]
    MissingBody,
    #[error("too many CAD body references (at most {max})")]
    TooManyBodies { max: usize },
    #[error("body reference {index} must not be blank")]
    EmptyBodyRef { index: usize },
    #[error("stock size must be finite and greater than zero")]
    InvalidStockSize,
    #[error("stock allowance must be finite and not negative")]
    InvalidStockAllowance,
    #[error("stock center must be finite")]
    InvalidStockCenter,
    #[error("stock bounds are empty or degenerate")]
    DegenerateStock,
    #[error("work coordinate system {what} must be a finite number")]
    NonFiniteWcs { what: &'static str },
    #[error("work coordinate system axes must each have unit length")]
    WcsNotUnit,
    #[error("work coordinate system axes must be mutually orthogonal")]
    WcsNotOrthogonal,
    #[error("work coordinate system axes must form a right-handed frame")]
    WcsNotRightHanded,
    #[error("work coordinate system label must not be blank")]
    EmptyWcsLabel,
    #[error("work coordinate system label is too long (at most {max} characters)")]
    WcsLabelTooLong { max: usize },
    #[error("too many setups (at most {max})")]
    TooManySetups { max: usize },
    #[error("setup {0:?} does not exist")]
    UnknownSetup(SetupId),
    #[error("two setups share the id {0:?}")]
    DuplicateSetupId(SetupId),
    #[error("a setup id must not be zero")]
    ZeroSetupId,
    #[error("no setup id is left in this document")]
    IdExhausted,
}
