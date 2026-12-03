//! OBAD-CAM machining setup commands.
//!
//! A setup is persistent document data: a stable id, a name, the stable name of the CAD body it
//! works on, a validated right-handed work coordinate system and a box stock. `cam.setup.*` are
//! ordinary engine commands, so a script or an agent can run them without a dialog, they undo
//! with the design, and they save in the design file. Exact stock bounds come from the kernel's
//! body outline, never from a display mesh.

use obad_cam_core::{BodyRef, BoxStock, CamError, LengthMm, MachiningProcess, Setup, SetupId, WorkCoordinateSystem};
use serde_json::{Value, json};
use solidcraft_kernel_api::Vec3;

use super::CommandSpec;
use crate::schema::TypedContract;
use crate::schema::cam_setup::{
    CamSetupCreateParams, CamSetupDeleteParams, CamSetupListParams, CamSetupUpdateParams, SetupDeleted, SetupIdReply, SetupItem, SetupList,
    SetupProcess, StockItem, StockParam, WcsItem, WcsParam,
};
use crate::schema::output_schema_for;
use crate::{Result, Session};

const CREATE: TypedContract<CamSetupCreateParams> = TypedContract::new();
const UPDATE: TypedContract<CamSetupUpdateParams> = TypedContract::new();
const DELETE: TypedContract<CamSetupDeleteParams> = TypedContract::new();
const LIST: TypedContract<CamSetupListParams> = TypedContract::new();

const CREATE_CMD: &str = "cam.setup.create";
const UPDATE_CMD: &str = "cam.setup.update";
const DELETE_CMD: &str = "cam.setup.delete";
const LIST_CMD: &str = "cam.setup.list";

pub static COMMANDS: &[CommandSpec] = &[
    CommandSpec::new(CREATE_CMD, "New Setup", crate::checked!("cam.setup.create", create))
        .begins_edit()
        .icon("new")
        .at("CAM SETUP", "SETUP")
        .contract(&CREATE)
        .output(output_schema_for::<SetupIdReply>)
        .params(
            "name: the setup's name; body: the stable CAD body name; process?: milling (default) | turning; \
             stock?: {kind:\"auto\", allowance?: [x,y,z]} (exact body bounds grown on each side) | \
             {kind:\"from_body\", body, allowance?: [x,y,z]} | \
             {kind:\"box\", center: [x,y,z], size: [x,y,z], allowance?: [x,y,z]}; \
             wcs?: {origin?: [x,y,z], label?: \"G54\", x_axis?, y_axis?, z_axis?} → setup: id",
        ),
    CommandSpec::new(UPDATE_CMD, "Edit Setup", crate::checked!("cam.setup.update", update))
        .begins_edit()
        .icon("edit")
        .at("CAM SETUP", "SETUP")
        .contract(&UPDATE)
        .output(output_schema_for::<SetupIdReply>)
        .params(
            "setup: id; name?: new name; process?: milling | turning; body?: new CAD body name; stock?: as cam.setup.create; \
             wcs?: as cam.setup.create → setup: id",
        ),
    CommandSpec::new(DELETE_CMD, "Delete Setup", crate::checked!("cam.setup.delete", delete))
        .icon("delete")
        .at("CAM SETUP", "SETUP")
        .contract(&DELETE)
        .output(output_schema_for::<SetupDeleted>)
        .params("setup: id → deleted: id"),
    CommandSpec::new(LIST_CMD, "List Machining Setups", crate::checked!("cam.setup.list", list))
        .icon("list")
        .contract(&LIST)
        .output(output_schema_for::<SetupList>)
        .noundo()
        .read_only()
        .params(
            "→ setups: [{setup, name, process, body, body_exists, valid, error?, wcs: {origin, x_axis, y_axis, z_axis, label}, \
             stock: {center, size, allowance}, operations}] in creation order",
        ),
];

fn bad(cmd: &str, error: CamError) -> crate::EngineError {
    crate::params::bad(cmd, error.to_string())
}

