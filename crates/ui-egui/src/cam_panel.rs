//! Manufacturing's Browser rows and Setup form, hosted by the shared Browser and command dialog.

use std::collections::BTreeSet;

use obad_cam_core::{MachiningProcess, Setup, SetupId};
use serde_json::{Value, json};
use solidcraft_engine::doc::expr::Kind as ValueKind;
use solidcraft_engine::{Sel, cmd::machining_bodies};

use crate::SolveApp;
use crate::dialogs::{Dialog, Kind};
use crate::selection::{BODIES, SelInput};
use crate::ui_kit::browser::{Event, Node, NodeMenu, RowOut, Rows, Selectable};
use crate::ui_kit::{Item, Row, Text, choice_row, dropdown_menu, expr_row, list_picker, row, section, section_heading, text, text_row};

pub(crate) const CREATE: &str = "cam.setup.create";
pub(crate) const UPDATE: &str = "cam.setup.update";
pub(crate) const DELETE: &str = "cam.setup.delete";

/// View state for one document tab. The setups themselves belong to the document.
#[derive(Default)]
pub struct State {
    selected: Option<SetupId>,
    hidden_stock: BTreeSet<SetupId>,
    hidden_wcs: BTreeSet<SetupId>,
    missing_body_status: Option<String>,
    pub(crate) return_tab: Option<String>,
}

impl State {
    pub(crate) fn selected(&self, app: &SolveApp) -> Option<SetupId> {
        let cam = &app.session.doc.cam;
        self.selected.filter(|id| cam.setup(*id).is_some()).or_else(|| cam.setups.first().map(|setup| setup.id))
    }

    pub(crate) fn stock_visible(&self, id: SetupId) -> bool {
        !self.hidden_stock.contains(&id)
    }

    pub(crate) fn wcs_visible(&self, id: SetupId) -> bool {
        !self.hidden_wcs.contains(&id)
    }
}

pub(crate) fn select(app: &mut SolveApp, id: SetupId) {
    app.cam_panel.selected = Some(id);
}

pub(crate) fn clear_missing_body_status(app: &mut SolveApp) {
    if let Some(message) = app.cam_panel.missing_body_status.take()
        && app.status.as_ref().is_some_and(|(current, _, error)| *error && *current == message)
    {
        app.status = None;
    }
}

pub(crate) fn refresh(app: &mut SolveApp) {
    if app.cam_panel.missing_body_status.is_some() && !machining_bodies(&app.session).is_empty() {
        clear_missing_body_status(app);
    }
}

pub(crate) fn reset_document(app: &mut SolveApp) {
    clear_missing_body_status(app);
    app.cam_panel = State { return_tab: app.cam_panel.return_tab.take(), ..State::default() };
}

pub(crate) fn is_setup_dialog(dialog: &Dialog) -> bool {
    matches!(dialog.kind, Kind::CamSetup(_) | Kind::CamSetupDelete { .. })
}

pub(crate) fn close_dialog(app: &mut SolveApp) {
    if app.dialog.as_ref().is_some_and(is_setup_dialog) {
        crate::dialogs::cancel(app);
    }
    if matches!(app.menu.rename.as_ref().map(|r| &r.what), Some(crate::context_menu::RenameWhat::CamSetup(_))) {
        app.menu.rename = None;
    }
    clear_missing_body_status(app);
}

pub(crate) fn is_command(id: &str) -> bool {
    matches!(id, CREATE | UPDATE | DELETE)
}

