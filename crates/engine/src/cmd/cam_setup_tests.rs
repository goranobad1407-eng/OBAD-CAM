//! `cam.setup.*`: validation, undo, persistence and legacy documents.

use serde_json::Value;
use solidcraft_derive::json;

use crate::Session;

fn run(s: &mut Session, id: &str, params: Value) -> Value {
    s.execute(id, &params).unwrap_or_else(|e| panic!("{id} {params}: {e}"))
}

fn session_with_box() -> Session {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40.0, "width": 24.0, "height": 10.0, "body_name": "Box"}));
    s
}

fn explicit_stock() -> Value {
    json!({"kind": "box", "center": [0.0, 0.0, 5.0], "size": [44.0, 28.0, 14.0], "allowance": [2.0, 2.0, 2.0]})
}

fn create(s: &mut Session, name: &str) -> u64 {
    run(
        s,
        "cam.setup.create",
        json!({
            "name": name,
            "body": "Box",
            "stock": explicit_stock(),
            "wcs": {"origin": [0.0, 0.0, 12.0], "label": "G54"}
        }),
    )["setup"]
        .as_u64()
        .unwrap()
}

#[test]
fn create_list_update_and_delete_a_setup() {
    let mut s = session_with_box();
    let id = create(&mut s, "Setup 1");

    let listed = run(&mut s, "cam.setup.list", json!({}));
    let setups = listed["setups"].as_array().unwrap();
    assert_eq!(setups.len(), 1);
    assert_eq!(setups[0]["setup"], json!(id));
    assert_eq!(setups[0]["name"], "Setup 1");
    assert_eq!(setups[0]["process"], "milling");
    assert_eq!(setups[0]["body"], "Box");
    assert_eq!(setups[0]["body_exists"], true);
    assert_eq!(setups[0]["valid"], true);
    assert_eq!(setups[0]["stock"]["size"], json!([44.0, 28.0, 14.0]));
    assert_eq!(setups[0]["wcs"]["label"], "G54");
    assert_eq!(setups[0]["operations"], json!([]));

    run(
        &mut s,
        "cam.setup.update",
        json!({
            "setup": id,
            "name": "Roughing",
            "stock": {"kind": "box", "center": [0.0, 0.0, 5.0], "size": [50.0, 30.0, 16.0], "allowance": [5.0, 3.0, 3.0]},
            "wcs": {"origin": [1.0, 2.0, 13.0], "label": "G55"}
        }),
    );
    let listed = run(&mut s, "cam.setup.list", json!({}));
    assert_eq!(listed["setups"][0]["name"], "Roughing");
    assert_eq!(listed["setups"][0]["stock"]["size"], json!([50.0, 30.0, 16.0]));
    assert_eq!(listed["setups"][0]["wcs"]["origin"], json!([1.0, 2.0, 13.0]));
    assert_eq!(listed["setups"][0]["wcs"]["label"], "G55");

    assert_eq!(run(&mut s, "cam.setup.delete", json!({"setup": id})), json!({"deleted": id}));
    assert!(run(&mut s, "cam.setup.list", json!({}))["setups"].as_array().unwrap().is_empty());
}

#[test]
fn auto_stock_uses_exact_body_bounds_and_allowance() {
    let mut s = session_with_box();
    let state = s.model.state();
    let body = state.body("Box").expect("the box body");
    let bounds = body.outline_bounds();
    let id =
        run(&mut s, "cam.setup.create", json!({"name": "Auto", "body": "Box", "stock": {"kind": "auto", "allowance": [2.0, 3.0, 4.0]}}))["setup"]
            .as_u64()
            .unwrap();
    let listed = run(&mut s, "cam.setup.list", json!({}));
    let expected = [bounds.size().x + 4.0, bounds.size().y + 6.0, bounds.size().z + 8.0];
    let size = listed["setups"][0]["stock"]["size"].as_array().unwrap();
    for (got, want) in size.iter().zip(expected) {
        assert!((got.as_f64().unwrap() - want).abs() < 1.0e-9, "{got} vs {want}");
    }
    assert_eq!(listed["setups"][0]["setup"], json!(id));
}

