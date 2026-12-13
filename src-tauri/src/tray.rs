//! System tray icon, main window show/hide and the right-click mini menu window.

use crate::{model::Snapshot, AppState, Msg};
use tauri::{
    image::Image,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow, WindowEvent,
};

pub const MENU_WIDTH: f64 = 160.0;
const MARGIN_DIP: f64 = 6.0;

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    let builder = TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("QuotaTray")
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button_state: MouseButtonState::Up,
                button,
                position,
                ..
            } = event
            {
                let app = tray.app_handle();
                match button {
                    MouseButton::Left => show_main(app),
                    MouseButton::Right => show_menu(app, (position.x, position.y)),
                    _ => {}
                }
            }
        });
    #[cfg(target_os = "linux")]
    let builder = builder.menu(&linux_menu(app, None)?).on_menu_event(|app, e| match e.id.as_ref() {
        "open" => show_main(app),
        "quit" => app.exit(0),
        _ => {}
    });
    builder.build(app)?;

    if let Some(w) = app.get_webview_window("main") {
        let handle = app.clone();
        w.on_window_event(move |e| match e {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                hide_main(&handle);
            }
            WindowEvent::Resized(_) => sync_minimized(&handle),
            _ => {}
        });
    }
    if let Some(w) = app.get_webview_window("menu") {
        let handle = app.clone();
        w.on_window_event(move |e| match e {
            WindowEvent::Focused(false) => hide_menu(&handle),
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                hide_menu(&handle);
            }
            _ => {}
        });
    }
    Ok(())
}

fn activate(app: &AppHandle, w: &WebviewWindow) {
    let state = app.state::<AppState>();
    if state.set_active(true) {
        let _ = w.emit("window://shown", ());
    }
    state.send(Msg::ScanNow);
}

fn deactivate(app: &AppHandle, w: &WebviewWindow) {
    if app.state::<AppState>().set_active(false) {
        let _ = w.emit("window://hidden", ());
    }
}

/// Shows the main window centered on the monitor under the cursor, or focuses it if already open.
pub fn show_main(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let _ = w.unminimize();
    if !w.is_visible().unwrap_or(false) {
        center_on_cursor_monitor(app, &w);
        let _ = w.show();
    }
    let _ = w.set_focus();
    activate(app, &w);
}

pub fn hide_main(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    deactivate(app, &w);
    let _ = w.hide();
}

pub fn minimize_main(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    deactivate(app, &w);
    let _ = w.minimize();
}

/// Minimize/restore through the OS (taskbar) also pauses/resumes the UI.
fn sync_minimized(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    if !w.is_visible().unwrap_or(false) {
        return;
    }
    if w.is_minimized().unwrap_or(false) {
        deactivate(app, &w);
    } else if !app.state::<AppState>().is_active() {
        activate(app, &w);
    }
}

fn center_on_cursor_monitor(app: &AppHandle, w: &WebviewWindow) {
    let Ok(size) = w.outer_size() else { return };
    let cursor = app.cursor_position().map(|p| (p.x, p.y)).unwrap_or((0.0, 0.0));
    let monitor = app
        .monitor_from_point(cursor.0, cursor.1)
        .ok()
        .flatten()
        .or_else(|| w.primary_monitor().ok().flatten());
    let Some(m) = monitor else {
        let _ = w.center();
        return;
    };
    let x = m.position().x as f64 + (m.size().width as f64 - size.width as f64) / 2.0;
    let y = m.position().y as f64 + (m.size().height as f64 - size.height as f64) / 2.0;
    let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

pub fn show_menu(app: &AppHandle, cursor: (f64, f64)) {
    let Some(w) = app.get_webview_window("menu") else { return };
    let state = app.state::<AppState>();
    state.set_menu_anchor(cursor);
    place_menu(app);
    state.set_menu_open(true);
    let _ = w.show();
    let _ = w.set_focus();
    if let Some(snap) = state.snapshot() {
        let _ = w.emit("menu://data", snap);
    }
    state.send(Msg::ScanNow);
}

pub fn hide_menu(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.is_menu_open() {
        return;
    }
    state.set_menu_open(false);
    if let Some(w) = app.get_webview_window("menu") {
        let _ = w.hide();
    }
}

/// Puts the menu right above the stored cursor anchor (below it when the cursor is in the top half).
pub fn place_menu(app: &AppHandle) {
    let Some(w) = app.get_webview_window("menu") else { return };
    let Ok(size) = w.outer_size() else { return };
    let (cx, cy) = app.state::<AppState>().menu_anchor();
    let monitor = app
        .monitor_from_point(cx, cy)
        .ok()
        .flatten()
        .or_else(|| w.primary_monitor().ok().flatten());
    let Some(m) = monitor else { return };
    let margin = MARGIN_DIP * m.scale_factor();
    let (ww, wh) = (size.width as f64, size.height as f64);
    let (mx, my) = (m.position().x as f64, m.position().y as f64);
    let (mw, mh) = (m.size().width as f64, m.size().height as f64);
    let x = (cx - ww / 2.0).clamp(mx + margin, (mx + mw - ww - margin).max(mx + margin));
    let y = if cy < my + mh / 2.0 { cy + margin } else { cy - wh - margin };
    let y = y.clamp(my + margin, (my + mh - wh - margin).max(my + margin));
    let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

pub fn update_tooltip(app: &AppHandle, snap: &Snapshot) {
    let Some(tray) = app.tray_by_id("main") else { return };
    let parts: Vec<String> = snap
        .tools
        .iter()
        .map(|t| {
            let short = t.name.split(' ').next().unwrap_or(t.name);
            match t.percent {
                Some(p) if t.installed => format!("{short} {p:.0}%"),
                _ => format!("{short} n/a"),
            }
        })
        .collect();
    let _ = tray.set_tooltip(Some(format!("QuotaTray\n{}", parts.join(" · "))));
    #[cfg(target_os = "linux")]
    if let Ok(menu) = linux_menu(app, Some(snap)) {
        let _ = tray.set_menu(Some(menu));
    }
}

#[cfg(target_os = "linux")]
fn exit_label(app: &AppHandle) -> &'static str {
    let lang = app.state::<AppState>().config.lock().unwrap().lang.clone();
    let tr = match lang.as_str() {
        "tr" => true,
        "en" => false,
        _ => std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LANG"))
            .map(|l| l.to_lowercase().starts_with("tr"))
            .unwrap_or(false),
    };
    if tr {
        "Çıkış"
    } else {
        "Exit"
    }
}

/// Linux tray menus are native (no tray click events there): percent lines, then Exit.
#[cfg(target_os = "linux")]
fn linux_menu(app: &AppHandle, snap: Option<&Snapshot>) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(app, "open", "QuotaTray", true, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    for t in snap.iter().flat_map(|s| s.tools.iter()).filter(|t| t.installed) {
        if let Some(p) = t.percent {
            let short = t.name.split(' ').next().unwrap_or(t.name);
            menu.append(&MenuItem::new(app, format!("{short}: %{p:.0}"), false, None::<&str>)?)?;
        }
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "quit", exit_label(app), true, None::<&str>)?)?;
    Ok(menu)
}
