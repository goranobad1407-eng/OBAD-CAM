//! The Manufacturing workspace: a fourth workspace over the same design view.

use serde_json::json;

use crate::scenario::Harness;

#[test]
fn manufacturing_is_registered_and_keeps_the_design_camera_and_tab() {
    let mut h = Harness::new();
    h.app.preferences.workspace_follows_view = false;
    h.app.run("solid.box", json!({"length": 40.0, "width": 20.0, "height": 10.0, "body_name": "Box"})).unwrap();
    h.call("ui.view", json!({"view": "home"}));
    let tab = h.app.ui.tab.clone();
    let doc = h.app.session.doc.clone();
    let revision = h.app.session.revision;
    let camera = (h.app.cam.target, h.app.cam.yaw, h.app.cam.pitch, h.app.cam.distance);
    let selection = h.app.session.selection.clone();

    let response = h.call("ui.workspace", json!({"workspace": "manufacturing"}));
    assert_eq!(response["ok"], true, "{response}");
    assert_eq!(response["result"]["workspace"], "manufacturing");
    assert_eq!(h.app.ui.tab, "CAM SETUP");
    assert!(crate::workspace::manufacturing_active(&h.app));
    assert_eq!(crate::workspace::visible_tabs(&h.app), crate::workspace::CAM_TABS);
    assert_eq!(h.app.session.doc, doc, "the design document is untouched");
    assert_eq!(h.app.session.revision, revision);
    assert_eq!(h.app.session.selection, selection);
    assert_eq!((h.app.cam.target, h.app.cam.yaw, h.app.cam.pitch, h.app.cam.distance), camera);

    let response = h.call("ui.workspace", json!({"workspace": "design"}));
    assert_eq!(response["ok"], true, "{response}");
    assert_eq!(response["result"]["workspace"], "design");
    assert_eq!(h.app.ui.tab, tab, "returning restores the Design tab");
    assert!(!crate::workspace::manufacturing_active(&h.app));
    assert_eq!(h.app.session.doc, doc);
    assert_eq!((h.app.cam.target, h.app.cam.yaw, h.app.cam.pitch, h.app.cam.distance), camera);
}

#[test]
fn the_manufacturing_panel_draws_in_the_workspace_and_not_in_design() {
    let mut h = Harness::new();
    h.app.preferences.workspace_follows_view = false;
    h.app.run("solid.box", json!({"length": 40.0, "width": 20.0, "height": 10.0, "body_name": "Box"})).unwrap();
    h.call("ui.workspace", json!({"workspace": "manufacturing"}));
    h.frames(2);
    assert!(h.widget("Setups").is_some(), "the panel's setup tree is drawn");
    assert!(h.widget("New setup").is_some(), "the panel offers a new setup");
    h.call("ui.workspace", json!({"workspace": "design"}));
    h.frames(2);
    assert!(h.widget("New setup").is_none(), "the panel leaves with the Manufacturing workspace");
}

#[test]
fn the_manufacturing_ribbon_exposes_only_the_implemented_setup_commands() {
    let mut h = Harness::new();
    h.app.preferences.workspace_follows_view = false;
    h.call("ui.workspace", json!({"workspace": "manufacturing"}));
    let panels = crate::workspace::panels("CAM SETUP");
    assert_eq!(panels, ["SETUP"]);
    for id in ["cam.setup.create", "cam.setup.list", "cam.setup.update", "cam.setup.delete"] {
        assert!(solidcraft_engine::find_command(id).is_some(), "{id} is registered");
        assert!(
            crate::workspace::SECTIONS.iter().any(|section| section.tab == "CAM SETUP" && section.ids.contains(&id)),
            "{id} is in the Manufacturing ribbon"
        );
    }
}
