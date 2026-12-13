#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backdrop;
mod claude_reader;
mod codex_reader;
mod config;
mod gemini_reader;
mod model;
mod tray;

use model::{now_ms, Config, Settings, Snapshot};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, State, Theme};
use tauri_plugin_opener::OpenerExt;

pub enum Msg {
    ScanNow,
    Reconfigure,
}

#[derive(Default)]
struct Readers {
    claude: claude_reader::ClaudeReader,
    gemini: gemini_reader::GeminiReader,
    codex: codex_reader::CodexReader,
}

pub struct AppState {
    config_dir: PathBuf,
    config: Mutex<Config>,
    snapshot: Mutex<Option<Snapshot>>,
    readers: Mutex<Readers>,
    tx: Mutex<Sender<Msg>>,
    /// Main window is shown and not minimized, so its UI is rendering.
    active: AtomicBool,
    menu_open: AtomicBool,
    backdrop: AtomicBool,
    menu_anchor: Mutex<(f64, f64)>,
}

impl AppState {
    pub fn send(&self, m: Msg) {
        let _ = self.tx.lock().unwrap().send(m);
    }
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }
    /// Returns true when the value changed.
    pub fn set_active(&self, v: bool) -> bool {
        self.active.swap(v, Ordering::SeqCst) != v
    }
    pub fn is_menu_open(&self) -> bool {
        self.menu_open.load(Ordering::SeqCst)
    }
    pub fn set_menu_open(&self, v: bool) {
        self.menu_open.store(v, Ordering::SeqCst);
    }
    pub fn set_menu_anchor(&self, a: (f64, f64)) {
        *self.menu_anchor.lock().unwrap() = a;
    }
    pub fn menu_anchor(&self) -> (f64, f64) {
        *self.menu_anchor.lock().unwrap()
    }
    pub fn snapshot(&self) -> Option<Snapshot> {
        self.snapshot.lock().unwrap().clone()
    }
}

fn scan(app: &AppHandle) -> Snapshot {
    let state = app.state::<AppState>();
    let cfg = config::load(&state.config_dir);
    *state.config.lock().unwrap() = cfg.clone();
    let now = now_ms();
    let snap = {
        let mut r = state.readers.lock().unwrap();
        Snapshot {
            updated_at: now,
            tools: vec![
                r.claude.scan(now, cfg.claude_session_tokens),
                r.gemini.scan(now, cfg.gemini_daily_requests),
                r.codex.scan(now, cfg.codex_session_tokens),
            ],
        }
    };
    *state.snapshot.lock().unwrap() = Some(snap.clone());
    tray::update_tooltip(app, &snap);
    snap
}

fn scan_and_emit(app: &AppHandle) {
    let snap = scan(app);
    let state = app.state::<AppState>();
    if state.is_menu_open() {
        let _ = app.emit_to("menu", "menu://data", snap.clone());
    }
    if state.is_active() {
        let _ = app.emit_to("main", "usage://update", snap);
    }
}