pub(crate) fn start(app: &mut SolveApp, id: &str) -> Result<Dialog, String> {
    let setup = app.cam_panel.selected(app).and_then(|id| app.session.doc.cam.setup(id));
    if id == DELETE {
        let setup = setup.ok_or_else(|| tr!(app, "ui.cam_setup.select_setup").to_string())?;
        return Ok(Dialog::new(Kind::CamSetupDelete { id: setup.id, name: setup.name.clone() }, Vec::new()));
    }
    let bodies = machining_bodies(&app.session);
    if id == CREATE && bodies.is_empty() {
        let message = tr!(app, "ui.cam_setup.no_bodies").to_string();
        app.cam_panel.missing_body_status = Some(message.clone());
        return Err(message);
    }
    clear_missing_body_status(app);
    let (form, picked) = if id == UPDATE {
        let setup = app.cam_panel.selected(app).and_then(|id| app.session.doc.cam.setup(id));
        let setup = setup.ok_or_else(|| tr!(app, "ui.cam_setup.select_setup").to_string())?;
        (Form::edit(setup), setup.body().map(|body| body.name().to_owned()))
    } else {
        let chosen = crate::browser::picked_body;
        let mut selected = app.session.selection.iter().filter_map(chosen).filter(|name| bodies.iter().any(|body| body == name));
        let first = selected.next();
        let picked = first.filter(|first| selected.all(|candidate| candidate == *first)).or_else(|| match bodies.as_slice() {
            [only] => Some(only.as_str()),
            _ => None,
        });
        (Form::new(next_name(app)), picked.map(str::to_owned))
    };
    let mut model = SelInput::new("ui.cam_setup.body", BODIES, false).tip("ui.cam_setup.pick_model");
    if let Some(name) = picked {
        model.items.push(Sel::Body { name });
    }
    Ok(Dialog::new(Kind::CamSetup(Box::new(form)), vec![model]))
}

fn next_name(app: &SolveApp) -> String {
    let setups = &app.session.doc.cam.setups;
    for index in 1..=setups.len() + 1 {
        let name = tr!(app, "ui.cam_setup.numbered", number = &index.to_string()).to_string();
        if setups.iter().all(|setup| setup.name != name) {
            return name;
        }
    }
    tr!(app, "ui.cam_setup.setups").to_string()
}

#[derive(Clone, Debug)]
pub struct Form {
    original: Option<Setup>,
    name: String,
    process: usize,
    label: String,
    top_centre: bool,
    origin: [String; 3],
    axes: [[String; 3]; 3],
    stock_mode: usize,
    stock_body: String,
    size: [String; 3],
    centre: [String; 3],
    allowance: [String; 3],
}

fn lengths(mm: [f64; 3]) -> [String; 3] {
    mm.map(|n| format!("{n} mm"))
}

impl Form {
    fn new(name: String) -> Self {
        Self {
            original: None,
            name,
            process: 0,
            label: "G54".into(),
            top_centre: true,
            origin: lengths([0.0; 3]),
            axes: [[1.0_f64, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|axis| axis.map(|n| n.to_string())),
            stock_mode: 0,
            stock_body: String::new(),
            size: std::array::from_fn(|_| String::new()),
            centre: lengths([0.0; 3]),
            allowance: lengths([2.0; 3]),
        }
    }

    fn edit(setup: &Setup) -> Self {
        let vector = |v: solidcraft_kernel::api::Vec3| [v.x, v.y, v.z];
        let wcs = &setup.wcs;
        Self {
            original: Some(setup.clone()),
            name: setup.name.clone(),
            process: usize::from(setup.process == MachiningProcess::Turning),
            label: wcs.label.clone(),
            top_centre: false,
            origin: lengths(vector(wcs.origin)),
            axes: [wcs.x_axis, wcs.y_axis, wcs.z_axis].map(|axis| vector(axis).map(|n| n.to_string())),
            stock_mode: 1,
            stock_body: String::new(),
            size: lengths(setup.stock.size_mm()),
            centre: lengths(vector(setup.stock.center)),
            allowance: lengths(setup.stock.allowance_mm()),
        }
    }

    pub(crate) fn command(&self) -> &'static str {
        if self.original.is_some() { UPDATE } else { CREATE }
    }

    pub(crate) fn title(&self) -> &'static str {
        if self.original.is_some() { "cmd.cam.setup.update" } else { "cmd.cam.setup.create" }
    }
}

fn picked_name(model: Option<&SelInput>) -> Option<&str> {
    match model?.items.first()? {
        Sel::Body { name } => Some(name),
        _ => None,
    }
}

