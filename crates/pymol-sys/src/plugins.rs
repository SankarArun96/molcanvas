//! `molcanvas_api`, the module user plugins import.
use pyo3::prelude::*;
use std::sync::Mutex;

static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
static MENU: Mutex<Vec<(String, Py<PyAny>)>> = Mutex::new(Vec::new());

#[pymodule]
pub mod molcanvas_api {
    use super::*;

    /// Print a line to the Console panel.
    #[pyfunction]
    fn log(message: String) {
        LOG.lock().unwrap().push(message);
    }

    /// Add an entry to the Plugins menu. A later entry with the same label replaces it.
    #[pyfunction]
    fn add_menu_item(label: String, callback: Py<PyAny>) {
        let mut menu = MENU.lock().unwrap();
        menu.retain(|(l, _)| *l != label);
        menu.push((label, callback));
    }
}

pub fn take_log() -> Vec<String> {
    std::mem::take(&mut LOG.lock().unwrap())
}

pub fn menu_labels() -> Vec<String> {
    MENU.lock().unwrap().iter().map(|(l, _)| l.clone()).collect()
}

/// Run a user's file. A failing plugin returns its traceback instead of unwinding.
pub fn load(path: &str) -> PyResult<Option<String>> {
    Python::attach(|py| py.import("molcanvas.plugin_loader")?.call_method1("load", (path,))?.extract())
}

pub fn invoke(label: &str) -> PyResult<Option<String>> {
    Python::attach(|py| {
        // Release the lock before calling: the callback may add menu items.
        let callback = MENU.lock().unwrap().iter().find(|(l, _)| l == label).map(|(_, c)| c.clone_ref(py));
        match callback {
            Some(c) => py.import("molcanvas.plugin_loader")?.call_method1("call", (c,))?.extract(),
            None => Ok(None),
        }
    })
}
