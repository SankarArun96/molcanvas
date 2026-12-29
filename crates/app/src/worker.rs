//! Background analysis. PyMOL itself is never touched from here.
use std::sync::mpsc::{channel, Receiver, Sender};

pub enum AppCommand { Analyze(String), ImportPlip(String) }
pub enum AppEvent { Analyzed(Result<String, String>) }

pub fn spawn() -> (Sender<AppCommand>, Receiver<AppEvent>) {
    let (command_tx, command_rx) = channel();
    let (event_tx, event_rx) = channel();
    std::thread::spawn(move || {
        if let Err(e) = pymol_sys::warm_up() {
            eprintln!("analysis libraries unavailable: {e}");
        }
        for command in command_rx {
            let result = match command {
                AppCommand::Analyze(payload) => pymol_sys::analyze(&payload),
                AppCommand::ImportPlip(payload) => pymol_sys::analyze_plip(&payload),
            };
            let result = result.map_err(|e| e.to_string()).and_then(|json| {
                // Reject anything that breaks the shared contract before it reaches the scene.
                serde_json::from_str::<crate::schema::Analysis>(&json).map_err(|e| e.to_string())?;
                Ok(json)
            });
            if event_tx.send(AppEvent::Analyzed(result)).is_err() {
                break;
            }
        }
    });
    (command_tx, event_rx)
}
