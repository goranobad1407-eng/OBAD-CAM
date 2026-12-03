//! The Manufacturing workspace's native panel: the setup tree, the selected setup's validated
//! model, work coordinate system and stock, and the create/edit/delete controls.
//!
//! The persisted setup lives in the design document (`doc.cam`). Only the fields being typed and
//! the current selection are transient here; every Apply runs a `cam.setup.*` command, so the
//! change is a normal document edit, undoes with the design and saves with it.

use egui::RichText;
use obad_cam_core::Setup;
use serde_json::{Value, json};
use solidcraft_theme::Tokens;

use crate::SolveApp;
use crate::dialogs::{combo, field, form_row};
use crate::ui_kit::Button;

const CMD_CREATE: &str = "cam.setup.create";
const CMD_UPDATE: &str = "cam.setup.update";
const CMD_DELETE: &str = "cam.setup.delete";

/// Transient panel state. `return_tab` is the Design tab the workspace was entered from.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub selected: Option<u64>,
    pub loaded: Option<u64>,
    pub loaded_revision: u64,
    pub form: Form,
    pub status: Option<(String, bool)>,
    pub return_tab: Option<String>,
}

/// The editable text of the selected setup. Numbers are kept as typed until Apply validates them.
#[derive(Clone, Debug, Default)]
pub struct Form {
    pub name: String,
    pub body: String,
    pub wcs_label: String,
    pub origin: [String; 3],
    pub size: [String; 3],
    pub center: [String; 3],
    pub allowance: [String; 3],
}

impl Form {
    fn from_setup(setup: &Setup) -> Form {
        let center = setup.stock.center;
        let size = setup.stock.size_mm();
        let allowance = setup.stock.allowance_mm();
        Form {
            name: setup.name.clone(),
            body: setup.bodies.first().map(|body| body.name().to_string()).unwrap_or_default(),
            wcs_label: setup.wcs.label.clone(),
            origin: [number(setup.wcs.origin.x), number(setup.wcs.origin.y), number(setup.wcs.origin.z)],
            size: [number(size[0]), number(size[1]), number(size[2])],
            center: [number(center.x), number(center.y), number(center.z)],
            allowance: [number(allowance[0]), number(allowance[1]), number(allowance[2])],
        }
    }
}

fn number(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0 + 0.0;
    format!("{rounded}")
}

fn parse_number(value: &str) -> Option<f64> {
    let value: f64 = value.trim().parse().ok()?;
    (value.is_finite() && value.abs() <= 1.0e9).then_some(value)
}

fn parse_triple(values: &[String; 3], what: &str) -> Result<[f64; 3], String> {
    Ok([
        parse_number(&values[0]).ok_or_else(|| format!("{what} X must be a finite number"))?,
        parse_number(&values[1]).ok_or_else(|| format!("{what} Y must be a finite number"))?,
        parse_number(&values[2]).ok_or_else(|| format!("{what} Z must be a finite number"))?,
    ])
}

/// The solid B-rep bodies a setup may reference, by their stable names.
fn solid_bodies(app: &SolveApp) -> Vec<String> {
    let state = app.session.model.state();
    let mut names: Vec<String> =
        state.bodies.iter().filter(|body| !body.body.is_mesh() && !body.is_surface()).map(|body| body.name.clone()).collect();
    names.sort();
    names
}

fn set_status(app: &mut SolveApp, message: impl Into<String>, error: bool) {
    app.cam_panel.status = Some((message.into(), error));
}