fn poller(app: AppHandle, rx: std::sync::mpsc::Receiver<Msg>) {
    scan_and_emit(&app);
    loop {
        let (auto, secs) = {
            let c = app.state::<AppState>().config.lock().unwrap().clone();
            (c.auto_refresh, c.refresh_secs)
        };
        let msg = if auto {
            match rx.recv_timeout(Duration::from_secs(secs)) {
                Ok(m) => m,
                Err(RecvTimeoutError::Timeout) => Msg::ScanNow,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match rx.recv() {
                Ok(m) => m,
                Err(_) => return,
            }
        };
        if let Msg::ScanNow = msg {
            scan_and_emit(&app);
        }
    }
}

#[tauri::command]
async fn get_usage(app: AppHandle) -> Snapshot {
    scan(&app)
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    config::settings(&state.config.lock().unwrap())
}

#[tauri::command]
fn set_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> Settings {
    let out = {
        let mut cfg = state.config.lock().unwrap();
        *cfg = config::load(&state.config_dir); // keep limits edited on disk
        config::apply(&mut cfg, settings);
        config::save(&state.config_dir, &cfg);
        config::settings(&cfg)
    };
    apply_theme(&app, &out.theme);
    let _ = app.emit("settings://changed", out.clone());
    state.send(Msg::Reconfigure);
    out
}

#[derive(Serialize)]
struct Env {
    os: &'static str,
    backdrop: bool,
}

#[tauri::command]
fn get_env(state: State<AppState>) -> Env {
    Env {
        os: std::env::consts::OS,
        backdrop: state.backdrop.load(Ordering::SeqCst),
    }
}

#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    const ALLOWED: [&str; 2] = ["https://github.com/halilmeseee/QuotaTray", "https://halilmeseee.dev"];
    if !ALLOWED.contains(&url.as_str()) {
        return Err("url not allowed".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    tray::hide_main(&app);
}

#[tauri::command]
fn minimize_window(app: AppHandle) {
    tray::minimize_main(&app);
}

#[tauri::command]
fn exit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn hide_menu(app: AppHandle) {
    tray::hide_menu(&app);
}

#[tauri::command]
fn menu_resize(app: AppHandle, height: f64) {
    let Some(w) = app.get_webview_window("menu") else { return };
    let _ = w.set_size(LogicalSize::new(tray::MENU_WIDTH, height.clamp(40.0, 400.0)));
    if app.state::<AppState>().is_menu_open() {
        tray::place_menu(&app);
    }
}

fn apply_theme(app: &AppHandle, theme: &str) {
    let t = match theme {
        "dark" => Some(Theme::Dark),
        "light" => Some(Theme::Light),
        _ => None,
    };
    for label in ["main", "menu"] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_theme(t);
        }
    }
}

fn config_dir() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| model::home_dir().map(|h| h.join(".config")))
    };
    base.unwrap_or_default().join("com.halilmeseee.quotatray")
}

fn main() {
    // Webviews may call commands before setup() runs, so the state is managed up front.
    let config_dir = config_dir();
    if !config::file(&config_dir).exists() {
        config::save(&config_dir, &Config::default());
    }
    let cfg = config::load(&config_dir);
    let (tx, rx) = channel();
    let state = AppState {
        config_dir,
        config: Mutex::new(cfg.clone()),
        snapshot: Mutex::new(None),
        readers: Mutex::new(Readers::default()),
        tx: Mutex::new(tx),
        active: AtomicBool::new(false),
        menu_open: AtomicBool::new(false),
        backdrop: AtomicBool::new(cfg!(windows)),
        menu_anchor: Mutex::new((0.0, 0.0)),
    };
    tauri::Builder::default()
        .manage(state)
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_usage,
            get_settings,
            set_settings,
            get_env,
            open_url,
            hide_window,
            minimize_window,
            exit_app,
            hide_menu,
            menu_resize
        ])
        .setup(move |app| {
            #[cfg(windows)]
            for label in ["main", "menu"] {
                if let Some(Ok(hwnd)) = app.get_webview_window(label).map(|w| w.hwnd()) {
                    let ok = backdrop::apply(hwnd.0 as isize);
                    app.state::<AppState>().backdrop.store(ok, Ordering::SeqCst);
                }
            }
            apply_theme(app.handle(), &cfg.theme);
            tray::build(app.handle())?;

            let handle = app.handle().clone();
            std::thread::spawn(move || poller(handle, rx));

            if !std::env::args().any(|a| a == "--hidden") {
                tray::show_main(app.handle());
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run QuotaTray");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dump_local_usage() {
        let now = now_ms();
        let cfg = Config::default();
        let mut r = Readers::default();
        let tools = vec![
            r.claude.scan(now, cfg.claude_session_tokens),
            r.gemini.scan(now, cfg.gemini_daily_requests),
            r.codex.scan(now, cfg.codex_session_tokens),
        ];
        println!("{}", serde_json::to_string_pretty(&tools).unwrap());
    }

    #[test]
    fn iso_parse() {
        assert_eq!(model::parse_iso_ms("2026-12-14T00:00:00.000Z"), Some(1_797_206_400_000));
        assert_eq!(model::parse_iso_ms("2026-12-14T03:00:00+03:00"), Some(1_797_206_400_000));
    }
}
