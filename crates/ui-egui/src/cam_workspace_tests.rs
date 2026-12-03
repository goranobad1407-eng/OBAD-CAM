//! The Manufacturing workspace: a fourth workspace over the same design view.

use serde_json::json;

use crate::scenario::{Harness, handle_at, rect_of};

fn manufacturing(h: &mut Harness) {
    let response = h.call("ui.workspace", json!({"workspace": "manufacturing"}));
    assert_eq!(response["ok"], true, "{response}");
}

fn box_body(h: &mut Harness, name: &str) {
    h.app.run("solid.box", json!({"length": 40.0, "width": 20.0, "height": 10.0, "body_name": name})).unwrap();
}

fn click(h: &mut Harness, handle: &str) {
    h.step(&json!({"click": {"handle": handle}})).unwrap();
}

fn start(h: &mut Harness, command: &str) {
    let reply = h.call("ui.start", json!({"command": command}));
    assert_eq!(reply["ok"], true, "{reply}");
}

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
fn manufacturing_browser_replaces_the_design_rows_and_preserves_the_model() {
    let mut h = Harness::new();
    h.app.preferences.workspace_follows_view = false;
    h.app.ui.show_browser = true;
    h.app.run("sketch.create", json!({"plane": "XY", "name": "Layout"})).unwrap();
    h.app.run("sketch.finish", json!({})).unwrap();
    box_body(&mut h, "Box");
    h.frames(2);
    let has_design_rows = || crate::browser::drawn_rows().iter().any(|row| row.0 == "Sketches");
    assert!(has_design_rows());
    manufacturing(&mut h);
    h.frames(2);
    assert!(handle_at("row:cam:setups").is_some(), "the Browser's setup tree is drawn");
    assert!(!has_design_rows());
    assert!(h.app.body_visible("Box"));
    assert!(h.app.dialog.is_none());
    h.call("ui.workspace", json!({"workspace": "design"}));
    h.frames(2);
    assert!(handle_at("row:cam:setups").is_none());
    assert!(has_design_rows());
}

#[test]
fn the_manufacturing_ribbon_exposes_only_the_implemented_setup_commands() {
    let mut h = Harness::new();
    h.app.preferences.workspace_follows_view = false;
    h.call("ui.workspace", json!({"workspace": "manufacturing"}));
    let panels = crate::workspace::panels("CAM SETUP");
    assert_eq!(panels, ["SETUP"]);
    for id in ["cam.setup.create", "cam.setup.update", "cam.setup.delete"] {
        assert!(solidcraft_engine::find_command(id).is_some(), "{id} is registered");
        assert!(
            crate::workspace::SECTIONS.iter().any(|section| section.tab == "CAM SETUP" && section.ids.contains(&id)),
            "{id} is in the Manufacturing ribbon"
        );
    }
    assert!(solidcraft_engine::find_command("cam.setup.list").is_some());
    assert!(!crate::workspace::SECTIONS.iter().any(|section| section.tab == "CAM SETUP" && section.ids.contains(&"cam.setup.list")));
}

#[test]
fn setup_dialog_only_commits_on_ok_and_uses_native_cancel_controls() {
    let mut h = Harness::new();
    box_body(&mut h, "Box");
    manufacturing(&mut h);
    start(&mut h, "cam.setup.create");
    assert_eq!(h.app.dialog.as_ref().and_then(|d| d.command()), Some("cam.setup.create"));
    assert!(h.app.session.doc.cam.is_empty());
    click(&mut h, "dialog:close");
    assert!(h.app.dialog.is_none());
    assert!(h.app.session.doc.cam.is_empty());

    start(&mut h, "cam.setup.create");
    click(&mut h, "dialog:ok");
    assert!(h.app.dialog.is_none());
    let saved = h.app.session.doc.cam.clone();
    assert_eq!(saved.setups[0].body().unwrap().name(), "Box");
    assert_eq!(saved.setups[0].stock.size_mm(), [44.0, 24.0, 14.0]);

    for cancel in [json!({"click": {"handle": "dialog:cancel"}}), json!({"key": "Escape"})] {
        start(&mut h, "cam.setup.update");
        click(&mut h, "dialog:ui.cam_setup.name");
        h.step(&json!({"key": "A", "cmd": true})).unwrap();
        h.step(&json!({"text": "Unconfirmed"})).unwrap();
        h.step(&cancel).unwrap();
        assert!(h.app.dialog.is_none());
        assert_eq!(h.app.session.doc.cam, saved);
    }

    start(&mut h, "cam.setup.delete");
    assert_eq!(h.app.dialog.as_ref().and_then(|d| d.command()), Some("cam.setup.delete"));
    click(&mut h, "dialog:ok");
    assert!(h.app.session.doc.cam.is_empty());
    h.app.run("edit.undo", json!({})).unwrap();
    assert_eq!(h.app.session.doc.cam, saved);
}

