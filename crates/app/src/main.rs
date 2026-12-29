//! PyMOL in an offscreen FBO inside a docked egui shell.
mod config;
mod coords;
mod diagram;
mod schema;
mod shell;
mod viewport;
mod worker;

use std::error::Error;
use std::ffi::CString;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_glow::EguiGlow;
use glow::HasContext;
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{ContextAttributesBuilder, GlProfile, PossiblyCurrentContext};
use glutin::display::GetGlDisplay;
use glutin::prelude::*;
use glutin::surface::{Surface, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use pymol_sys::PyMol;
use raw_window_handle::HasWindowHandle;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

const SAMPLE: &str = "fab ACDEFGHIKLMNPQRSTVWY, sample, ss=1; show cartoon; show sticks, resn TRP+PHE+TYR; orient";

struct State {
    // Declared first so PyMOL stops while the GL context still exists.
    pymol: PyMol,
    viewport: viewport::Viewport,
    egui: EguiGlow,
    texture: egui::TextureId,
    gl: Arc<glow::Context>,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    window: Window,
    /// PyMOL button currently held after a press inside the viewport.
    held: Option<i32>,
    view_log: Vec<f32>,
    shell: shell::Shell,
    commands: std::sync::mpsc::Sender<worker::AppCommand>,
    events: std::sync::mpsc::Receiver<worker::AppEvent>,
}

#[derive(Default)]
struct App {
    state: Option<State>,
    error: Option<String>,
}

fn system_font() -> Result<Vec<u8>, String> {
    let candidates = [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    candidates
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        .ok_or_else(|| "no system UI font found".to_string())
}

fn init(event_loop: &ActiveEventLoop) -> Result<State, Box<dyn Error>> {
    let attributes = Window::default_attributes()
        .with_title(config::PRODUCT_NAME)
        .with_inner_size(winit::dpi::LogicalSize::new(900.0, 650.0));
    let (window, gl_config) = DisplayBuilder::new()
        .with_window_attributes(Some(attributes))
        .build(event_loop, ConfigTemplateBuilder::new().with_depth_size(24), |mut c| {
            c.next().expect("no GL config")
        })?;
    let window = window.ok_or("no window")?;
    let display = gl_config.display();
    let handle = window.window_handle()?.as_raw();
    let context_attributes = ContextAttributesBuilder::new()
        .with_profile(GlProfile::Compatibility)
        .build(Some(handle));
    let surface_attributes = window.build_surface_attributes(Default::default())?;
    let surface = unsafe { display.create_window_surface(&gl_config, &surface_attributes)? };
    let context = unsafe { display.create_context(&gl_config, &context_attributes)? }
        .make_current(&surface)?;
    let load = |s: &std::ffi::CStr| display.get_proc_address(s);
    let gl = Arc::new(unsafe {
        glow::Context::from_loader_function(|s| load(&CString::new(s).expect("GL symbol name")))
    });

    let mut egui = EguiGlow::new(event_loop, gl.clone(), None, None, true);
    let mut fonts = egui::FontDefinitions::empty();
    fonts
        .font_data
        .insert("system".into(), Arc::new(egui::FontData::from_owned(system_font()?)));
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.entry(family).or_default().push("system".into());
    }
    egui.egui_ctx.set_fonts(fonts);

    let viewport = unsafe { viewport::Viewport::new(&gl, load)? };
    let texture = egui.painter.register_native_texture(viewport.color);
    let pymol = PyMol::start_embedded()?;
    let startup = std::env::var("MOLCANVAS_STARTUP").unwrap_or_default();
    for command in SAMPLE.split(';').chain(startup.split(';')) {
        if !command.trim().is_empty() {
            pymol.run(command.trim())?;
        }
    }
    let (commands, events) = worker::spawn();
    Ok(State { commands, events, pymol, viewport, egui, texture, gl, surface, context, window, held: None, view_log: Vec::new(), shell: shell::Shell::new() })
}

impl State {
    fn frame(&mut self) -> Result<(), Box<dyn Error>> {
        let mut area = None;
        let mut events = Vec::new();
        let texture = self.texture;
        let shell = &mut self.shell;
        self.egui.run(&self.window, |ui| {
            area = shell.show(ui, texture);
            events = ui.input(|i| i.events.clone());
        });
        self.receive();
        self.apply();
        let ppp = self.egui.egui_ctx.pixels_per_point();
        // No area means the 3D tab is hidden behind another tab.
        let (rect, hovered) = area.unwrap_or((egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1.0, 1.0)), false));

        let size = coords::pixel_size(rect.width(), rect.height(), ppp);
        let resized = unsafe { self.viewport.resize(&self.gl, size)? };
        if resized {
            self.pymol.reshape(size.0, size.1)?;
        }
        self.forward(rect, hovered, ppp, &events)?;
        self.pymol.idle()?;
        if self.pymol.needs_redisplay()? || resized {
            let pymol = &self.pymol;
            unsafe { self.viewport.render(&self.gl, || pymol.draw())? };
        }

        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl.clear_color(0.1, 0.1, 0.1, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        self.egui.paint(&self.window);
        self.surface.swap_buffers(&self.context)?;

        if std::env::var_os("MOLCANVAS_LOG_VIEW").is_some() {
            let view = self.pymol.view()?;
            if view != self.view_log {
                println!("VIEW size={}x{} {:?}", size.0, size.1, view);
                self.view_log = view;
            }
        }
        Ok(())
    }

    fn receive(&mut self) {
        while let Ok(worker::AppEvent::Analyzed(result)) = self.events.try_recv() {
            self.shell.panels.busy = false;
            let message = result.and_then(|json| {
                let message = self.pymol.render_interactions(&json).map_err(|e| e.to_string())?;
                self.shell.panels.diagram.set(serde_json::from_str(&json).map_err(|e| e.to_string())?);
                Ok::<_, String>(message)
            });
            let message = message.unwrap_or_else(|e| e);
            self.shell.panels.log.push_str(&format!("{message}\n"));
        }
    }

    fn apply(&mut self) {
        for line in pymol_sys::plugins::take_log() {
            self.shell.panels.log.push_str(&line);
            self.shell.panels.log.push('\n');
        }
        for action in std::mem::take(&mut self.shell.panels.actions) {
            if let Err(e) = self.perform(action) {
                self.shell.panels.log.push_str(&format!("{e}\n"));
            }
        }
        match self.pymol.feedback() {
            Ok(lines) => lines.iter().for_each(|l| {
                self.shell.panels.log.push_str(l);
                self.shell.panels.log.push('\n');
            }),
            Err(e) => self.shell.panels.log.push_str(&format!("{e}\n")),
        }
        match self.pymol.objects() {
            Ok(objects) => self.shell.panels.objects = objects,
            Err(e) => eprintln!("object list: {e}"),
        }
    }

    fn import_plip(&mut self, ligand: &str, receptor: &str, path: &std::path::Path) -> Result<(), Box<dyn Error>> {
        let report = std::fs::read_to_string(path)?;
        let payload = self.pymol.export_plip(ligand, receptor, &report)?;
        self.commands.send(worker::AppCommand::ImportPlip(payload))?;
        self.shell.panels.busy = true;
        Ok(())
    }

    fn perform(&mut self, action: shell::Action) -> Result<(), Box<dyn Error>> {
        use shell::Action;
        let dialog = || rfd::FileDialog::new().set_parent(&self.window);
        let text = |p: std::path::PathBuf| p.into_os_string().into_string().map_err(|_| "path is not valid Unicode");
        match action {
            Action::Line(line) => self.pymol.run(&line)?,
            Action::Call(name, target) => self.pymol.command(name, (target,))?,
            Action::Analyze(ligand, receptor) => {
                let payload = self.pymol.export_interactions(&ligand, &receptor)?;
                self.commands.send(worker::AppCommand::Analyze(payload))?;
                self.shell.panels.busy = true;
            }
            Action::ClearOverlays => {
                self.pymol.clear_interactions()?;
                self.shell.panels.diagram.clear();
            }
            Action::ImportPlip(ligand, receptor) => {
                if let Some(p) = dialog().add_filter("PLIP report", &["xml"]).pick_file() {
                    self.import_plip(&ligand, &receptor, &p)?;
                }
            }
            Action::SaveDiagram(png) => {
                let ext = if png { "png" } else { "svg" };
                let file = format!("interactions.{ext}");
                if let Some(p) = dialog().add_filter(ext, &[ext]).set_file_name(file).save_file() {
                    self.shell.panels.diagram.save(&p, png)?;
                }
            }
            Action::LoadPlugin => {
                if let Some(p) = dialog().add_filter("Python plugin", &["py"]).pick_file() {
                    if let Some(trace) = pymol_sys::plugins::load(&text(p)?)? {
                        return Err(trace.into());
                    }
                }
            }
            Action::RunPlugin(label) => {
                if let Some(trace) = pymol_sys::plugins::invoke(&label)? {
                    return Err(trace.into());
                }
            }
            Action::Open => {
                let filter = ["pdb", "cif", "sdf", "mol2", "pse"];
                if let Some(p) = dialog().add_filter("Structures", &filter).pick_file() {
                    self.pymol.command("load", (text(p)?,))?;
                }
            }
            Action::RunScript => {
                if let Some(p) = dialog().add_filter("PyMOL script", &["pml"]).pick_file() {
                    self.pymol.run(&format!("@{}", text(p)?))?;
                }
            }
            Action::Save => {
                if let Some(p) = dialog().add_filter("PyMOL session", &["pse"]).set_file_name("session.pse").save_file() {
                    self.pymol.command("save", (text(p)?,))?;
                }
            }
            Action::Export { width, height, dpi, transparent } => {
                if let Some(p) = dialog().add_filter("PNG", &["png"]).set_file_name("molcanvas.png").save_file() {
                    self.pymol.command("set", ("ray_opaque_background", i32::from(!transparent)))?;
                    // cmd.png(filename, width, height, dpi, ray)
                    self.pymol.command("png", (text(p)?, width, height, dpi, 1))?;
                }
            }
        }
        Ok(())
    }

    fn forward(&mut self, rect: egui::Rect, hovered: bool, ppp: f32, events: &[egui::Event]) -> Result<(), Box<dyn Error>> {
        let map = |p: egui::Pos2| coords::to_pymol((p.x, p.y), (rect.min.x, rect.min.y), rect.height(), ppp);
        let mods = |m: egui::Modifiers| coords::modifiers(m.shift, m.ctrl, m.alt);
        let (mut pointer, current) = self
            .egui
            .egui_ctx
            .input(|i| (i.pointer.latest_pos(), i.modifiers));
        for event in events {
            match *event {
                egui::Event::PointerButton { pos, button, pressed, modifiers, .. } => {
                    let code = match button {
                        egui::PointerButton::Primary => coords::BUTTON_LEFT,
                        egui::PointerButton::Middle => coords::BUTTON_MIDDLE,
                        egui::PointerButton::Secondary => coords::BUTTON_RIGHT,
                        _ => continue,
                    };
                    let (x, y) = map(pos);
                    if pressed && self.held.is_none() && hovered && rect.contains(pos) {
                        self.pymol.button(code, 0, x, y, mods(modifiers))?;
                        self.held = Some(code);
                    } else if !pressed && self.held == Some(code) {
                        self.pymol.button(code, 1, x, y, mods(modifiers))?;
                        self.held = None;
                    }
                }
                egui::Event::PointerMoved(pos) => {
                    pointer = Some(pos);
                    if self.held.is_some() {
                        let (x, y) = map(pos);
                        self.pymol.drag(x, y, mods(current))?;
                    }
                }
                egui::Event::MouseWheel { delta, modifiers, .. } => {
                    let Some(pos) = pointer.filter(|p| hovered && rect.contains(*p)) else { continue };
                    if delta.y == 0.0 {
                        continue;
                    }
                    let code = if delta.y > 0.0 { coords::WHEEL_UP } else { coords::WHEEL_DOWN };
                    let (x, y) = map(pos);
                    self.pymol.button(code, 0, x, y, mods(modifiers))?;
                    self.pymol.button(code, 1, x, y, mods(modifiers))?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        match init(event_loop) {
            Ok(state) => self.state = Some(state),
            Err(e) => {
                self.error = Some(e.to_string());
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(state) = self.state.as_mut() else { return };
        let response = state.egui.on_window_event(&state.window, &event);
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(s) => {
                if let (Some(w), Some(h)) = (NonZeroU32::new(s.width), NonZeroU32::new(s.height)) {
                    state.surface.resize(&state.context, w, h);
                }
                state.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = state.frame() {
                    self.error = Some(e.to_string());
                    event_loop.exit();
                }
            }
            _ if response.repaint => state.window.request_redraw(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(state) = &self.state {
            // About 30 Hz so PyMOL's idle work and pending redraws are serviced.
            state.window.request_redraw();
            event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(33)));
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(mut state) = self.state.take() {
            unsafe { state.viewport.destroy(&state.gl) };
            state.egui.destroy();
        }
    }
}

/// In a bundle, use only the Python shipped beside the executable, never the user's own.
fn pin_bundled_python() {
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) else { return };
    let home = dir.join("runtime");
    if home.is_dir() {
        // Runs first in main, before any other thread exists.
        std::env::set_var("PYTHONHOME", &home);
        std::env::set_var("PYTHONPATH", home.join("Lib").join("site-packages"));
        std::env::set_var("PYTHONNOUSERSITE", "1");
        std::env::set_var("PYMOL_DATA", dir.join("pymol_data"));
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    pin_bundled_python();
    let event_loop = EventLoop::new()?;
    let mut app = App::default();
    event_loop.run_app(&mut app)?;
    match app.error {
        Some(e) => Err(e.into()),
        None => Ok(())
    }
}
