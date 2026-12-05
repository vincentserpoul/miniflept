//! miniflept: a lean, Feedly-style Miniflux frontend.

mod api;
mod app;
mod storage;
mod time;

fn main() {
    console_error_panic_hook::set_once();
    register_service_worker();
    leptos::mount::mount_to_body(app::App);
}

/// Registers `/sw.js` so the app is installable and starts offline.
fn register_service_worker() {
    if let Some(window) = web_sys::window() {
        // The promise is fire-and-forget: without a service worker the app
        // still works, it just is not installable.
        let _ = window.navigator().service_worker().register("/sw.js");
    }
}
