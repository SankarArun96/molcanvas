//! Dock layout, menus, object list and console. Queues actions; never calls PyMOL.
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};

pub enum Action {
    Line(String),
    Call(&'static str, String),
    Open,
    RunScript,
    Save,
    Analyze(String, String),
    ClearOverlays,
    ImportPlip(String, String),
    SaveDiagram(bool),
    LoadPlugin,
    RunPlugin(String),
    Export { width: i32, height: i32, dpi: f32, transparent: bool },
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tab { Viewport, Objects, Console, Diagram }

/// Where the 3D image ended up this frame, and whether the pointer is really over it.
pub type Area = Option<(egui::Rect, bool)>;

pub struct Panels {
    pub objects: Vec<(String, bool, bool)>,
    hydrogens: bool,
    labels: bool,
    white: bool,
    pub log: String,
    pub actions: Vec<Action>,
    input: String,
    history: Vec<String>,
    cursor: usize,
    export: (i32, i32, f32, bool),
    show_export: bool,
    ligand: String,
    receptor: String,
    show_prolif: bool,
    pub busy: bool,
    about: bool,
    pub diagram: crate::diagram::Panel,
}

pub struct Shell { dock: DockState<Tab>, pub panels: Panels }

impl Shell {
    pub fn new() -> Self {
        let mut dock = DockState::new(vec![Tab::Viewport, Tab::Diagram]);
        let tree = dock.main_surface_mut();
        let [main, _] = tree.split_below(NodeIndex::root(), 0.72, vec![Tab::Console]);
        tree.split_left(main, 0.22, vec![Tab::Objects]);
        let panels = Panels {
            objects: Vec::new(), hydrogens: true, labels: false, white: false, log: String::new(), actions: Vec::new(), input: String::new(),
            history: Vec::new(), cursor: 0, export: (1920, 1080, 150.0, false), show_export: false, ligand: "organic".into(), receptor: "polymer".into(), show_prolif: false, busy: false, about: false, diagram: Default::default(),
        };
        Self { dock, panels }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, texture: egui::TextureId) -> Area {
        let p = &mut self.panels;
        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open…").clicked() { p.actions.push(Action::Open); }
                    if ui.button("Run .pml…").clicked() { p.actions.push(Action::RunScript); }
                    if ui.button("Save session…").clicked() { p.actions.push(Action::Save); }
                });
                ui.menu_button("Interactions", |ui| {
                    if ui.button("Run ProLIF analysis…").clicked() { p.show_prolif = true; }
                    if ui.button("Import PLIP report.xml…").clicked() {
                        p.actions.push(Action::ImportPlip(p.ligand.clone(), p.receptor.clone()));
                    }
                    if ui.button("Clear overlays").clicked() { p.actions.push(Action::ClearOverlays); }
                });
                ui.menu_button("Plugins", |ui| {
                    if ui.button("Load plugin (runs its code)…").clicked() { p.actions.push(Action::LoadPlugin); }
                    for label in pymol_sys::plugins::menu_labels() {
                        if ui.button(&label).clicked() { p.actions.push(Action::RunPlugin(label)); }
                    }
                });
                ui.menu_button("Help", |ui| {
                    if ui.button("About").clicked() { p.about = true; }
                });
                if p.busy { ui.spinner(); ui.label("Analysing…"); }
                ui.menu_button("Export", |ui| {
                    if ui.button("Ray-traced PNG…").clicked() { p.show_export = true; }
                });
            });
        });
        use crate::config::{PRODUCT_NAME, PYMOL_LICENSE, SLOGAN, TRADEMARK};
        egui::Window::new("About").open(&mut p.about).default_width(520.0).show(ui.ctx(), |ui| {
            ui.heading(PRODUCT_NAME);
            ui.label(SLOGAN);
            ui.label(TRADEMARK);
            ui.label("Third-party notices are in THIRD-PARTY-NOTICES.txt and the licenses folder.");
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| ui.monospace(PYMOL_LICENSE));
        });
        let mut open = p.show_prolif;
        egui::Window::new("ProLIF analysis").open(&mut open).resizable(false).default_pos((240.0, 100.0)).show(ui.ctx(), |ui| {
            for (name, value) in [("Ligand", &mut p.ligand), ("Receptor", &mut p.receptor)] {
                ui.horizontal(|ui| { ui.label(name); ui.text_edit_singleline(value); });
            }
            if ui.button("Add hydrogens (changes the structure)").clicked() {
                p.actions.push(Action::Line(format!("h_add ({}) or ({})", p.ligand, p.receptor)));
            }
            if ui.add_enabled(!p.busy, egui::Button::new("Run")).clicked() {
                p.actions.push(Action::Analyze(p.ligand.clone(), p.receptor.clone()));
            }
        });
        p.show_prolif = open;
        let mut open = p.show_export;
        egui::Window::new("Ray-traced PNG").open(&mut open).resizable(false).show(ui.ctx(), |ui| {
            let (w, h, dpi, transparent) = &mut p.export;
            ui.horizontal(|ui| {
                for (name, pw, ph, pd) in [("Preview", 800, 600, 96.0), ("1080p", 1920, 1080, 150.0),
                    ("Print", 2400, 1800, 300.0), ("4K", 3840, 2160, 300.0)] {
                    if ui.button(name).clicked() { (*w, *h, *dpi) = (pw, ph, pd); }
                }
            });
            ui.add(egui::DragValue::new(w).range(16..=8192).prefix("width "));
            ui.add(egui::DragValue::new(h).range(16..=8192).prefix("height "));
            ui.add(egui::DragValue::new(dpi).range(72.0..=1200.0).prefix("DPI "));
            ui.checkbox(transparent, "Transparent background");
            ui.label("The window pauses while ray tracing.");
            if ui.button("Export…").clicked() {
                p.actions.push(Action::Export { width: *w, height: *h, dpi: *dpi, transparent: *transparent });
            }
        });
        p.show_export = open;
        let mut viewer = Viewer { panels: p, texture, area: None };
        DockArea::new(&mut self.dock).show_leaf_close_all_buttons(false).show_leaf_collapse_buttons(false).show_inside(ui, &mut viewer);
        viewer.area
    }
}

