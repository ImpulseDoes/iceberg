use tauri::{Manager, WebviewWindow, Window, WindowEvent};

pub fn watch(window: &Window, event: &WindowEvent) {

    let WindowEvent::Focused(focused) = *event else { return };

    if let Some(view) = window.get_webview_window(window.label()) {
        rest(view, !focused);
    }
}

#[tauri::command]
pub fn rest(window: WebviewWindow, on: bool) {

    #[cfg(windows)]
    let _ = window.with_webview(move |view| {
        let _ = shrink(&view.controller(), on);
    });
}

#[cfg(windows)]
fn shrink(controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller, on: bool) -> windows_core::Result<()> {

    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows_core::Interface;

    let level = if on { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };

    unsafe { controller.CoreWebView2()?.cast::<ICoreWebView2_19>()?.SetMemoryUsageTargetLevel(level) }
}