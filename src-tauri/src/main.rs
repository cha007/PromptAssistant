#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod templates;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, Size, Window};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const HOTKEY: &str = "Alt+Shift+A";
static ACTIVE_HOTKEY: OnceLock<String> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct AppSettings {
    color: String,
    opacity: f64,
    bar_width: f64,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            color: "#4f7cff".to_string(),
            opacity: 0.96,
            bar_width: 460.0,
        }
    }
}

fn settings_path(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_config_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("settings.json")
}

#[tauri::command]
fn get_settings(app: tauri::AppHandle) -> AppSettings {
    let path = settings_path(&app);
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[tauri::command]
fn get_window_width(app: tauri::AppHandle) -> Result<f64, String> {
    let window = app.get_webview_window("main").ok_or("窗口不存在")?;
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window.inner_size().map_err(|e| e.to_string())?;
    Ok(size.width as f64 / scale)
}

#[tauri::command]
fn save_settings(app: tauri::AppHandle, settings: AppSettings) -> Result<(), String> {
    let path = settings_path(&app);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

static TEMPLATE_HOTKEYS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
static REGISTERED_TEMPLATE_HOTKEYS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

fn template_hotkeys() -> &'static Mutex<HashMap<String, String>> {
    TEMPLATE_HOTKEYS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn registered_template_hotkeys() -> &'static Mutex<Vec<String>> {
    REGISTERED_TEMPLATE_HOTKEYS.get_or_init(|| Mutex::new(Vec::new()))
}

fn register_hotkey(app: &tauri::AppHandle) {
    for candidate in [HOTKEY, "Alt+Shift+T", "Ctrl+Shift+Alt+T", "Ctrl+Shift+K"] {
        if app.global_shortcut().register(candidate).is_ok() {
            let _ = ACTIVE_HOTKEY.set(candidate.to_string());
            return;
        }
    }
    let _ = ACTIVE_HOTKEY.set(HOTKEY.to_string());
}

fn register_template_hotkeys(app: &tauri::AppHandle) {
    if let Ok(mut reg) = registered_template_hotkeys().lock() {
        for hotkey in reg.iter() {
            let _ = app.global_shortcut().unregister(hotkey.as_str());
        }
        reg.clear();
    }
    if let Ok(mut map) = template_hotkeys().lock() {
        map.clear();
    }

    let main_hotkey = ACTIVE_HOTKEY
        .get()
        .map(|h| h.to_lowercase())
        .unwrap_or_default();
    let mut pending: Vec<(String, String)> = Vec::new();

    for template in templates::list() {
        let hotkey = template.hotkey.trim().to_string();
        if hotkey.is_empty() || hotkey.to_lowercase() == main_hotkey {
            continue;
        }
        if app.global_shortcut().register(hotkey.as_str()).is_ok() {
            pending.push((hotkey.to_lowercase(), template.id.clone()));
            if let Ok(mut reg) = registered_template_hotkeys().lock() {
                reg.push(hotkey.clone());
            }
        }
    }

    if let Ok(mut map) = template_hotkeys().lock() {
        for (key, id) in pending {
            map.insert(key, id);
        }
    }
}

#[tauri::command]
fn start_drag(window: Window) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
fn reload_hotkeys(app: tauri::AppHandle) -> Result<(), String> {
    register_template_hotkeys(&app);
    Ok(())
}

fn toggle_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        if win.is_visible().unwrap_or(false) && win.is_focused().unwrap_or(false) {
            let _ = win.hide();
        } else {
            let _ = win.show();
            let _ = win.set_focus();
        }
    }
}

fn send_paste_keys() {
    #[cfg(windows)]
    {
        let _ = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "hidden",
                "-Command",
                "$ws = New-Object -ComObject WScript.Shell; $ws.SendKeys('^v')",
            ])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("osascript")
            .args([
                "-e",
                "tell application \"System Events\" to keystroke \"v\" using command down",
            ])
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdotool")
            .args(["key", "--clearmodifiers", "ctrl+v"])
            .spawn();
    }
}

#[tauri::command]
fn list_templates() -> Vec<templates::TemplateInfo> {
    templates::list()
}

#[tauri::command]
fn read_template(id: String) -> Result<templates::TemplateInfo, String> {
    templates::read(&id)
}

#[tauri::command]
fn save_template(id: String, meta: templates::Meta, body: String) -> Result<templates::TemplateInfo, String> {
    templates::save(&id, meta, &body)
}

#[tauri::command]
fn create_template(title: String, category: String) -> Result<templates::TemplateInfo, String> {
    templates::create(&title, &category)
}