fn arr(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

fn vec3(value: [f64; 3]) -> Vec3 {
    Vec3::new(value[0], value[1], value[2])
}

fn parse<T: serde::de::DeserializeOwned>(cmd: &str, p: &Value) -> Result<T> {
    serde_json::from_value(p.clone()).map_err(|e| crate::params::bad(cmd, e.to_string()))
}

fn process(value: SetupProcess) -> MachiningProcess {
    match value {
        SetupProcess::Milling => MachiningProcess::Milling,
        SetupProcess::Turning => MachiningProcess::Turning,
    }
}

/// Resolve a stable body name and read its exact outline bounds, without meshing it. Mesh bodies
/// and surface bodies are not machining solids, so they are refused with their own message.
fn resolve_body(s: &Session, cmd: &str, name: &str) -> Result<(BodyRef, (Vec3, Vec3))> {
    let name = name.trim();
    if name.is_empty() {
        return Err(crate::params::bad(cmd, "`body` must not be blank"));
    }
    let state = s.model.state();
    let body = state.body(name).ok_or_else(|| crate::params::bad(cmd, format!("no body `{name}`")))?;
    let bounds = machining_bounds(body).map_err(|why| crate::params::bad(cmd, format!("body `{name}` {why}")))?;
    Ok((BodyRef::new(name), bounds))
}

fn machining_bounds(body: &crate::doc::ModelBody) -> std::result::Result<(Vec3, Vec3), &'static str> {
    if body.body.is_mesh() {
        return Err("is a mesh, not a solid B-rep body");
    }
    if body.is_surface() {
        return Err("is a surface, not a closed solid");
    }
    let bounds = body.outline_bounds();
    if bounds.is_empty() || !(bounds.min.is_finite() && bounds.max.is_finite()) {
        return Err("has no usable exact bounds");
    }
    Ok((bounds.min, bounds.max))
}

/// Stable names of the solids that the active model can use in a machining setup.
pub fn machining_bodies(s: &Session) -> Vec<String> {
    let mut names: Vec<_> = s.model.state().bodies.iter().filter(|body| machining_bounds(body).is_ok()).map(|body| body.name.clone()).collect();
    names.sort();
    names
}

fn sized(values: [f64; 3]) -> std::result::Result<[LengthMm; 3], CamError> {
    Ok([LengthMm::positive(values[0])?, LengthMm::positive(values[1])?, LengthMm::positive(values[2])?])
}

fn allowed(values: [f64; 3]) -> std::result::Result<[LengthMm; 3], CamError> {
    Ok([LengthMm::non_negative(values[0])?, LengthMm::non_negative(values[1])?, LengthMm::non_negative(values[2])?])
}

fn build_stock(s: &Session, cmd: &str, bounds: (Vec3, Vec3), param: Option<StockParam>) -> Result<BoxStock> {
    match param {
        None => BoxStock::from_bounds(bounds.0, bounds.1, [0.0, 0.0, 0.0]).map_err(|e| bad(cmd, e)),
        Some(StockParam::Auto { allowance }) => BoxStock::from_bounds(bounds.0, bounds.1, allowance).map_err(|e| bad(cmd, e)),
        Some(StockParam::FromBody { body, allowance }) => {
            let (_, (min, max)) = resolve_body(s, cmd, &body)?;
            BoxStock::from_bounds(min, max, allowance).map_err(|e| bad(cmd, e))
        }
        Some(StockParam::Box { center, size, allowance }) => {
            let stock = BoxStock::new(
                vec3(center),
                sized(size).map_err(|e| bad(cmd, e))?,
                allowed(allowance.unwrap_or([0.0, 0.0, 0.0])).map_err(|e| bad(cmd, e))?,
            );
            stock.map_err(|e| bad(cmd, e))
        }
    }
}

fn build_wcs(cmd: &str, param: WcsParam, stock: &BoxStock) -> Result<WorkCoordinateSystem> {
    let base = default_wcs(stock);
    let wcs = WorkCoordinateSystem {
        origin: param.origin.map(vec3).unwrap_or(base.origin),
        x_axis: param.x_axis.map(vec3).unwrap_or(base.x_axis),
        y_axis: param.y_axis.map(vec3).unwrap_or(base.y_axis),
        z_axis: param.z_axis.map(vec3).unwrap_or(base.z_axis),
        label: param.label.unwrap_or(base.label),
    };
    wcs.validate().map_err(|e| bad(cmd, e))?;
    Ok(wcs)
}

/// A new setup's default frame: `G54` at the top centre of the stock, with the world axes. This
/// is the usual milling datum; the UI shows it and the user can move it.
fn default_wcs(stock: &BoxStock) -> WorkCoordinateSystem {
    let (_, max) = stock.bounds();
    WorkCoordinateSystem::identity(Vec3::new(stock.center.x, stock.center.y, max.z), "G54")
}

