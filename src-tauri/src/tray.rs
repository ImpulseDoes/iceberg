use tauri::{
    include_image,
    menu::MenuBuilder,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

const ID: &str = "iceberg";

pub fn hide(app: &AppHandle) -> tauri::Result<()> {

    match app.tray_by_id(ID) {
        Some(tray) => tray.set_visible(true)?,
        None => create(app)?,
    }

    app.get_webview_window("main").map_or(Ok(()), |window| window.hide())
}

pub fn show(app: &AppHandle) {

    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_visible(false);
    }

    if let Some(window) = app.get_webview_window("main").filter(|w| !w.is_visible().unwrap_or(false)) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(not(debug_assertions))]
pub fn front(app: &AppHandle) {

    show(app);

    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn create(app: &AppHandle) -> tauri::Result<()> {

    let menu = MenuBuilder::new(app).text("open", "Open Iceberg").text("quit", "Quit Iceberg").build()?;

    TrayIconBuilder::with_id(ID)
        .icon(include_image!("icons/tray.png"))
        .tooltip("Iceberg Client")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}