#[tauri::command]
fn delete_template(id: String) -> Result<(), String> {
    templates::remove(&id)
}

#[tauri::command]
fn folder_path() -> String {
    templates::templates_dir().to_string_lossy().to_string()
}

#[tauri::command]
fn open_folder() -> Result<(), String> {
    let dir = templates::templates_dir();
    #[cfg(windows)]
    Command::new("explorer")
        .arg(&dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    Command::new("open")
        .arg(&dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "linux")]
    Command::new("xdg-open")
        .arg(&dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn copy_text(
    app: tauri::AppHandle,
    window: Window,
    text: String,
    paste: bool,
    title: Option<String>,
) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("剪贴板不可用：{}", e))?;
    clipboard.set_text(text.clone()).map_err(|e| e.to_string())?;

    if !text.trim().is_empty() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let mut items = load_history(&app);
        items.push(HistoryItem {
            id: format!("{}-{}", now, items.len()),
            title: title.unwrap_or_else(|| "剪贴板".to_string()),
            text,
            time: now,
        });
        if items.len() > 50 {
            let start = items.len() - 50;
            items.drain(0..start);
        }
        let _ = write_history(&app, &items);
    }

    if paste {
        window.hide().map_err(|e| e.to_string())?;
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(320));
            send_paste_keys();
        });
    }
    Ok(())
}

#[tauri::command]
fn set_window_size(window: Window, width: f64, height: f64) -> Result<(), String> {
    window
        .set_size(Size::Logical(tauri::LogicalSize { width, height }))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_pin(window: Window, pinned: bool) -> Result<bool, String> {
    window
        .set_always_on_top(pinned)
        .map_err(|e| e.to_string())?;
    Ok(pinned)
}

#[tauri::command]
fn hide_window(window: Window) -> Result<(), String> {
    window.hide().map_err(|e| e.to_string())
}

#[tauri::command]
fn minimize_window(window: Window) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn close_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HistoryItem {
    id: String,
    title: String,
    text: String,
    time: u64,
}

fn history_path(app: &tauri::AppHandle) -> PathBuf {
    settings_path(app).with_file_name("history.json")
}

fn load_history(app: &tauri::AppHandle) -> Vec<HistoryItem> {
    std::fs::read_to_string(history_path(app))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_history(app: &tauri::AppHandle, items: &[HistoryItem]) -> Result<(), String> {
    let path = history_path(app);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

#[tauri::command]
fn history_list(app: tauri::AppHandle) -> Vec<HistoryItem> {
    load_history(&app)
}

#[tauri::command]
fn history_clear(app: tauri::AppHandle) -> Result<(), String> {
    write_history(&app, &[])
}

#[tauri::command]
fn get_hotkey() -> String {
    ACTIVE_HOTKEY.get().cloned().unwrap_or_else(|| HOTKEY.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state != ShortcutState::Pressed {
                        return;
                    }
                    let key = shortcut.to_string().to_lowercase();
                    let template_id = template_hotkeys()
                        .lock()
                        .ok()
                        .and_then(|map| map.get(&key).cloned());
                    if let Some(id) = template_id {
                        if let Ok(template) = templates::read(&id) {
                            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                                let _ = clipboard.set_text(template.body);
                            }
                        }
                        return;
                    }
                    if ACTIVE_HOTKEY.get().map(|h| h.to_lowercase()) == Some(key) {
                        toggle_window(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "显示 / 隐藏", true, None::<&str>)?;
            let folder_item = MenuItem::with_id(app, "folder", "打开模板目录", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &folder_item, &quit_item])?;

            let icon = app
                .default_window_icon()
                .cloned()
                .ok_or("缺少应用图标")?;

            let _tray = TrayIconBuilder::new()
                .icon(icon)
                .tooltip("PromptAssistant")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => toggle_window(app),
                    "folder" => {
                        let _ = open_folder();
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        ..
                    } = event
                    {
                        toggle_window(tray.app_handle());
                    }
                })
                .build(app)?;

            register_hotkey(app.handle());
            register_template_hotkeys(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_templates,
            read_template,
            save_template,
            create_template,
            delete_template,
            folder_path,
            open_folder,
            copy_text,
            set_window_size,
            set_pin,
            hide_window,
            minimize_window,
            close_app,
            get_hotkey,
            get_settings,
            save_settings,
            get_window_width,
            reload_hotkeys,
            history_list,
            history_clear,
            start_drag,
        ])
        .run(tauri::generate_context!())
        .expect("启动失败");
}