struct Viewer<'a> { panels: &'a mut Panels, texture: egui::TextureId, area: Area }

impl TabViewer for Viewer<'_> {
    type Tab = Tab;
    fn id(&mut self, tab: &mut Tab) -> egui::Id { egui::Id::unique(*tab as u8) }
    fn title(&mut self, tab: &mut Tab) -> egui::WidgetText {
        match tab { Tab::Viewport => "3D", Tab::Objects => "Objects", Tab::Console => "Console", Tab::Diagram => "2D" }.into()
    }
    fn is_closeable(&self, _: &Tab) -> bool { false }
    fn scroll_bars(&self, tab: &Tab) -> [bool; 2] { [false, *tab == Tab::Objects] }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Tab) {
        let p = &mut *self.panels;
        match tab {
            Tab::Viewport => {
                ui.horizontal_wrapped(|ui| {
                    let mut line = |c: String| p.actions.push(Action::Line(c));
                    for rep in ["cartoon", "sticks", "surface", "lines"] {
                        if ui.button(rep).on_hover_text("Show or hide").clicked() { line(format!("toggle {rep}")); }
                    }
                    if ui.toggle_value(&mut p.hydrogens, "Hydrogens").changed() {
                        line(if p.hydrogens { "show sticks, hydro and rep sticks; show lines, hydro and rep lines" }
                             else { "hide everything, hydro" }.to_string());
                    }
                    if ui.toggle_value(&mut p.labels, "Labels").changed() {
                        line(if p.labels { "label name CA, \"%s%s\" % (resn, resi)" } else { "label all" }.to_string());
                    }
                    if ui.toggle_value(&mut p.white, "White background").changed() {
                        line(format!("bg_color {}", if p.white { "white" } else { "black" }));
                    }
                    if ui.button("Zoom ligand").clicked() { line("zoom organic, 5".to_string()); }
                });
                // OpenGL textures start at the bottom row, so flip V.
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 1.0), egui::pos2(1.0, 0.0));
                let image = egui::Image::new((self.texture, ui.available_size()))
                    .uv(uv).sense(egui::Sense::click_and_drag());
                let response = ui.add(image);
                self.area = Some((response.rect, response.contains_pointer()));
            }
            Tab::Diagram => p.diagram.show(ui, &mut p.actions),
            Tab::Objects => {
                for (name, enabled, selection) in &mut p.objects {
                    ui.horizontal(|ui| {
                        let label = if *selection { format!("({name})") } else { name.clone() };
                        if ui.checkbox(enabled, label).changed() {
                            let verb = if *enabled { "enable" } else { "disable" };
                            p.actions.push(Action::Call(verb, name.clone()));
                        }
                        if ui.small_button("Zoom").clicked() { p.actions.push(Action::Call("zoom", name.clone())); }
                        ui.menu_button("Show", |ui| {
                            for rep in ["cartoon", "sticks", "surface", "lines"] {
                                for verb in ["show", "hide"] {
                                    if ui.button(format!("{verb} {rep}")).clicked() {
                                        p.actions.push(Action::Line(format!("{verb} {rep}, {name}")));
                                    }
                                }
                            }
                        });
                        if ui.small_button("Delete").clicked() { p.actions.push(Action::Call("delete", name.clone())); }
                    });
                }
            }
            Tab::Console => {
                let height = (ui.available_height() - 28.0).max(0.0);
                egui::ScrollArea::vertical().max_height(height).auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(&p.log).monospace()).selectable(true));
                });
                let r = ui.add(egui::TextEdit::singleline(&mut p.input).desired_width(f32::INFINITY).hint_text("PyMOL command"));
                if r.has_focus() {
                    let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
                    if up || down {
                        p.cursor = if up { p.cursor.saturating_sub(1) } else { (p.cursor + 1).min(p.history.len()) };
                        p.input = p.history.get(p.cursor).cloned().unwrap_or_default();
                    }
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !p.input.trim().is_empty() {
                    let line = std::mem::take(&mut p.input);
                    p.history.push(line.clone());
                    p.cursor = p.history.len();
                    p.actions.push(Action::Line(line));
                    r.request_focus();
                }
            }
        }
    }
}
