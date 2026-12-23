#![forbid(unsafe_code)]

mod app;
mod components;
mod i18n;
mod icons;
mod tauri_api;
mod types;

mod mn {
    include!(concat!(env!("OUT_DIR"), "/mongolian.rs"));
}

fn main() {
    console_error_panic_hook::set_once();
    let english = tauri_api::storage_get("rainypdf.lang.v1").as_deref() == Some("en");
    let root = web_sys::window().unwrap().document().unwrap().document_element().unwrap();
    if english {
        let _ = root.set_attribute("lang", "en");
        leptos::mount::mount_to_body(app::App);
    } else {
        leptos::mount::mount_to_body(mn::app::App);
    }
}