#[test]
fn new_setup_recovers_in_place_after_a_step_import_and_undo_redo() {
    let mut h = Harness::new();
    manufacturing(&mut h);
    start(&mut h, "cam.setup.create");
    assert!(h.app.dialog.is_none());
    assert!(h.app.status.as_ref().is_some_and(|(message, _, error)| *error && message.contains("Create or import a solid body")));

    let path = h.dir.join("fixture.step");
    let mut source = solidcraft_engine::Session::default();
    source.execute("solid.box", &json!({"length": 40, "width": 20, "height": 10})).unwrap();
    source.execute("file.export", &json!({"path": path})).unwrap();
    let (reply, _) = h.call_queued("engine.execute", json!({"command": "file.insert_step", "params": {"path": path}}));
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(crate::workspace::manufacturing_active(&h.app));
    assert!(!h.app.status.as_ref().is_some_and(|(message, _, _)| message.contains("Create or import a solid body")));
    start(&mut h, "cam.setup.create");
    assert!(h.app.dialog.is_some());
    click(&mut h, "dialog:cancel");
    h.app.run("edit.undo", json!({})).unwrap();
    start(&mut h, "cam.setup.create");
    assert!(h.app.dialog.is_none());
    h.app.run("edit.redo", json!({})).unwrap();
    start(&mut h, "cam.setup.create");
    click(&mut h, "dialog:ok");
    assert_eq!(h.app.session.doc.cam.len(), 1);
}

#[test]
fn setup_draft_and_browser_selection_are_scoped_to_the_active_design() {
    let mut h = Harness::new();
    h.app.preferences.keep_work_on_tab_switch = true;
    box_body(&mut h, "First solid");
    manufacturing(&mut h);
    start(&mut h, "cam.setup.create");
    click(&mut h, "dialog:ok");
    let saved = h.app.session.doc.cam.clone();
    start(&mut h, "cam.setup.update");

    let mut other = solidcraft_engine::Session::default();
    other.execute("solid.box", &json!({"length": 20, "width": 10, "height": 5, "body_name": "Other solid"})).unwrap();
    crate::documents::open_tab(&mut h.app, other).unwrap();
    manufacturing(&mut h);
    assert!(h.app.dialog.is_none());
    assert!(h.app.session.doc.cam.is_empty());
    start(&mut h, "cam.setup.create");
    click(&mut h, "dialog:ok");
    assert_eq!(h.app.session.doc.cam.setups[0].body().unwrap().name(), "Other solid");

    crate::documents::switch(&mut h.app, 0);
    assert!(h.app.dialog.is_none());
    assert_eq!(h.app.session.doc.cam, saved);
    start(&mut h, "cam.setup.update");
    h.call("ui.workspace", json!({"workspace": "design"}));
    assert!(h.app.dialog.is_none());
    assert_eq!(h.app.session.doc.cam, saved);
}

#[test]
fn a_multiple_body_design_uses_the_native_pick_and_reopens_with_overlays() {
    let mut h = Harness::new();
    box_body(&mut h, "First");
    box_body(&mut h, "Second");
    manufacturing(&mut h);
    start(&mut h, "cam.setup.create");
    assert!(h.app.dialog.as_ref().unwrap().inputs[0].items.is_empty());
    click(&mut h, "dialog:ok");
    assert!(h.app.session.doc.cam.is_empty());
    assert!(h.app.dialog.as_ref().unwrap().error.is_some());
    h.app.dialog.as_mut().unwrap().pick(&h.app.session, solidcraft_engine::Sel::Body { name: "Second".into() });
    h.frames(2);
    click(&mut h, "dialog:ok");
    let setup = h.app.session.doc.cam.setups[0].clone();
    assert_eq!(setup.body().unwrap().name(), "Second");
    assert!(h.app.dialog.is_none());
    let manufacturing_key = crate::viewport::highlight_key(&h.app);
    let scene = crate::viewport::build_highlight(&h.app).merged();
    h.frames(2);
    click(&mut h, &format!("eye:cam:setup:{}:stock", setup.id.0));
    let stock_hidden = crate::viewport::build_highlight(&h.app).merged();
    assert!(!h.app.cam_panel.stock_visible(setup.id));
    assert!(stock_hidden.guide_lines.len() < scene.guide_lines.len());
    assert_ne!(crate::viewport::highlight_key(&h.app), manufacturing_key);
    click(&mut h, &format!("eye:cam:setup:{}:wcs", setup.id.0));
    assert!(!h.app.cam_panel.wcs_visible(setup.id));
    assert!(crate::viewport::build_highlight(&h.app).merged().overlay.len() < stock_hidden.overlay.len());

    let path = h.dir.join("manufacturing.sc");
    h.app.run("file.save", json!({"path": path})).unwrap();
    h.app.run("file.new", json!({})).unwrap();
    let (reply, _) = h.call_queued("engine.execute", json!({"command": "doc.open", "params": {"path": path}}));
    assert_eq!(reply["ok"], true, "{reply}");
    manufacturing(&mut h);
    assert_eq!(h.app.session.doc.cam.setups, [setup]);
    assert!(handle_at("row:cam:setup:1").is_some());
    assert!(handle_at("dialog:ok").is_none());
    let saved_scene = crate::viewport::build_highlight(&h.app).merged();
    h.call("ui.workspace", json!({"workspace": "design"}));
    let design_scene = crate::viewport::build_highlight(&h.app).merged();
    assert!(saved_scene.guide_lines.len() > design_scene.guide_lines.len());
    assert!(saved_scene.overlay.len() > design_scene.overlay.len());
}

