#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use arun_runtime::{
    autostart, parse_launch_flags, resolve_app_paths, version_banner, AppState, OverlayCommand,
    WindowHandles,
};
use gpui::{App, AppContext, QuitMode};
use gpui_platform::application;

use arun_gpui::app_bridge::{
    spawn_startup_update_check, spawn_tray_forwarder, spawn_wallpaper_refresh, start_bridge_loop,
    ArunStore, BridgeMessage, GpuiRuntimeSink,
};
use arun_gpui::platform::{
    read_system_look, spawn_system_look_watcher, SingleInstanceGuard, SingleInstanceOutcome,
};
use arun_gpui::tray::ArunTray;
use arun_gpui::ui::components::register_text_input_keybindings;
use arun_gpui::ui::windows::open_all_windows;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flags = parse_launch_flags(&args);
    if flags.show_version {
        println!("{}", version_banner());
        return;
    }

    let instance_guard = match SingleInstanceGuard::acquire() {
        Ok(SingleInstanceOutcome::Primary(guard)) => Some(Arc::new(Mutex::new(Some(guard)))),
        Ok(SingleInstanceOutcome::AlreadyRunning) => {
            return;
        }
        Err(err) => {
            eprintln!("single-instance guard warning: {err}");
            None
        }
    };

    if let Err(err) = arun_core::init_logging(cfg!(debug_assertions)) {
        eprintln!("failed to initialize ARUN logging: {err}");
    }

    let paths = resolve_app_paths(flags.portable);
    let app_state = match AppState::initialize(paths.config_path, paths.learning_db_path.as_deref())
    {
        Ok(state) => Arc::new(state),
        Err(err) => {
            eprintln!("failed to initialize ARUN state: {err}");
            return;
        }
    };

    app_state.set_portable(paths.portable);
    app_state.set_resource_dir(paths.resource_dir);
    app_state.reload_autocorrect_from_resource_dir();

    let cfg = app_state.get_config();
    if cfg.general.start_with_windows {
        if let Err(err) = autostart::sync_autostart(true, paths.portable) {
            tracing::warn!(
                error = %err,
                "failed to synchronize Windows autostart registry entry"
            );
        }
    }

    let initial_status = app_state.get_typing_status();
    let check_updates_on_startup = cfg.general.check_updates;
    let is_portable = paths.portable;

    let instance_guard_for_run = instance_guard.clone();

    application().run(move |cx: &mut App| {
        cx.set_quit_mode(QuitMode::Explicit);
        register_text_input_keybindings(cx);

        let (bridge_tx, bridge_rx) = async_channel::unbounded();
        let sink = Arc::new(GpuiRuntimeSink::new(bridge_tx.clone()));
        app_state.set_event_sink(sink);

        if let Some(guard_lock) = &instance_guard_for_run {
            let wake_tx = bridge_tx.clone();
            if let Ok(guard_opt) = guard_lock.lock() {
                if let Some(guard) = guard_opt.as_ref() {
                    guard.spawn_activation_listener(move || {
                        let _ = wake_tx
                            .try_send(BridgeMessage::Overlay(OverlayCommand::ShowMainWindow));
                    });
                }
            }
        }

        let (tray_tx, tray_rx) = async_channel::unbounded();
        let tray = match ArunTray::new(&initial_status, tray_tx) {
            Ok(tray) => Some(Rc::new(tray)),
            Err(err) => {
                tracing::warn!(error = %err, "failed to create system tray icon");
                None
            }
        };

        let handles = Arc::new(WindowHandles::default());
        let initial_look = read_system_look();
        let store_guard = instance_guard_for_run.clone();
        let store = cx.new(|cx| {
            let mut store = ArunStore::new(Arc::clone(&app_state), handles, initial_look.dark);
            store.apply_system_look(initial_look, cx);
            store.set_instance_guard(store_guard);
            store
        });

        let (watch_tx, watch_rx) = async_channel::unbounded();
        spawn_system_look_watcher(watch_tx);
        let bridge_watch_tx = bridge_tx.clone();
        cx.spawn(async move |_cx: &mut gpui::AsyncApp| {
            while let Ok(evt) = watch_rx.recv().await {
                if bridge_watch_tx
                    .send(BridgeMessage::SystemWatch(evt))
                    .await
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        spawn_wallpaper_refresh(bridge_tx.clone());
        if check_updates_on_startup {
            spawn_startup_update_check(bridge_tx.clone(), is_portable);
        }

        spawn_tray_forwarder(tray_rx, bridge_tx.clone(), cx);
        start_bridge_loop(bridge_rx, bridge_tx, store.clone(), tray, cx);
        open_all_windows(store, flags, cx);
    });
}
