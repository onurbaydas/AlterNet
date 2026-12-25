//! Backend of the AlterNet desktop browser.

mod commands;
mod protocol;
mod state;

use state::{State, lock};
use tauri::{AppHandle, Emitter, Manager, WebviewWindowBuilder};
use tauri_plugin_deep_link::DeepLinkExt;

pub fn run() {
    alternet_core::init_tracing("warn");
    tauri::Builder::default()
        // Must come first: a second start only hands its link to the first.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            focus(app);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(State::default())
        .register_asynchronous_uri_scheme_protocol("alter", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                responder.respond(protocol::respond(&app, request).await);
            });
        })
        .setup(|app| {
            open_window(app)?;
            listen_for_links(app);
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = state::start(&handle, None).await {
                    tracing::error!("start failed: {e:?}");
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_state,
            commands::start,
            commands::set_identity_password,
            commands::get_settings,
            commands::save_settings,
            commands::clear_history,
            commands::network_status,
            commands::connect_peer,
            commands::open_address,
            commands::unlock_site,
            commands::set_scripts,
            commands::pick_path,
            commands::download_site,
            commands::search_tag,
            commands::publish_site,
            commands::own_site,
            commands::list_pins,
            commands::pin_site,
            commands::unpin_site,
            commands::get_names,
            commands::set_name,
            commands::remove_name,
            commands::set_trusted,
            commands::set_zone,
            commands::set_names_shared,
            commands::followed_boards,
            commands::follow_board,
            commands::unfollow_board,
            commands::load_board,
            commands::post_to_board,
            commands::hide_author,
            commands::app_info,
            commands::set_app_permissions,
            commands::run_app,
            commands::open_external,
            commands::take_pending_link,
        ])
        .run(tauri::generate_context!())
        .expect("the application window could not be started");
}

fn open_window(app: &tauri::App) -> tauri::Result<()> {
    let config = app
        .config()
        .app
        .windows
        .first()
        .expect("tauri.conf.json describes the window");
    let builder = WebviewWindowBuilder::from_config(app, config)?
        // The window never leaves the user interface. On Linux and macOS this is
        // also asked for the frames that show sites; their sandbox keeps them
        // from navigating the window itself.
        .on_navigation(|url| {
            url.scheme() == "alter"
                || matches!(url.host_str(), Some("localhost" | "tauri.localhost"))
        });
    // Pages come from the handler above, so the web view needs no network. A
    // proxy that does not exist stops anything a page might still try, such as
    // looking up a host name in advance.
    #[cfg(all(not(target_os = "macos"), not(debug_assertions)))]
    let builder = builder.proxy_url("http://127.0.0.1:9".parse().expect("valid address"));
    #[cfg(windows)]
    let builder = builder.additional_browser_args(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --force-webrtc-ip-handling-policy=disable_non_proxied_udp",
    );
    builder.build()?;
    Ok(())
}

fn listen_for_links(app: &tauri::App) {
    let handle = app.handle().clone();
    app.deep_link().on_open_url(move |event| {
        for url in event.urls() {
            receive_link(&handle, url.as_str());
        }
    });
    if let Ok(Some(urls)) = app.deep_link().get_current() {
        for url in urls {
            receive_link(app.handle(), url.as_str());
        }
    }
    // Installers register the scheme. An AppImage has none.
    #[cfg(target_os = "linux")]
    if std::env::var_os("APPIMAGE").is_some() {
        let handle = app.handle().clone();
        // Runs external programs: keep it off the main thread.
        std::thread::spawn(move || {
            if let Err(e) = handle.deep_link().register_all() {
                tracing::warn!("could not register alter:// links: {e}");
            }
        });
    }
}

fn receive_link(app: &AppHandle, url: &str) {
    if !commands::is_alter_link(url) {
        tracing::warn!("ignored a link that is not an address");
        return;
    }
    *lock(&app.state::<State>().pending_link) = Some(url.to_string());
    let _ = app.emit("deep-link", url);
    focus(app);
}

fn focus(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}