#[test]
fn invalid_stock_and_wcs_are_refused_without_a_partial_setup() {
    let mut s = session_with_box();
    let before = s.doc.clone();
    for stock in [
        json!({"kind": "box", "center": [0.0, 0.0, 0.0], "size": [0.0, 10.0, 10.0]}),
        json!({"kind": "box", "center": [0.0, 0.0, 0.0], "size": [10.0, -1.0, 10.0]}),
        json!({"kind": "auto", "allowance": [-1.0, 0.0, 0.0]}),
        json!({"kind": "auto", "allowance": [f64::NAN, 0.0, 0.0]}),
    ] {
        assert!(s.execute("cam.setup.create", &json!({"name": "Bad", "body": "Box", "stock": stock})).is_err(), "stock {stock} must be refused");
    }
    assert!(
        s.execute("cam.setup.create", &json!({"name": "Bad", "body": "Box", "wcs": {"origin": [0.0, 0.0, 0.0], "x_axis": [2.0, 0.0, 0.0]}})).is_err(),
        "a non-unit axis must be refused"
    );
    assert!(s.doc.cam.is_empty(), "a refused create leaves no setup");
    assert_eq!(s.doc, before);
}

#[test]
fn a_missing_or_non_solid_body_is_refused() {
    let mut s = session_with_box();
    assert!(s.execute("cam.setup.create", &json!({"name": "Bad", "body": "Missing"})).is_err());
    assert!(s.execute("cam.setup.create", &json!({"name": "Bad", "body": "  "})).is_err());
    assert!(s.doc.cam.is_empty());
}

#[test]
fn a_setup_reports_a_body_name_that_no_longer_exists() {
    let mut s = session_with_box();
    let id = create(&mut s, "Setup");
    run(&mut s, "body.rename", json!({"body": "Box", "name": "Plate"}));
    let listed = run(&mut s, "cam.setup.list", json!({}));
    let row = &listed["setups"][0];
    assert_eq!(row["setup"], json!(id));
    assert_eq!(row["body"], "Box");
    assert_eq!(row["body_exists"], false);
    assert_eq!(row["valid"], true, "the persistent reference itself stays valid");
}

#[test]
fn setup_changes_undo_and_redo() {
    let mut s = session_with_box();
    let id = create(&mut s, "Setup");
    assert_eq!(s.doc.cam.len(), 1);
    run(&mut s, "edit.undo", json!({}));
    assert!(s.doc.cam.is_empty());
    run(&mut s, "edit.redo", json!({}));
    assert_eq!(s.doc.cam.setup(obad_cam_core::SetupId(id)).map(|setup| setup.name.as_str()), Some("Setup"));
    run(&mut s, "cam.setup.update", json!({"setup": id, "name": "Finish"}));
    assert_eq!(s.doc.cam.setup(obad_cam_core::SetupId(id)).map(|setup| setup.name.as_str()), Some("Finish"));
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(s.doc.cam.setup(obad_cam_core::SetupId(id)).map(|setup| setup.name.as_str()), Some("Setup"));
}

#[test]
fn setups_survive_a_save_and_reopen() {
    let mut s = session_with_box();
    let id = create(&mut s, "Setup");
    let saved = serde_json::to_string(&*s.doc).unwrap();
    let mut reopened = Session::new(serde_json::from_str(&saved).unwrap());
    let listed = run(&mut reopened, "cam.setup.list", json!({}));
    assert_eq!(listed["setups"][0]["setup"], json!(id));
    assert_eq!(listed["setups"][0]["name"], "Setup");
    assert_eq!(listed["setups"][0]["stock"]["size"], json!([44.0, 28.0, 14.0]));
}

#[test]
fn a_legacy_design_without_manufacturing_data_still_opens() {
    let mut s = session_with_box();
    create(&mut s, "Setup");
    let mut value: Value = serde_json::from_str(&s.doc.to_json()).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("cam");
    object.remove("format_pending");
    let legacy = crate::doc::Document::from_json(&value.to_string()).unwrap();
    assert!(legacy.cam.is_empty());
    let mut reopened = Session::new(legacy);
    assert!(run(&mut reopened, "cam.setup.list", json!({}))["setups"].as_array().unwrap().is_empty());
}