pub(crate) fn rows(app: &SolveApp, ui: &mut egui::Ui, form: &mut Form, model: Option<&mut SelInput>) -> bool {
    let bodies = machining_bodies(&app.session);
    let mut enter = false;
    section_heading(ui, tr!("ui.cam_setup.setup"));
    enter |= text_row(ui, "ui.cam_setup.name", &mut form.name, "").0;
    choice_row(ui, "ui.cam_setup.process", "cam_process", &mut form.process, &["ui.cam_setup.milling", "ui.cam_setup.turning"]);
    if let Some(model) = model
        && (bodies.len() > 1 || picked_name(Some(model)).is_none_or(|name| !bodies.iter().any(|body| body == name)))
    {
        let mut name = picked_name(Some(model)).unwrap_or_default().to_owned();
        if choose_body(ui, "ui.cam_setup.body_choice", "cam_model_body", &bodies, &mut name) {
            model.items = vec![Sel::Body { name }];
        }
    }
    section_heading(ui, tr!("ui.cam_setup.wcs"));
    enter |= text_row(ui, "ui.cam_setup.wcs_label", &mut form.label, "").0;
    let mut origin = usize::from(!form.top_centre);
    choice_row(ui, "ui.cam_setup.origin", "cam_origin", &mut origin, &["ui.cam_setup.top_centre", "ui.cam_setup.custom_origin"]);
    form.top_centre = origin == 0;
    if !form.top_centre {
        enter |= vector_rows(ui, "ui.cam_setup.origin", &mut form.origin);
    }
    enter |= section(ui, "cam_orientation", tr!("ui.orientation"), false, |ui| {
        let mut enter = false;
        for (axis, values) in ["ui.cam_setup.x_axis", "ui.cam_setup.y_axis", "ui.cam_setup.z_axis"].into_iter().zip(&mut form.axes) {
            enter |= vector_rows(ui, axis, values);
        }
        enter
    })
    .unwrap_or(false);
    section_heading(ui, tr!("ui.cam_setup.stock"));
    choice_row(
        ui,
        "ui.cam_setup.stock_mode",
        "cam_stock_mode",
        &mut form.stock_mode,
        &["ui.cam_setup.fit_model", "ui.cam_setup.fixed_box", "ui.cam_setup.stock_button"],
    );
    if form.stock_mode == 1 {
        enter |= vector_rows(ui, "ui.cam_setup.size", &mut form.size);
        enter |= vector_rows(ui, "ui.cam_setup.centre", &mut form.centre);
    } else if form.stock_mode == 2 {
        choose_body(ui, "ui.cam_setup.stock_body", "cam_stock_body", &bodies, &mut form.stock_body);
    }
    enter | vector_rows(ui, "ui.cam_setup.allowance", &mut form.allowance)
}

fn choose_body(ui: &mut egui::Ui, label: &str, id: &str, bodies: &[String], name: &mut String) -> bool {
    let mut picked = None;
    let current = if name.is_empty() { tr!("ui.cam_setup.choose_body") } else { name.as_str() };
    row(ui, label, |ui| {
        dropdown_menu(ui, id, current, |ui| {
            for body in bodies {
                if list_picker(ui, body, body, current == body.as_str()).clicked() {
                    picked = Some(body);
                }
            }
        });
    });
    if let Some(picked) = picked {
        name.clone_from(picked);
        return true;
    }
    false
}

fn vector_rows(ui: &mut egui::Ui, label: &str, values: &mut [String; 3]) -> bool {
    let label = solidcraft_ui_text::tr_label(label);
    let mut enter = false;
    for (axis, value) in ["X", "Y", "Z"].into_iter().zip(values) {
        enter |= expr_row(ui, &format!("{label} {axis}"), value);
    }
    enter
}

fn vector(app: &SolveApp, label: &str, values: &[String; 3], kind: ValueKind) -> Result<[f64; 3], String> {
    let mut result = [0.0; 3];
    let field = solidcraft_ui_text::tr_label(label);
    for ((axis, value), result) in ["X", "Y", "Z"].into_iter().zip(values).zip(&mut result) {
        crate::length_input::no_definition(value, field)?;
        *result = crate::length_input::eval(&app.session.doc, value, kind)
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(|| tr!("ui.cam_setup.invalid_value", field = field, axis = axis).to_string())?;
    }
    Ok(result)
}