fn create(s: &mut Session, p: &Value) -> Result<Value> {
    let params: CamSetupCreateParams = parse(CREATE_CMD, p)?;
    let (body, bounds) = resolve_body(s, CREATE_CMD, &params.body)?;
    let stock = build_stock(s, CREATE_CMD, bounds, params.stock)?;
    let wcs = match params.wcs {
        Some(wcs) => build_wcs(CREATE_CMD, wcs, &stock)?,
        None => default_wcs(&stock),
    };
    let id = s.doc_mut().cam.create(params.name.trim(), process(params.process), vec![body], wcs, stock).map_err(|e| bad(CREATE_CMD, e))?;
    Ok(json!({ "setup": id.0 }))
}

fn update(s: &mut Session, p: &Value) -> Result<Value> {
    let params: CamSetupUpdateParams = parse(UPDATE_CMD, p)?;
    if params.name.is_none() && params.process.is_none() && params.body.is_none() && params.stock.is_none() && params.wcs.is_none() {
        return Err(crate::params::bad(UPDATE_CMD, "give at least one of `name`, `process`, `body`, `stock`, `wcs`"));
    }
    let id = SetupId(params.setup);
    let mut candidate = s.doc.cam.setup(id).cloned().ok_or_else(|| crate::params::bad(UPDATE_CMD, format!("no machining setup {}", id.0)))?;
    let mut new_bounds = None;
    if let Some(name) = params.name {
        candidate.name = name.trim().to_string();
    }
    if let Some(value) = params.process {
        candidate.process = process(value);
    }
    if let Some(body) = params.body {
        let (reference, bounds) = resolve_body(s, UPDATE_CMD, &body)?;
        candidate.bodies = vec![reference];
        new_bounds = Some(bounds);
        if params.stock.is_none() {
            // Keep the material allowance the setup already had and fit the new body exactly.
            candidate.stock = BoxStock::from_bounds(bounds.0, bounds.1, candidate.stock.allowance_mm()).map_err(|e| bad(UPDATE_CMD, e))?;
        }
    }
    if let Some(stock) = params.stock {
        let bounds = match new_bounds {
            Some(bounds) => bounds,
            None => {
                let body = candidate.bodies.first().map(BodyRef::name).unwrap_or_default();
                resolve_body(s, UPDATE_CMD, body)?.1
            }
        };
        candidate.stock = build_stock(s, UPDATE_CMD, bounds, Some(stock))?;
    }
    if let Some(wcs) = params.wcs {
        candidate.wcs = build_wcs(UPDATE_CMD, wcs, &candidate.stock)?;
    }
    candidate.validate().map_err(|e| bad(UPDATE_CMD, e))?;
    s.doc_mut().cam.replace(candidate).map_err(|e| bad(UPDATE_CMD, e))?;
    Ok(json!({ "setup": id.0 }))
}

fn delete(s: &mut Session, p: &Value) -> Result<Value> {
    let params: CamSetupDeleteParams = parse(DELETE_CMD, p)?;
    let id = SetupId(params.setup);
    let removed = s.doc_mut().cam.remove(id).ok_or_else(|| crate::params::bad(DELETE_CMD, format!("no machining setup {}", id.0)))?;
    Ok(json!({ "deleted": removed.id.0 }))
}

fn list(s: &mut Session, p: &Value) -> Result<Value> {
    let _: CamSetupListParams = parse(LIST_CMD, p)?;
    let state = s.model.state();
    let setups = s
        .doc
        .cam
        .setups
        .iter()
        .map(|setup: &Setup| {
            let body = setup.bodies.first().map(BodyRef::name).unwrap_or_default().to_string();
            let body_exists = !body.is_empty() && state.body(&body).is_some();
            let error = setup.validate().err().map(|e| e.to_string());
            SetupItem {
                setup: setup.id.0,
                name: setup.name.clone(),
                process: setup.process.as_str().to_string(),
                body,
                body_exists,
                valid: error.is_none(),
                error,
                wcs: WcsItem {
                    origin: arr(setup.wcs.origin),
                    x_axis: arr(setup.wcs.x_axis),
                    y_axis: arr(setup.wcs.y_axis),
                    z_axis: arr(setup.wcs.z_axis),
                    label: setup.wcs.label.clone(),
                },
                stock: StockItem { center: arr(setup.stock.center), size: setup.stock.size_mm(), allowance: setup.stock.allowance_mm() },
                operations: setup.operations.iter().map(|operation| operation.0).collect(),
            }
        })
        .collect::<Vec<_>>();
    Ok(json!({ "setups": setups }))
}

#[cfg(test)]
#[path = "cam_setup_tests.rs"]
mod tests;