/// Run the selected action. Kept out of the drawing closures so no document or UI borrow crosses
/// a command.
fn execute(app: &mut SolveApp, action: Action, setups: usize, bodies: &[String]) {
    match action {
        Action::New => {
            let Some(body) = bodies.first() else {
                set_status(app, tr!(app, "ui.cam_setup.no_bodies"), true);
                return;
            };
            let params = json!({
                "name": format!("Setup {}", setups + 1),
                "body": body,
                "stock": {"kind": "auto", "allowance": [2.0, 2.0, 2.0]},
            });
            match app.run(CMD_CREATE, params) {
                Ok(reply) => {
                    app.cam_panel.selected = reply.get("setup").and_then(Value::as_u64);
                    app.cam_panel.loaded = None;
                    app.cam_panel.loaded_revision = 0;
                    set_status(app, tr!(app, "ui.cam_setup.created"), false);
                }
                Err(error) => set_status(app, error, true),
            }
        }
        Action::Apply => {
            let Some(id) = app.cam_panel.selected else { return };
            let form = &app.cam_panel.form;
            let origin = match parse_triple(&form.origin, "origin") {
                Ok(value) => value,
                Err(error) => return set_status(app, error, true),
            };
            let center = match parse_triple(&form.center, "stock centre") {
                Ok(value) => value,
                Err(error) => return set_status(app, error, true),
            };
            let size = match parse_triple(&form.size, "stock size") {
                Ok(value) => value,
                Err(error) => return set_status(app, error, true),
            };
            let allowance = match parse_triple(&form.allowance, "allowance") {
                Ok(value) => value,
                Err(error) => return set_status(app, error, true),
            };
            let name = form.name.clone();
            let body = form.body.clone();
            let label = form.wcs_label.clone();
            let params = json!({
                "setup": id,
                "name": name,
                "body": body,
                "stock": {"kind": "box", "center": center, "size": size, "allowance": allowance},
                "wcs": {"origin": origin, "label": label},
            });
            match app.run(CMD_UPDATE, params) {
                Ok(_) => {
                    app.cam_panel.loaded = None;
                    app.cam_panel.loaded_revision = 0;
                    set_status(app, tr!(app, "ui.cam_setup.saved"), false);
                }
                Err(error) => set_status(app, error, true),
            }
        }
        Action::Auto => {
            let Some(id) = app.cam_panel.selected else { return };
            let allowance = match parse_triple(&app.cam_panel.form.allowance, "allowance") {
                Ok(value) => value,
                Err(error) => return set_status(app, error, true),
            };
            let body = app.cam_panel.form.body.clone();
            let params = json!({
                "setup": id,
                "body": body,
                "stock": {"kind": "auto", "allowance": allowance},
            });
            match app.run(CMD_UPDATE, params) {
                Ok(_) => {
                    app.cam_panel.loaded = None;
                    app.cam_panel.loaded_revision = 0;
                    set_status(app, tr!(app, "ui.cam_setup.stock_from_body"), false);
                }
                Err(error) => set_status(app, error, true),
            }
        }
        Action::Delete => {
            let Some(id) = app.cam_panel.selected else { return };
            match app.run(CMD_DELETE, json!({"setup": id})) {
                Ok(_) => {
                    app.cam_panel.selected = None;
                    app.cam_panel.loaded = None;
                    app.cam_panel.form = Form::default();
                    set_status(app, tr!(app, "ui.cam_setup.deleted"), false);
                }
                Err(error) => set_status(app, error, true),
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    New,
    Apply,
    Auto,
    Delete,
}

/// Draw the Manufacturing panel when its workspace owns the ribbon. Called once per frame from
/// the main UI, after the model view has been drawn.
pub fn show(app: &mut SolveApp, ctx: &egui::Context) {
    if !crate::workspace::manufacturing_active(app) {
        return;
    }
    let Some(viewport) = app.viewport.rect else {
        return;
    };
    let t = Tokens::get();
    let vp = crate::agent_chat::tool_space(app, crate::shell::content_rect(app, viewport));
    if !vp.is_finite() || !vp.is_positive() {
        return;
    }
    let placement = crate::shell::editor_space(app, vp);
    let side = crate::frame::Side::Right;
    let top = crate::shell::panel_top(app, placement, placement.bottom(), side);
    let drag_bounds = crate::shell::tool_drag_rect(app, vp);
    let anchor = egui::pos2(side.anchor_x(placement), top);
    let frame = crate::ui_kit::Panel::feature_frame(ctx, app.ui.layout, side);
    let panel = crate::ui_kit::Panel::new(tr!(app, "ui.manufacturing"), egui::Id::unique("cam_setup_panel"), anchor, drag_bounds, side, frame)
        .width(t.form_card_width + 2.0 * (t.space_24 + t.space_16));
    let frame = panel.positioned_frame(ctx);
    let gap = crate::ui_kit::Container::new(ctx, crate::ui_kit::Surface::Feature).gap();
    let size = egui::vec2(
        (panel.width.min(drag_bounds.width()) - frame.total_margin().sum().x).max(0.0),
        (drag_bounds.bottom() - panel.bounded_anchor(ctx).y - gap - frame.total_margin().sum().y).max(0.0),
    );
    let mut action = None;
    panel.window(ctx).fixed_size(size).show(ctx, |ui| {
        // Reconcile the selection with undo, redo, deletion and a reopened document.
        let setups = app.session.doc.cam.setups.clone();
        if let Some(selected) = app.cam_panel.selected
            && !setups.iter().any(|setup| setup.id.0 == selected)
        {
            app.cam_panel.selected = None;
            app.cam_panel.loaded = None;
            app.cam_panel.form = Form::default();
        }
        if let Some(selected) = app.cam_panel.selected
            && (app.cam_panel.loaded != Some(selected) || app.cam_panel.loaded_revision != app.session.revision)
            && let Some(setup) = setups.iter().find(|setup| setup.id.0 == selected)
        {
            app.cam_panel.form = Form::from_setup(setup);
            app.cam_panel.loaded = Some(selected);
            app.cam_panel.loaded_revision = app.session.revision;
        }

        let bodies = solid_bodies(app);
        egui::ScrollArea::vertical().id_salt("cam_panel_scroll").show(ui, |ui| {
            ui.label(RichText::new(tr!(app, "ui.cam_setup.setups")).strong());
            if setups.is_empty() {
                crate::ui_kit::text(ui, tr!(app, "ui.cam_setup.empty"), crate::ui_kit::Text::Note("cam-empty"));
            }
            let mut chosen = app.cam_panel.selected;
            for setup in &setups {
                let selected = chosen == Some(setup.id.0);
                if crate::ui_kit::button(ui, setup.name.as_str(), if selected { Button::SmallSelected } else { Button::Small }).clicked() {
                    chosen = Some(setup.id.0);
                    app.cam_panel.loaded = None;
                }
                if selected {
                    ui.indent(("cam_setup_tree", setup.id.0), |ui| {
                        let body = setup.bodies.first().map(|body| body.name()).unwrap_or_default();
                        let exists = bodies.iter().any(|name| name == body);
                        let model = if exists {
                            tr!(app, "ui.cam_setup.model_exists", body = body)
                        } else {
                            tr!(app, "ui.cam_setup.model_missing", body = body)
                        };
                        crate::ui_kit::text(ui, &model, crate::ui_kit::Text::Note("cam-model"));
                        let (_, max) = setup.stock.bounds();
                        let wcs = format!(
                            "{}  [{}, {}, {}]",
                            setup.wcs.label,
                            number(setup.wcs.origin.x),
                            number(setup.wcs.origin.y),
                            number(setup.wcs.origin.z)
                        );
                        crate::ui_kit::text(ui, &format!("{}: {wcs}", tr!(app, "ui.cam_setup.wcs")), crate::ui_kit::Text::Note("cam-wcs"));
                        let [sx, sy, sz] = setup.stock.size_mm();
                        let stock =
                            format!("{} x {} x {} mm  ({} {} mm)", number(sx), number(sy), number(sz), tr!(app, "ui.cam_setup.top"), number(max.z));
                        crate::ui_kit::text(ui, &format!("{}: {stock}", tr!(app, "ui.cam_setup.stock")), crate::ui_kit::Text::Note("cam-stock"));
                        crate::ui_kit::text(ui, &format!("{} (0)", tr!(app, "ui.cam_setup.operations")), crate::ui_kit::Text::Note("cam-operations"));
                    });
                }
            }
            app.cam_panel.selected = chosen;

            ui.add_space(t.space_8);
            if crate::ui_kit::button(ui, tr!(app, "ui.cam_setup.new"), Button::Normal).clicked() {
                action = Some(Action::New);
            }

            if let Some(selected) = app.cam_panel.selected
                && setups.iter().any(|setup| setup.id.0 == selected)
            {
                ui.separator();
                ui.label(RichText::new(tr!(app, "ui.cam_setup.edit")).strong());
                form_row(ui, tr!(app, "ui.cam_setup.name"), |ui| {
                    field(ui, &mut app.cam_panel.form.name);
                });
                form_row(ui, tr!(app, "ui.cam_setup.body"), |ui| {
                    if bodies.is_empty() {
                        crate::ui_kit::text(ui, tr!(app, "ui.cam_setup.no_bodies"), crate::ui_kit::Text::Note("cam-no-bodies"));
                    } else {
                        let labels: Vec<&str> = bodies.iter().map(String::as_str).collect();
                        let mut index = bodies.iter().position(|name| *name == app.cam_panel.form.body).unwrap_or(0);
                        combo(ui, "cam_setup_body", &labels, &mut index);
                        app.cam_panel.form.body = bodies.get(index).cloned().unwrap_or_default();
                    }
                });
                form_row(ui, tr!(app, "ui.cam_setup.wcs_label"), |ui| {
                    field(ui, &mut app.cam_panel.form.wcs_label);
                });
                for (axis, label) in ["X", "Y", "Z"].into_iter().enumerate() {
                    form_row(ui, &format!("{} {label}", tr!(app, "ui.cam_setup.origin")), |ui| {
                        field(ui, &mut app.cam_panel.form.origin[axis]);
                    });
                }
                for (axis, label) in ["X", "Y", "Z"].into_iter().enumerate() {
                    form_row(ui, &format!("{} {label}", tr!(app, "ui.cam_setup.centre")), |ui| {
                        field(ui, &mut app.cam_panel.form.center[axis]);
                    });
                }
                for (axis, label) in ["X", "Y", "Z"].into_iter().enumerate() {
                    form_row(ui, &format!("{} {label}", tr!(app, "ui.cam_setup.size")), |ui| {
                        field(ui, &mut app.cam_panel.form.size[axis]);
                    });
                }
                for (axis, label) in ["X", "Y", "Z"].into_iter().enumerate() {
                    form_row(ui, &format!("{} {label}", tr!(app, "ui.cam_setup.allowance")), |ui| {
                        field(ui, &mut app.cam_panel.form.allowance[axis]);
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    if crate::ui_kit::button(ui, tr!(app, "ui.cam_setup.apply"), Button::Normal).clicked() {
                        action = Some(Action::Apply);
                    }
                    if crate::ui_kit::button(ui, tr!(app, "ui.cam_setup.stock_button"), Button::Normal).clicked() {
                        action = Some(Action::Auto);
                    }
                    if crate::ui_kit::button(ui, tr!(app, "ui.cam_setup.delete"), Button::Normal).clicked() {
                        action = Some(Action::Delete);
                    }
                });
            }
            if let Some((message, error)) = &app.cam_panel.status {
                if *error {
                    ui.colored_label(ui.visuals().error_fg_color, message);
                } else {
                    ui.label(message);
                }
            }
        });
    });
    if let Some(action) = action {
        let setups = app.session.doc.cam.len();
        let bodies = solid_bodies(app);
        execute(app, action, setups, &bodies);
    }
}
