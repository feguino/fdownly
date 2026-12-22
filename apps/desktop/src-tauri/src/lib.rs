//! FDownly Desktop Application
//!
//! Tauri-based desktop application for FDownly.

mod browser_server;
mod clipboard_watch;
mod commands;
mod extensions;
mod file_actions;
mod folders;
mod integration;
mod keep_awake;
mod taskbar;
mod log_forward;
mod msix;
mod native_host;
mod network;
mod pairing;
mod player;
mod power;
mod storage_mode;
mod startup;
mod state;
mod torrent_links;
mod tools;
mod videos;
mod window_manager;

use state::AppState;
use tauri::{Emitter, Listener, Manager};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// Jobs that run without a window, and their exit code: a browser started
/// FDownly to pair its extension, or the uninstaller asks it to remove its
/// registration with the browsers.
pub fn run_without_window() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().skip(1).any(|a| a == "--unregister-browsers") {
        return Some(native_host::unregister());
    }
    native_host::caller(&args).map(native_host::serve)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // WebKitGTK reads this during initialization. Set it before starting Tauri
    // or spawning any threads.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
        && match std::env::var_os("XDG_SESSION_TYPE") {
            Some(session) => session == "wayland",
            None => std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty()),
        }
    {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }

    // Initialize logging
    let filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        if cfg!(debug_assertions) {
            tracing_subscriber::EnvFilter::new("debug")
        } else {
            tracing_subscriber::EnvFilter::new("info")
        }
    });

    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .with(log_forward::TauriLogForwardLayer::default())
        .init();

    let portable_dir = storage_mode::portable_data_dir().expect("Could not resolve portable storage");
    let mut context = tauri::generate_context!();
    if portable_dir.is_some() {
        for window in &mut context.config_mut().app.windows {
            window.create = false;
        }
    }

    tauri::Builder::default()
        // Must be first: a second launch hands over to this one and exits.
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            startup::show_main_window(app);
            // A magnet link or .torrent file opened while FDownly runs.
            torrent_links::deliver(app, torrent_links::from_args(&args, Some(std::path::Path::new(&cwd))));
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![startup::BACKGROUND_ARG]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(msix::distribution_plugin())
        // .plugin(tauri_plugin_drag::init()) // DISABLED: Causes crash on macOS
        .setup(move |app| {
            // Enable forwarding Rust logs to the frontend Dev Console.
            log_forward::set_app_handle(app.handle().clone());

            // Initialize application state synchronously using block_on
            let portable = portable_dir.is_some();
            let data_dir = match portable_dir {
                Some(dir) => dir,
                None => app.path().app_data_dir()?,
            };
            if portable {
                for config in &app.config().app.windows {
                    tauri::WebviewWindowBuilder::from_config(app, config)?
                        .data_directory(data_dir.join("webview"))
                        .build()?;
                }
            }

            // Create state synchronously to ensure it's ready before app starts
            let state = tauri::async_runtime::block_on(async {
                AppState::new(data_dir, portable).await
            });

            match state {
                Ok(state) => {
                    // Start at sign-in: make the OS entry match the saved setting.
                    if !portable {
                        let handle = app.handle().clone();
                        let core = state.core.clone();
                        tauri::async_runtime::spawn(async move {
                            let guard = core.read().await;
                            let Some(core) = guard.as_ref() else { return };
                            let mut settings = core.get_settings().await;
                            let actual = startup::reconcile(&handle, settings.start_on_boot);
                            if actual != settings.start_on_boot {
                                settings.start_on_boot = actual;
                                let _ = core.update_settings(settings).await;
                            }
                        });
                    }

                    // Start forwarding core events to frontend
                    state.start_event_forwarding(app.handle().clone());

                    // Hold off sleep while downloads run (Settings ▸ General ▸ Sleep).
                    keep_awake::start(state.core.clone());
                    taskbar::start(app.handle().clone(), state.core.clone());

                    // Settings hears of a browser that paired without a code.
                    let handle = app.handle().clone();
                    state.pairing.on_paired(move |status| {
                        tracing::info!("Browser extension paired automatically");
                        let _ = handle.emit("browser-pairing-changed", status);
                    });
                    native_host::register(state.data_dir.clone(), state.portable);

                    app.manage(state);
                    extensions::refresh(&app.state::<AppState>());
                    tools::start(app.handle());
                    app.state::<AppState>().start_browser_server(app.handle().clone());
                    tracing::info!("FDownly initialized successfully");
                }
                Err(e) => {
                    tracing::error!("Failed to initialize FDownly: {}", e);
                    // Return error to prevent app from starting with broken state
                    return Err(e.to_string().into());
                }
            }

            // Handle deep links (from browser extension)
            // The deep-link plugin emits events that we listen for
            let app_handle = app.handle().clone();
            app.listen("deep-link://new-url", move |event| {
                // The payload is a JSON list of URLs.
                let payload = event.payload();
                let urls: Vec<String> = serde_json::from_str(payload)
                    .unwrap_or_else(|_| payload.lines().map(str::to_string).collect());
                for url in urls.iter().map(|u| u.trim()) {
                    if torrent_links::is_magnet(url) {
                        torrent_links::deliver(&app_handle, vec![torrent_links::TorrentRequest {
                            magnet: Some(url.to_string()),
                            file_path: None,
                        }]);
                        continue;
                    }
                    if let Some(path) = url.strip_prefix("fdownly://").or_else(|| url.strip_prefix("dlman://")) {
                        // Parse URL to extract action
                        if path.starts_with("add-download") {
                            // Extract download URL from query params if present
                            let download_url = if let Some(query_start) = path.find('?') {
                                let query = &path[query_start + 1..];
                                query
                                    .split('&')
                                    .find(|param| param.starts_with("url="))
                                    .and_then(|param| {
                                        let encoded = param.strip_prefix("url=")?;
                                        urlencoding::decode(encoded).ok().map(|s| s.to_string())
                                    })
                            } else {
                                None
                            };

                            // Show add download popup
                            if let Some(state) = app_handle.try_state::<AppState>() {
                                let _ = state.window_manager.show_add_download_popup(&app_handle, download_url);
                            }
                        }
                    }
                }
            });

            // Started by opening a magnet link or .torrent file.
            let launch_args: Vec<String> = std::env::args().collect();
            let cwd = std::env::current_dir().ok();
            torrent_links::deliver(app.handle(), torrent_links::from_args(&launch_args, cwd.as_deref()));

            // The window starts hidden (tauri.conf.json); show it unless
            // started at sign-in with "Start hidden in the tray" on.
            let start_hidden = app
                .try_state::<AppState>()
                .map(|state| {
                    tauri::async_runtime::block_on(async {
                        let guard = state.core.read().await;
                        match guard.as_ref() {
                            Some(core) => core.get_settings().await.start_hidden,
                            None => true,
                        }
                    })
                })
                .unwrap_or(true);
            if !(startup::started_in_background() && start_hidden) {
                startup::show_main_window(app.handle());
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            tools::media_tools,
            tools::manage_media_tool,
            // Download commands
            commands::add_download,
            commands::add_downloads_batch,
            commands::inspect_torrent,
            commands::add_torrent,
            commands::pause_download,
            commands::resume_download,
            commands::set_download_checksum,
            commands::verify_download_checksum,
            commands::get_mirrors,
            commands::import_metalink,
            commands::add_mirrors,
            commands::update_mirror,
            commands::remove_mirror,
            commands::set_mirror_strategy,
            commands::test_mirrors,
            commands::retry_download,
            commands::finish_recording,
            commands::cancel_download,
            commands::delete_download,
            commands::update_download,
            commands::get_downloads,
            commands::probe_link,
            commands::probe_links,
            commands::start_media_download,
            // Package commands
            commands::get_packages,
            commands::create_package,
            commands::update_package,
            commands::delete_package,
            commands::set_package_membership,
            // Scheduling commands
            commands::get_scheduling,
            commands::set_download_priority,
            commands::reorder_queue,
            commands::move_downloads,
            commands::get_archive_sets,
            commands::get_extraction_tasks,
            commands::get_extraction_policy,
            commands::set_extraction_policy,
            commands::preview_extract_destination,
            commands::extract_archive,
            commands::retry_extraction,
            commands::cancel_extraction,
            commands::get_extraction_conflicts,
            commands::resolve_extraction_conflicts,
            commands::set_archive_password,
            commands::clear_extraction_tasks,
            commands::get_disk_space,
            browser_server::renew_download_link,
            network::temporary_speed,
            network::network_cost,
            network::set_network_blocked,
            network::network_adapters,
            network::missing_network_adapter,
            commands::get_statistics,
            commands::clear_statistics,
            folders::is_folder_link,
            folders::look_up_folder,
            folders::add_folder,
            player::play_download,
            player::play_elsewhere,
            videos::video_link_kind,
            videos::look_up_video,
            videos::add_video,
            videos::add_playlist,
            commands::browser_pairing_status,
            extensions::installed_browsers,
            extensions::add_extension,
            extensions::setup_pending,
            extensions::finish_setup,
            commands::browser_pairing_start,
            commands::browser_pairing_cancel,
            commands::browser_integration_status,
            commands::set_clipboard_watch,
            commands::read_link_file,
            commands::write_link_file,
            commands::browser_pairing_revoke,
            // Queue commands
            commands::get_queues,
            commands::create_queue,
            commands::update_queue,
            commands::delete_queue,
            commands::start_queue,
            commands::stop_queue,
            commands::get_queue_schedules,
            // Settings commands
            commands::get_settings,
            commands::update_settings,
            // Credentials commands
            commands::get_credentials,
            commands::add_credential,
            commands::update_credential,
            commands::delete_credential,
            commands::secret_store_available,
            commands::get_remembered_archive_passwords,
            commands::forget_archive_password,
            commands::save_archive_password,
            commands::reveal_archive_password,
            // Data commands
            commands::export_data,
            commands::import_data,
            // File system commands
            commands::show_in_folder,
            commands::open_folder,
            power::run_power_action,
            power::supported_power_actions,
            keep_awake::keep_awake_supported,
            torrent_links::take_pending_torrent_requests,
            torrent_links::torrent_handler_status,
            torrent_links::set_torrent_handler,
            torrent_links::open_default_apps_settings,
            commands::torrent_engine_status,
            commands::torrent_details,
            commands::open_file,
            commands::delete_file_only,
            commands::file_exists,
            commands::execute_post_action,
            commands::move_download_file,
            commands::rename_download,
            // Window commands
            commands::show_add_download_popup,
            // Dev commands
            commands::open_devtools,
            commands::clear_all_downloads,
        ])
        .run(context)
        .expect("error while running tauri application");
}