pub(crate) fn params(app: &SolveApp, form: &Form, input: Option<&SelInput>) -> Result<Value, String> {
    let bodies = machining_bodies(&app.session);
    if bodies.is_empty() {
        return Err(tr!(app, "ui.cam_setup.no_bodies").to_string());
    }
    let body = picked_name(input)
        .filter(|&name| bodies.iter().any(|candidate| candidate == name))
        .ok_or_else(|| tr!(app, "ui.cam_setup.pick_model").to_string())?;
    if let Some(original) = &form.original
        && app.session.doc.cam.setup(original.id) != Some(original)
    {
        return Err(tr!(app, "ui.cam_setup.changed").to_string());
    }
    let length = |label, values| vector(app, label, values, ValueKind::Length);
    let allowance = length("ui.cam_setup.allowance", &form.allowance)?;
    let stock = match form.stock_mode {
        1 => json!({
            "kind": "box", "allowance": allowance,
            "size": length("ui.cam_setup.size", &form.size)?,
            "center": length("ui.cam_setup.centre", &form.centre)?
        }),
        2 => {
            if !bodies.contains(&form.stock_body) {
                return Err(tr!(app, "ui.cam_setup.pick_stock").to_string());
            }
            json!({"kind": "from_body", "body": form.stock_body, "allowance": allowance})
        }
        _ => json!({"kind": "auto", "allowance": allowance}),
    };
    let axis = |label, values| vector(app, label, values, ValueKind::Unitless);
    let mut wcs = json!({
        "label": form.label,
        "x_axis": axis("ui.cam_setup.x_axis", &form.axes[0])?,
        "y_axis": axis("ui.cam_setup.y_axis", &form.axes[1])?,
        "z_axis": axis("ui.cam_setup.z_axis", &form.axes[2])?,
    });
    if !form.top_centre {
        wcs["origin"] = json!(length("ui.cam_setup.origin", &form.origin)?);
    }
    let mut params = json!({
        "name": form.name,
        "process": if form.process == 1 { "turning" } else { "milling" },
        "stock": stock,
        "wcs": wcs,
    });
    if let Some(original) = &form.original {
        params["setup"] = json!(original.id.0);
    }
    // Keep all the saved references on edits that leave the model pick as it was.
    if form.original.as_ref().and_then(Setup::body).is_none_or(|reference| reference.name() != body) {
        params["body"] = json!(body);
    }
    Ok(params)
}

fn node(rows: &mut Rows<'_>, key: &str, row: Row<'_>, menu: NodeMenu<'_>, select: Selectable) -> RowOut {
    rows.row(Node {
        id: crate::browser::node_id(key),
        key,
        row: Row { handle: Some(key), ..row },
        menu,
        select,
        click_folds: matches!(select, Selectable::No),
        ..Node::default()
    })
}

fn branch(app: &mut SolveApp, rows: &mut Rows<'_>, key: &str, mut row: Row<'_>, default: bool) -> bool {
    let open = crate::browser::fold_open(app, key, default);
    row.fold = Some(open);
    let hit = node(rows, key, row, NodeMenu::None, Selectable::No);
    if hit.events.iter().any(|event| matches!(event, Event::Fold { .. })) {
        crate::browser::toggle_fold(app, key, default);
        return !open;
    }
    open
}

pub(crate) fn browser(app: &mut SolveApp, rows: &mut Rows<'_>) {
    let doc = app.session.doc.clone();
    let selected = app.cam_panel.selected(app);
    if !branch(app, rows, "cam:document", Row { icon: "ws_manufacturing", label: &doc.name, name: true, ..Row::default() }, true)
        || !branch(app, rows, "cam:setups", Row { depth: 1, icon: "folder", label: "ui.cam_setup.setups", ..Row::default() }, true)
    {
        return;
    }
    for setup in &doc.cam.setups {
        setup_row(app, rows, setup, selected == Some(setup.id));
    }
}

