use serde::{Deserialize, Serialize};

use crate::{BoxStock, CamError, MAX_BODY_REFS, MAX_SETUP_NAME_CHARS, MAX_SETUPS, WorkCoordinateSystem};

/// A stable identity for a machining setup. It is allocated once and never reused by this
/// document, even after the setup is deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SetupId(pub u64);

/// A stable identity reserved for a future machining operation in this setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OperationId(pub u64);

/// The document's stable name for a CAD body. It is the same name the Browser and the kernel
/// use; a mesh or triangle index is never a body reference.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BodyRef(pub String);

impl BodyRef {
    pub fn new(name: impl Into<String>) -> Self {
        BodyRef(name.into())
    }

    pub fn name(&self) -> &str {
        &self.0
    }
}

/// What the setup is for. This milestone implements milling setup data only; the turning variant
/// is reserved so a file never has to guess a missing process.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachiningProcess {
    #[default]
    Milling,
    Turning,
}

impl MachiningProcess {
    pub fn as_str(self) -> &'static str {
        match self {
            MachiningProcess::Milling => "milling",
            MachiningProcess::Turning => "turning",
        }
    }
}

/// One persistent machining setup.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    pub id: SetupId,
    pub name: String,
    pub process: MachiningProcess,
    pub bodies: Vec<BodyRef>,
    pub wcs: WorkCoordinateSystem,
    pub stock: BoxStock,
    /// Reserved for later milestones; the first setup has no operations yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub operations: Vec<OperationId>,
}

impl Setup {
    pub fn validate(&self) -> Result<(), CamError> {
        if self.id.0 == 0 {
            return Err(CamError::ZeroSetupId);
        }
        if self.name.trim().is_empty() {
            return Err(CamError::EmptySetupName);
        }
        if self.name.trim().chars().count() > MAX_SETUP_NAME_CHARS {
            return Err(CamError::SetupNameTooLong { max: MAX_SETUP_NAME_CHARS });
        }
        if self.bodies.is_empty() {
            return Err(CamError::MissingBody);
        }
        if self.bodies.len() > MAX_BODY_REFS {
            return Err(CamError::TooManyBodies { max: MAX_BODY_REFS });
        }
        for (index, body) in self.bodies.iter().enumerate() {
            if body.name().trim().is_empty() {
                return Err(CamError::EmptyBodyRef { index });
            }
        }
        self.wcs.validate()?;
        self.stock.validate()?;
        Ok(())
    }

    /// The first referenced body, for this milestone's single-body setups.
    pub fn body(&self) -> Option<&BodyRef> {
        self.bodies.first()
    }
}

/// The manufacturing part of a design document.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Manufacturing {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub setups: Vec<Setup>,
    /// The next setup id to hand out. Zero in an older or hand-made document means "derive from
    /// the setups present" when the next setup is created.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub next_id: u64,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

impl Manufacturing {
    /// Nothing saved: older designs open with no manufacturing data.
    pub fn is_empty(&self) -> bool {
        self.setups.is_empty()
    }

    pub fn len(&self) -> usize {
        self.setups.len()
    }

    pub fn setup(&self, id: SetupId) -> Option<&Setup> {
        self.setups.iter().find(|setup| setup.id == id)
    }

    pub fn setup_mut(&mut self, id: SetupId) -> Option<&mut Setup> {
        self.setups.iter_mut().find(|setup| setup.id == id)
    }

    /// Appoint a setup's id and add it. The id is stable and never reused in this document.
    pub fn create(
        &mut self,
        name: impl Into<String>,
        process: MachiningProcess,
        bodies: Vec<BodyRef>,
        wcs: WorkCoordinateSystem,
        stock: BoxStock,
    ) -> Result<SetupId, CamError> {
        if self.setups.len() >= MAX_SETUPS {
            return Err(CamError::TooManySetups { max: MAX_SETUPS });
        }
        let id = self.allocate_id()?;
        let setup = Setup { id, name: name.into(), process, bodies, wcs, stock, operations: Vec::new() };
        setup.validate()?;
        self.setups.push(setup);
        Ok(id)
    }

    /// Replace a setup that already exists. The candidate is validated before it lands, so a
    /// refused edit never leaves a partial or degenerate setup in the document.
    pub fn replace(&mut self, setup: Setup) -> Result<(), CamError> {
        setup.validate()?;
        let Some(slot) = self.setups.iter_mut().find(|existing| existing.id == setup.id) else {
            return Err(CamError::UnknownSetup(setup.id));
        };
        *slot = setup;
        Ok(())
    }

    pub fn remove(&mut self, id: SetupId) -> Option<Setup> {
        let index = self.setups.iter().position(|setup| setup.id == id)?;
        Some(self.setups.remove(index))
    }

    /// Validate every setup and the ids, as a file's data is validated before commands use it.
    pub fn validate(&self) -> Result<(), CamError> {
        if self.setups.len() > MAX_SETUPS {
            return Err(CamError::TooManySetups { max: MAX_SETUPS });
        }
        let mut seen = std::collections::BTreeSet::new();
        for setup in &self.setups {
            setup.validate()?;
            if !seen.insert(setup.id) {
                return Err(CamError::DuplicateSetupId(setup.id));
            }
        }
        Ok(())
    }

    fn allocate_id(&mut self) -> Result<SetupId, CamError> {
        let highest = self.setups.iter().map(|setup| setup.id.0).max().unwrap_or(0);
        let candidate = self.next_id.max(highest.saturating_add(1)).max(1);
        let next = candidate.checked_add(1).ok_or(CamError::IdExhausted)?;
        self.next_id = next;
        Ok(SetupId(candidate))
    }
}
