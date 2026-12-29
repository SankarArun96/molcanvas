//! Thin wrapper over PyMOL's Python instance API (`pymol2.SingletonPyMOL`).
//! There is no C FFI: the core is the Python extension `pymol._cmd`.

pub mod plugins;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::marker::PhantomData;

/// The single PyMOL instance. `!Send`: create, use and drop it on one thread.
pub struct PyMol {
    instance: Py<PyAny>,
    _main_thread: PhantomData<*const ()>,
}

impl PyMol {
    pub fn start() -> PyResult<Self> {
        // Must be registered before the interpreter starts.
        {
            use plugins::molcanvas_api;
            pyo3::append_to_inittab!(molcanvas_api);
        }
        Python::attach(|py| {
            let instance = py.import("pymol2")?.getattr("SingletonPyMOL")?.call0()?;
            instance.call_method0("start")?;
            Ok(Self { instance: instance.unbind(), _main_thread: PhantomData })
        })
    }

    /// Start with PyMOL's own GUI chrome off, for drawing into a host viewport.
    pub fn start_embedded() -> PyResult<Self> {
        Python::attach(|py| {
            let options = py.import("pymol")?.getattr("invocation")?.getattr("options")?;
            for name in ["internal_gui", "internal_feedback", "external_gui", "show_splash"] {
                options.setattr(name, 0)?;
            }
            Ok::<_, PyErr>(())
        })?;
        Self::start()
    }

