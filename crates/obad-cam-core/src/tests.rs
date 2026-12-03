#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use solidcraft_kernel_api::Vec3;

use crate::*;

fn stock() -> BoxStock {
    BoxStock::from_bounds(Vec3::new(-10.0, -5.0, 0.0), Vec3::new(10.0, 5.0, 10.0), [1.0, 1.0, 1.0]).unwrap()
}

fn wcs() -> WorkCoordinateSystem {
    WorkCoordinateSystem::identity(Vec3::new(0.0, 0.0, 12.0), "G54")
}

fn body(name: &str) -> BodyRef {
    BodyRef::new(name)
}

fn setup(m: &mut Manufacturing) -> SetupId {
    m.create("Setup 1", MachiningProcess::Milling, vec![body("Bracket")], wcs(), stock()).unwrap()
}

#[test]
fn a_valid_setup_is_created_with_stable_fields() {
    let mut m = Manufacturing::default();
    let id = setup(&mut m);
    assert_eq!(m.len(), 1);
    let s = m.setup(id).unwrap();
    assert_eq!(s.id, id);
    assert_eq!(s.name, "Setup 1");
    assert_eq!(s.process, MachiningProcess::Milling);
    assert_eq!(s.body().map(BodyRef::name), Some("Bracket"));
    assert_eq!(s.stock.size_mm(), [22.0, 12.0, 12.0]);
    assert_eq!(s.stock.center, Vec3::new(0.0, 0.0, 5.0));
    assert_eq!(s.wcs.label, "G54");
    assert!(s.operations.is_empty());
    m.validate().unwrap();
}

#[test]
fn invalid_stock_dimensions_are_rejected() {
    assert_eq!(
        BoxStock::new(Vec3::ZERO, [LengthMm::ZERO, LengthMm::positive(2.0).unwrap(), LengthMm::positive(3.0).unwrap()], [LengthMm::ZERO; 3]),
        Err(CamError::InvalidStockSize)
    );
    assert_eq!(BoxStock::from_bounds(Vec3::ZERO, Vec3::ZERO, [0.0, 0.0, 0.0]), Err(CamError::DegenerateStock));
    assert_eq!(BoxStock::from_bounds(Vec3::new(f64::NAN, 0.0, 0.0), Vec3::ZERO, [1.0, 1.0, 1.0]), Err(CamError::InvalidStockCenter));
    assert_eq!(BoxStock::from_bounds(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0), [f64::INFINITY, 0.0, 0.0]), Err(CamError::InvalidStockAllowance));
    // A flat body is accepted only when the allowance gives it thickness on that axis.
    let flat = BoxStock::from_bounds(Vec3::ZERO, Vec3::new(10.0, 10.0, 0.0), [0.0, 0.0, 2.0]).unwrap();
    assert_eq!(flat.size_mm(), [10.0, 10.0, 4.0]);
}

#[test]
fn work_coordinate_system_validation_is_strict() {
    let identity = wcs();
    identity.validate().unwrap();

    let mut bad = identity.clone();
    bad.x_axis = Vec3::new(2.0, 0.0, 0.0);
    assert_eq!(bad.validate(), Err(CamError::WcsNotUnit), "a non-unit axis");

    let mut bad = identity.clone();
    bad.y_axis = Vec3::new(0.5, 0.8660254037844386, 0.0);
    assert_eq!(bad.validate(), Err(CamError::WcsNotOrthogonal), "a non-orthogonal axis");

    let mut bad = identity.clone();
    bad.z_axis = Vec3::new(0.0, 0.0, -1.0);
    assert_eq!(bad.validate(), Err(CamError::WcsNotRightHanded), "a left-handed frame");

    let mut bad = identity.clone();
    bad.origin = Vec3::new(f64::NAN, 0.0, 0.0);
    assert_eq!(bad.validate(), Err(CamError::NonFiniteWcs { what: "origin" }));

    let mut bad = identity;
    bad.label = "   ".into();
    assert_eq!(bad.validate(), Err(CamError::EmptyWcsLabel));
}

#[test]
fn invalid_body_and_name_are_rejected() {
    let mut m = Manufacturing::default();
    let err = m.create("  ", MachiningProcess::Milling, vec![body("Bracket")], wcs(), stock()).expect_err("a blank name is refused");
    assert_eq!(err, CamError::EmptySetupName);
    let err = m.create("Setup", MachiningProcess::Milling, Vec::new(), wcs(), stock()).expect_err("a setup needs a body");
    assert_eq!(err, CamError::MissingBody);
    let err = m.create("Setup", MachiningProcess::Milling, vec![body("  ")], wcs(), stock()).expect_err("a blank body reference is refused");
    assert_eq!(err, CamError::EmptyBodyRef { index: 0 });
    assert!(m.is_empty());
}

#[test]
fn a_setup_is_modified_and_deleted_without_reusing_ids() {
    let mut m = Manufacturing::default();
    let first = setup(&mut m);
    let second = m.create("Setup 2", MachiningProcess::Milling, vec![body("Plate")], wcs(), stock()).unwrap();
    assert_ne!(first, second);

    let mut edited = m.setup(first).unwrap().clone();
    edited.name = "Roughing".into();
    edited.stock = BoxStock::from_bounds(Vec3::ZERO, Vec3::new(10.0, 20.0, 30.0), [2.0, 2.0, 2.0]).unwrap();
    m.replace(edited).unwrap();
    assert_eq!(m.setup(first).unwrap().name, "Roughing");
    assert_eq!(m.setup(first).unwrap().stock.size_mm(), [14.0, 24.0, 34.0]);

    assert_eq!(m.remove(first).map(|s| s.name), Some("Roughing".into()));
    assert!(m.setup(first).is_none());
    let third = setup(&mut m);
    assert_ne!(third, first, "a deleted setup's id is not reused");
    assert_ne!(third, second);
}

#[test]
fn duplicate_ids_in_a_damaged_file_are_reported() {
    let mut m = Manufacturing::default();
    let id = setup(&mut m);
    m.setups.push(m.setup(id).unwrap().clone());
    assert_eq!(m.validate(), Err(CamError::DuplicateSetupId(id)));
}

#[test]
fn stock_has_eight_corners_and_twelve_edges() {
    let s = stock();
    let corners = s.corners();
    assert_eq!(corners.len(), 8);
    assert_eq!(BoxStock::EDGES.len(), 12);
    let (min, max) = s.bounds();
    assert_eq!(min, Vec3::new(-11.0, -6.0, -1.0));
    assert_eq!(max, Vec3::new(11.0, 6.0, 11.0));
    for (a, b) in BoxStock::EDGES {
        assert!(corners.get(a).is_some() && corners.get(b).is_some());
    }
}

#[test]
fn manufacturing_defaults_are_empty_and_serializable() {
    let m = Manufacturing::default();
    assert!(m.is_empty());
    assert_eq!(serde_json::to_string(&m).unwrap(), "{}");
    let back: Manufacturing = serde_json::from_str("{}").unwrap();
    assert_eq!(back, m);
}