fn setup_row(app: &mut SolveApp, rows: &mut Rows<'_>, setup: &Setup, selected: bool) {
    let key = format!("cam:setup:{}", setup.id.0);
    let open = crate::browser::fold_open(app, &key, true);
    let menu = || {
        vec![
            Item::action(UPDATE, "cmd.cam.setup.update", "edit"),
            Item::action("ui.rename", "Rename", "rename"),
            Item::action(DELETE, "cmd.cam.setup.delete", "delete"),
        ]
    };
    let row = Row { depth: 2, fold: Some(open), icon: "ws_manufacturing", label: &setup.name, name: true, selected, ..Row::default() };
    let hit = node(rows, &key, row, NodeMenu::Items(&menu), Selectable::Yes(0));
    let name_at = crate::browser::NameAt { row_id: hit.widget, rect: hit.rect, label_rect: hit.label_rect };
    for event in hit.events {
        match event {
            Event::Select { .. } | Event::Click(_) => select(app, setup.id),
            Event::Open(_) => {
                select(app, setup.id);
                app.start(UPDATE);
            }
            Event::Action { action, .. } => {
                select(app, setup.id);
                if action == "ui.rename" {
                    crate::browser::start_inline_rename(app, crate::context_menu::RenameWhat::CamSetup(setup.id), name_at);
                } else {
                    app.start(&action);
                }
            }
            Event::Fold { .. } => crate::browser::toggle_fold(app, &key, true),
            _ => {}
        }
    }
    crate::browser::inline_rename(app, rows.ui(), name_at, &setup.name);
    if open {
        setup_children(app, rows, setup, &key);
    }
}

fn setup_children(app: &mut SolveApp, rows: &mut Rows<'_>, setup: &Setup, key: &str) {
    if branch(app, rows, &format!("{key}:model"), Row { depth: 3, icon: "body", label: "ui.cam_setup.model", ..Row::default() }, false) {
        let state = app.session.model.state();
        for body in &setup.bodies {
            body_row(app, rows, key, body.name(), state.body(body.name()).is_some());
        }
    }
    let stock = app.cam_panel.stock_visible(setup.id);
    let wcs = app.cam_panel.wcs_visible(setup.id);
    if overlay_row(rows, key, "wcs", "origin", "ui.cam_setup.wcs", wcs, &setup.wcs.label) {
        toggle_hidden(&mut app.cam_panel.hidden_wcs, setup.id);
    }
    if overlay_row(rows, key, "stock", "body", "ui.cam_setup.stock", stock, "") {
        toggle_hidden(&mut app.cam_panel.hidden_stock, setup.id);
    }
    let count = setup.operations.len().to_string();
    node(
        rows,
        &format!("{key}:operations"),
        Row { depth: 3, icon: "folder", label: "ui.cam_setup.operations", count: &count, ..Row::default() },
        NodeMenu::None,
        Selectable::No,
    );
}

fn toggle_hidden(hidden: &mut BTreeSet<SetupId>, id: SetupId) {
    if !hidden.remove(&id) {
        hidden.insert(id);
    }
}

fn overlay_row(rows: &mut Rows<'_>, key: &str, suffix: &str, icon: &str, label: &str, visible: bool, secondary: &str) -> bool {
    let row = Row { depth: 3, icon, label, secondary, eye: Some(visible), dim: !visible, ..Row::default() };
    node(rows, &format!("{key}:{suffix}"), row, NodeMenu::None, Selectable::No).events.iter().any(|event| matches!(event, Event::Eye { .. }))
}

fn body_row(app: &mut SolveApp, rows: &mut Rows<'_>, key: &str, name: &str, exists: bool) {
    let sel = Sel::Body { name: name.into() };
    let visible = exists && app.body_visible(name);
    let row = Row {
        depth: 4,
        icon: "body",
        label: name,
        name: true,
        eye: exists.then_some(visible),
        selected: app.session.selection.contains(&sel),
        dim: !visible,
        tip: (!exists).then_some("ui.cam_setup.body_missing"),
        ..Row::default()
    };
    let hit = node(rows, &format!("{key}:body:{name}"), row, NodeMenu::None, if exists { Selectable::Yes(1) } else { Selectable::No });
    for event in hit.events {
        match event {
            Event::Eye { .. } => drop(app.run("browser.visibility", json!({"items": [name], "visible": !visible}))),
            Event::Select { how, .. } => {
                if let Some(dialog) = app.dialog.as_mut().filter(|dialog| matches!(dialog.kind, Kind::CamSetup(_))) {
                    dialog.pick(&app.session, sel.clone());
                } else {
                    crate::browser::click_select(app, Some(&how), Some(sel.clone()));
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn delete_rows(ui: &mut egui::Ui, name: &str) {
    text(ui, &tr!("ui.cam_setup.confirm_delete", name = name), Text::Note("cam_delete"));
}