    fn call(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> PyResult<()> {
        Python::attach(|py| self.instance.bind(py).call_method1(name, args).map(|_| ()))
    }

    /// The calls below need a current OpenGL Compatibility context.
    pub fn draw(&self) -> PyResult<()> {
        self.call("draw", ())
    }

    pub fn reshape(&self, width: i32, height: i32) -> PyResult<()> {
        self.call("reshape", (width, height, 1))
    }

    /// `x`, `y` are physical pixels with the origin at the bottom left.
    pub fn button(&self, button: i32, state: i32, x: i32, y: i32, modifiers: i32) -> PyResult<()> {
        self.call("button", (button, state, x, y, modifiers))
    }

    pub fn drag(&self, x: i32, y: i32, modifiers: i32) -> PyResult<()> {
        self.call("drag", (x, y, modifiers))
    }

    pub fn idle(&self) -> PyResult<()> {
        self.call("idle", ())
    }

    pub fn needs_redisplay(&self) -> PyResult<bool> {
        Python::attach(|py| {
            self.instance.bind(py).call_method0("getRedisplay")?.is_truthy()
        })
    }

    /// The 18-number camera description from `cmd.get_view`.
    pub fn view(&self) -> PyResult<Vec<f32>> {
        Python::attach(|py| {
            let kw = PyDict::new(py);
            kw.set_item("quiet", 1)?;
            self.instance.bind(py).getattr("cmd")?.call_method("get_view", (), Some(&kw))?.extract()
        })
    }

    /// Run one line of PyMOL command language. Note that PyMOL reports many
    /// command errors in its feedback log rather than raising.
    pub fn run(&self, command: &str) -> PyResult<()> {
        Python::attach(|py| {
            self.instance.bind(py).getattr("cmd")?.call_method1("do", (command,))?;
            Ok(())
        })
    }

    /// Call a `pymol.cmd` function with real arguments, so paths are never parsed as command text.
    pub fn command(&self, name: &str, args: impl for<'py> pyo3::call::PyCallArgs<'py>) -> PyResult<()> {
        Python::attach(|py| self.instance.bind(py).getattr("cmd")?.call_method1(name, args).map(|_| ()))
    }

    /// Public objects then named selections: (name, enabled, is_selection).
    pub fn objects(&self) -> PyResult<Vec<(String, bool, bool)>> {
        Python::attach(|py| {
            let cmd = self.instance.bind(py).getattr("cmd")?;
            let all: Vec<String> = cmd.call_method1("get_names", ("public_objects",))?.extract()?;
            let mut on: Vec<String> = cmd.call_method1("get_names", ("public_objects", 1))?.extract()?;
            on.extend(cmd.call_method1("get_names", ("public_selections", 1))?.extract::<Vec<String>>()?);
            let sele: Vec<String> = cmd.call_method1("get_names", ("public_selections",))?.extract()?;
            let objects = all.into_iter().map(|n| { let e = on.contains(&n); (n, e, false) });
            let selections = sele.into_iter().map(|n| { let e = on.contains(&n); (n, e, true) });
            Ok(objects.chain(selections).collect())
        })
    }

    /// Drain PyMOL's feedback log. `_get_feedback` is internal to PyMOL and returns None when busy.
    pub fn feedback(&self) -> PyResult<Vec<String>> {
        Python::attach(|py| {
            let lines: Option<Vec<String>> =
                self.instance.bind(py).getattr("cmd")?.call_method0("_get_feedback")?.extract()?;
            Ok(lines.unwrap_or_default())
        })
    }

    /// Main-thread half of an analysis: copy the two selections out of the scene.
    pub fn export_interactions(&self, ligand: &str, receptor: &str) -> PyResult<String> {
        Python::attach(|py| {
            let cmd = self.instance.bind(py).getattr("cmd")?;
            py.import("molcanvas.interactions_prolif")?.call_method1("export", (cmd, ligand, receptor))?.extract()
        })
    }

    pub fn export_plip(&self, ligand: &str, receptor: &str, report: &str) -> PyResult<String> {
        Python::attach(|py| {
            let cmd = self.instance.bind(py).getattr("cmd")?;
            let text: String = py.import("molcanvas.interactions_prolif")?
                .call_method1("export", (cmd, ligand, receptor, false))?.extract()?;
            let json = py.import("json")?;
            let payload = json.call_method1("loads", (text,))?;
            payload.set_item("report", report)?;
            json.call_method1("dumps", (payload,))?.extract()
        })
    }

    pub fn render_interactions(&self, json: &str) -> PyResult<String> {
        Python::attach(|py| {
            let cmd = self.instance.bind(py).getattr("cmd")?;
            py.import("molcanvas.cgo_renderer")?.call_method1("render", (cmd, json))?.extract()
        })
    }

    pub fn clear_interactions(&self) -> PyResult<()> {
        Python::attach(|py| {
            let cmd = self.instance.bind(py).getattr("cmd")?;
            py.import("molcanvas.cgo_renderer")?.call_method1("clear", (cmd,)).map(|_| ())
        })
    }

    pub fn count_atoms(&self, selection: &str) -> PyResult<usize> {
        Python::attach(|py| {
            let kw = PyDict::new(py);
            kw.set_item("quiet", 1)?;
            self.instance
                .bind(py)
                .getattr("cmd")?
                .call_method("count_atoms", (selection,), Some(&kw))?
                .extract()
        })
    }
}

pub fn analyze_plip(payload: &str) -> PyResult<String> {
    Python::attach(|py| py.import("molcanvas.interactions_plip_xml")?.call_method1("analyze", (payload,))?.extract())
}

pub fn warm_up() -> PyResult<()> {
    Python::attach(|py| py.import("molcanvas.interactions_prolif")?.call_method0("warm_up").map(|_| ()))
}

/// ProLIF on an exported payload. Needs no PyMOL, so it may run on a worker thread.
pub fn analyze(payload: &str) -> PyResult<String> {
    Python::attach(|py| py.import("molcanvas.interactions_prolif")?.call_method1("analyze", (payload,))?.extract())
}

impl Drop for PyMol {
    fn drop(&mut self) {
        Python::attach(|py| {
            if let Err(e) = self.instance.bind(py).call_method0("stop") {
                e.print(py);
            }
        });
    }
}