#[test]
fn manufacturing_commands_keep_stock_body_separate_from_the_model_and_preserve_wcs_axes() {
    let mut h = Harness::new();
    box_body(&mut h, "Model");
    h.app.run("solid.box", json!({"length": 60, "width": 40, "height": 20, "body_name": "Blank"})).unwrap();
    let new = h
        .app
        .run(
            "cam.setup.create",
            json!({
                "name": "First setup",
                "body": "Model",
                "stock": {"kind": "from_body", "body": "Blank", "allowance": [1.0, 2.0, 3.0]},
                "wcs": {"label": "G55", "x_axis": [0.0, 1.0, 0.0], "y_axis": [-1.0, 0.0, 0.0]}
            }),
        )
        .unwrap();
    assert!(h.app.dialog.is_none());
    let setup = h.app.session.doc.cam.setups[0].clone();
    assert_eq!(setup.body().unwrap().name(), "Model");
    assert_eq!(setup.stock.size_mm(), [62.0, 44.0, 26.0]);
    assert_eq!(setup.wcs.origin.z, setup.stock.bounds().1.z);
    assert_eq!(setup.wcs.label, "G55");
    h.app.run("cam.setup.update", json!({"setup": new["setup"], "process": "turning"})).unwrap();

    manufacturing(&mut h);
    start(&mut h, "cam.setup.update");
    let body = rect_of("dialog:body:viewport").unwrap().center();
    h.call("ui.scroll", json!({"x": body.x, "y": body.y, "delta": -900}));
    h.frames(30);
    click(&mut h, "dialog:Stock allowance X");
    h.step(&json!({"key": "A", "cmd": true})).unwrap();
    h.step(&json!({"text": "1 in"})).unwrap();
    click(&mut h, "dialog:ok");
    let edited = &h.app.session.doc.cam.setups[0];
    assert_eq!(edited.wcs, setup.wcs);
    assert_eq!(edited.process, obad_cam_core::MachiningProcess::Turning);
    assert_eq!(edited.stock.allowance_mm(), [25.4, 2.0, 3.0]);
}

#[test]
#[ignore = "set OBAD_CAM_UI_EVIDENCE to a directory for CPU captures of the actual workspace"]
fn manufacturing_workspace_evidence() {
    let dir = std::path::PathBuf::from(std::env::var_os("OBAD_CAM_UI_EVIDENCE").unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    for (theme, scale) in [("light", 1.0), ("dark", 1.25)] {
        let mut h = Harness::new();
        h.app.preferences.theme = theme.into();
        h.app.ui.dark = theme == "dark";
        box_body(&mut h, "Fixture");
        manufacturing(&mut h);
        h.app.run("cam.setup.create", json!({"name": "Setup 1", "body": "Fixture"})).unwrap();
        h.app.start("cam.setup.update");
        let ctx = crate::fonts::test_context();
        let mut textures = std::collections::HashMap::new();
        for frame in 0..6 {
            let mut input = egui::RawInput { screen_rect: Some(bounds), time: Some(f64::from(frame) / 60.0), focused: true, ..Default::default() };
            input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(scale);
            h.app.raw_input_hook(&mut input);
            let mut output = ctx.run_ui(input, |ui| {
                h.app.logic(ui.ctx());
                h.app.ui(ui);
            });
            crate::ui_kit::test_textures_update(&mut textures, &output.textures_delta);
            output.textures_delta.clear();
            if frame == 5 {
                assert!(h.app.dialog.is_some());
                assert!(handle_at("dialog:ok").is_some());
                crate::ui_kit::test_raster(&ctx, output.shapes, output.pixels_per_point, bounds, &textures)
                    .save(dir.join(format!("manufacturing-{theme}.png")))
                    .unwrap();
            }
        }
    }
}
