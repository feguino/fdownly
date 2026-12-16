use crate::{pairing::write_private, state::AppState};
use std::{fs, io, path::Path};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

const FILES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/extensions.rs"));
const HELP: &str = "Keep FDownly running and load one extension within five minutes for automatic pairing.\n\nChrome or Edge: open Extensions, enable Developer mode, choose Load unpacked and select chrome-mv3.\n\nFirefox: open about:debugging#/runtime/this-firefox, choose Load Temporary Add-on and select firefox-mv2/manifest.json. Firefox removes temporary add-ons on restart.\n\nFor another browser, repeat setup from Settings → Browser integration.";

fn unpack(root: &Path, setup: &[u8]) -> io::Result<()> {
    for &(name, bytes) in FILES {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, bytes)?;
    }
    for name in ["chrome-mv3", "firefox-mv2"] {
        write_private(&root.join(name).join("setup.json"), setup)?;
    }
    Ok(())
}

fn prepare(state: &AppState) -> Result<(), String> {
    let port = state
        .integration
        .status(false)
        .listening_port
        .ok_or("Start the browser integration server first.")?;
    if FILES.is_empty() {
        return Err("This build has no bundled extensions.".into());
    }
    let root = state.data_dir.join("browser-extensions");
    let setup = serde_json::json!({"port": port, "code": state.pairing.start_code().code});
    let result = unpack(&root, setup.to_string().as_bytes())
        .map_err(|e| e.to_string())
        .and_then(|_| opener::open(&root).map_err(|e| e.to_string()));
    if result.is_err() {
        state.pairing.cancel_code();
    }
    result
}

#[tauri::command]
pub fn setup_extensions(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    prepare(&state)?;
    app.dialog()
        .message(HELP)
        .title("Browser setup")
        .show(|_| {});
    Ok(())
}

pub fn offer_setup(app: &AppHandle) {
    let state = app.state::<AppState>();
    if FILES.is_empty() || state.portable || state.pairing.status().paired {
        return;
    }
    let marker = state.data_dir.join("browser-setup-offered");
    if fs::File::create_new(marker).is_err() {
        return;
    }
    let handle = app.clone();
    app.dialog().message("Set up the bundled browser extension now? You can also do this later in Settings → Browser integration.")
        .title("FDownly browser integration")
        .buttons(MessageDialogButtons::YesNo)
        .show(move |accepted| {
            if accepted {
                if let Err(error) = setup_extensions(handle.clone(), handle.state()) {
                    handle.dialog().message(error).show(|_| {});
                }
            }
        });
}
