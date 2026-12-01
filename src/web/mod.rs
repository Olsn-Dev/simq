//! The web app: what the browser needs instead of the desktop's file system,
//! threads and blocking HTTP. The rest of the app (the interface, the event
//! format, the replay and the `Client`) is the same code as on the desktop.

pub mod files;
pub mod github;
pub mod storage;
pub mod transport;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// Calls `f` every `ms` milliseconds for as long as the page is open.
pub fn every(ms: i32, f: fn()) {
    let callback = Closure::<dyn FnMut()>::new(f);
    if let Some(window) = web_sys::window() {
        let _ = window.set_interval_with_callback_and_timeout_and_arguments_0(
            callback.as_ref().unchecked_ref(),
            ms,
        );
    }
    // The timer lives as long as the page.
    callback.forget();
}

/// Waits `ms` milliseconds without blocking the page.
pub async fn sleep(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// Removes everything SimQ has saved in this browser (the team key, the
/// settings and the copy of the queue) and starts over. Events that have not
/// been sent yet would be lost, so Settings only offers this when none wait.
pub fn sign_out() {
    for prefix in ["simq-", "egui_memory"] {
        for key in storage::keys(prefix) {
            storage::remove(&key);
        }
    }
    if let Some(window) = web_sys::window() {
        let _ = window.location().reload();
    }
}

/// Starts the web app on the page's `<canvas id="simq">`.
pub fn start() {
    use crate::config;
    use crate::i18n::{self, t};
    use crate::store::Store;
    use crate::sync::Client;
    use crate::ui::App;

    let paths = match config::resolve_paths(None) {
        Ok(paths) => paths,
        Err(e) => return show_error(&e.to_string()),
    };
    let mut cfg = match config::load_or_init(&paths) {
        Ok(cfg) => cfg,
        Err(e) => return show_error(&e.to_string()),
    };
    i18n::set(cfg.language);
    let current = env!("CARGO_PKG_VERSION");
    let news = config::take_last_seen_version(&mut cfg, current)
        .and_then(|last| crate::news::text(&last, current));
    let _ = config::save(&paths, &cfg);
    // The web app only syncs with GitHub: a shared folder from an old
    // setting cannot be reached from a web page.
    if cfg.github.is_none() {
        cfg.sync_folder = None;
    }
    let client = match Store::open_or_recreate(&paths.cache_file)
        .map_err(|e| e.to_string())
        .and_then(|store| {
            Client::new(
                store,
                cfg.client_id,
                cfg.display_name.clone(),
                cfg.effective_folder(&paths),
            )
            .map_err(|e| e.to_string())
        }) {
        Ok(client) => client,
        Err(e) => return show_error(&e),
    };

    let Some(canvas) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("simq"))
        .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
    else {
        return show_error("no <canvas id=\"simq\"> on the page");
    };
    // The app takes the keyboard at once, so that the first click on a text
    // field is not spent on giving the page focus.
    let focus = canvas.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    let mut app = App::new(cc, client, cfg, paths)?;
                    if let Some(text) = news {
                        let title = if i18n::is_en() {
                            format!("New in version {current}")
                        } else {
                            format!("Nytt i version {current}")
                        };
                        app.show_notice(title, text);
                    }
                    Ok(Box::new(app))
                }),
            )
            .await;
        if started.is_ok() {
            let _ = focus.focus();
            if let Some(element) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.get_element_by_id("loading"))
            {
                element.remove();
            }
        }
        if let Err(e) = started {
            show_error(&format!(
                "{}: {e:?}",
                t(
                    "kunde inte starta gränssnittet",
                    "could not start the user interface"
                )
            ));
        }
    });
}

/// Replaces the loading text on the page with an error.
fn show_error(text: &str) {
    if let Some(element) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("loading"))
    {
        element.set_text_content(Some(text));
    }
}
