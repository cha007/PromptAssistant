#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod templates;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, Size, Window};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const HOTKEY: &str = "Alt+Shift+A";
static ACTIVE_HOTKEY: OnceLock<String> = OnceLock::new();
static PINNED: AtomicBool = AtomicBool::new(true);

/* ---------- 边缘吸附 / 自动隐藏 ---------- */
#[derive(Clone, Copy, PartialEq)]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy)]
struct Snap {
    edge: Edge,
    mx: i32,
    my: i32,
    mw: i32,
    mh: i32,
    along: i32, // 贴边方向上的坐标：左右边为 y，上下边为 x
}

#[derive(Clone, Copy, PartialEq)]
enum AnimKind {
    Slide,
    Hide,
    Show,
}

#[derive(Clone, Copy)]
struct Anim {
    from: (i32, i32),
    to: (i32, i32),
    start: u64,
    duration: u64,
    kind: AnimKind,
}

static SNAP: Mutex<Option<Snap>> = Mutex::new(None);
static ANIM: Mutex<Option<Anim>> = Mutex::new(None);
static LAST_MOUSE_IN: AtomicU64 = AtomicU64::new(0);
static LAST_POS: Mutex<Option<(i32, i32, u64)>> = Mutex::new(None);

#[cfg(windows)]
#[repr(C)]
struct WinPoint {
    x: i32,
    y: i32,
}
#[cfg(windows)]
extern "system" {
    fn GetCursorPos(lp_point: *mut WinPoint) -> i32;
}

fn cursor_pos() -> (i32, i32) {
    #[cfg(windows)]
    unsafe {
        let mut p = WinPoint { x: 0, y: 0 };
        GetCursorPos(&mut p);
        (p.x, p.y)
    }
    #[cfg(not(windows))]
    {
        (i32::MIN, i32::MIN)
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn set_pos(win: &tauri::WebviewWindow, x: i32, y: i32) {
    let _ = win.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));
}

fn docked_pos(s: Snap, w: i32, h: i32) -> (i32, i32) {
    match s.edge {
        Edge::Left => (s.mx, s.along),
        Edge::Right => (s.mx + s.mw - w, s.along),
        Edge::Top => (s.along, s.my),
        Edge::Bottom => (s.along, s.my + s.mh - h),
    }
}

fn hidden_pos(s: Snap, w: i32, h: i32) -> (i32, i32) {
    match s.edge {
        Edge::Left => (s.mx - w, s.along),
        Edge::Right => (s.mx + s.mw, s.along),
        Edge::Top => (s.along, s.my - h),
        Edge::Bottom => (s.along, s.my + s.mh),
    }
}

fn start_anim(from: (i32, i32), to: (i32, i32), duration: u64, kind: AnimKind) {
    *ANIM.lock().unwrap() = Some(Anim {
        from,
        to,
        start: now_ms(),
        duration,
        kind,
    });
}

fn edge_tick(app: &tauri::AppHandle) {
    const THRESHOLD: i32 = 24;
    const STABLE_MS: u64 = 250;
    const HIDE_MS: u64 = 3000;
    const SHOW_ZONE: i32 = 10;
    const SLIDE_MS: u64 = 240;

    let Some(win) = app.get_webview_window("main") else { return };
    let now = now_ms();

    // 先推进滑入 / 滑出动画
    let mut anim = ANIM.lock().unwrap();
    if let Some(a) = *anim {
        let t = now.saturating_sub(a.start);
        if t >= a.duration {
            set_pos(&win, a.to.0, a.to.1);
            if a.kind == AnimKind::Hide {
                let _ = win.hide();
            }
            *anim = None;
        } else {
            let p = t as f64 / a.duration as f64;
            let ease = 1.0 - (1.0 - p).powi(3);
            let x = a.from.0 + ((a.to.0 - a.from.0) as f64 * ease).round() as i32;
            let y = a.from.1 + ((a.to.1 - a.from.1) as f64 * ease).round() as i32;
            set_pos(&win, x, y);
            return;
        }
    }
    drop(anim);

    let (Ok(pos), Ok(size)) = (win.outer_position(), win.outer_size()) else { return };
    let (w, h) = (size.width as i32, size.height as i32);
    let visible = win.is_visible().unwrap_or(false);
    let (cx, cy) = cursor_pos();

    let monitor = win.current_monitor().ok().flatten().map(|m| {
        let p = m.position();
        let s = m.size();
        (p.x, p.y, s.width as i32, s.height as i32)
    });

    let mut snap = SNAP.lock().unwrap();
    let (mx, my, mw, mh) = monitor
        .or_else(|| snap.map(|s| (s.mx, s.my, s.mw, s.mh)))
        .unwrap_or((0, 0, 1920, 1080));

    // 拖动中（位置还在变化）不吸附，等停下来再处理，避免和原生拖拽冲突
    let mut last_pos = LAST_POS.lock().unwrap();
    let stable = match *last_pos {
        Some((x, y, t)) if x == pos.x && y == pos.y => now.saturating_sub(t) >= STABLE_MS,
        _ => {
            *last_pos = Some((pos.x, pos.y, now));
            false
        }
    };
    drop(last_pos);

    // 已经吸附时，用户把窗口拖离边缘就取消吸附，之后不再自动隐藏
    if visible {
        if let Some(s) = *snap {
            let at_edge = match s.edge {
                Edge::Left => (pos.x - mx).abs() <= THRESHOLD,
                Edge::Right => (mx + mw - (pos.x + w)).abs() <= THRESHOLD,
                Edge::Top => (pos.y - my).abs() <= THRESHOLD,
                Edge::Bottom => (my + mh - (pos.y + h)).abs() <= THRESHOLD,
            };
            if !at_edge {
                *snap = None;
                LAST_MOUSE_IN.store(now, Ordering::Relaxed);
            }
        }
    }

    if visible && snap.is_none() && stable {
        let edge = if (pos.x - mx).abs() <= THRESHOLD {
            Some(Edge::Left)
        } else if (mx + mw - (pos.x + w)).abs() <= THRESHOLD {
            Some(Edge::Right)
        } else if (pos.y - my).abs() <= THRESHOLD {
            Some(Edge::Top)
        } else if (my + mh - (pos.y + h)).abs() <= THRESHOLD {
            Some(Edge::Bottom)
        } else {
            None
        };

        if let Some(e) = edge {
            let along = match e {
                Edge::Left | Edge::Right => pos.y,
                Edge::Top | Edge::Bottom => pos.x,
            };
            let s = Snap {
                edge: e,
                mx,
                my,
                mw,
                mh,
                along,
            };
            start_anim((pos.x, pos.y), docked_pos(s, w, h), SLIDE_MS, AnimKind::Slide);
            *snap = Some(s);
            LAST_MOUSE_IN.store(now, Ordering::Relaxed);
            return;
        }
    }

    // 只有贴着边的时候才做自动隐藏 / 唤出
    let Some(s) = *snap else { return };
    let inside = cx >= pos.x && cx <= pos.x + w && cy >= pos.y && cy <= pos.y + h;

    if inside {
        LAST_MOUSE_IN.store(now, Ordering::Relaxed);
        return;
    }

    if visible {
        if now.saturating_sub(LAST_MOUSE_IN.load(Ordering::Relaxed)) > HIDE_MS {
            start_anim((pos.x, pos.y), hidden_pos(s, w, h), SLIDE_MS, AnimKind::Hide);
        }
    } else {
        let near = match s.edge {
            Edge::Left => (cx - mx).abs() <= SHOW_ZONE && cy >= my && cy <= my + mh,
            Edge::Right => (mx + mw - cx).abs() <= SHOW_ZONE && cy >= my && cy <= my + mh,
            Edge::Top => (cy - my).abs() <= SHOW_ZONE && cx >= mx && cx <= mx + mw,
            Edge::Bottom => (my + mh - cy).abs() <= SHOW_ZONE && cx >= mx && cx <= mx + mw,
        };
        if near {
            let off = hidden_pos(s, w, h);
            set_pos(&win, off.0, off.1);
            let _ = win.show();
            start_anim(off, docked_pos(s, w, h), SLIDE_MS, AnimKind::Show);
            LAST_MOUSE_IN.store(now, Ordering::Relaxed);
        }
    }
}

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

/// 隐藏面板并模拟 Ctrl+Shift+A，交给系统里已绑定该热键的截图工具。
#[tauri::command]
fn open_screenshot(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
        }
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            keybd_event, KEYEVENTF_KEYUP, VK_CONTROL, VK_SHIFT,
        };
        // 延迟让面板先从屏幕上消失，避免被截进去
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(180));
            unsafe {
                keybd_event(VK_CONTROL as u8, 0, 0, 0);
                keybd_event(VK_SHIFT as u8, 0, 0, 0);
                keybd_event(b'A', 0, 0, 0);
                keybd_event(b'A', 0, KEYEVENTF_KEYUP, 0);
                keybd_event(VK_SHIFT as u8, 0, KEYEVENTF_KEYUP, 0);
                keybd_event(VK_CONTROL as u8, 0, KEYEVENTF_KEYUP, 0);
            }
        });
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("仅 Windows 支持模拟 Ctrl+Shift+A 截图".to_string())
    }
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
            // 贴边隐藏时从停靠位置滑出，避免直接显示在屏幕外
            if !win.is_visible().unwrap_or(false) {
                *ANIM.lock().unwrap() = None;
                if let (Some(s), Ok(size)) = (*SNAP.lock().unwrap(), win.outer_size()) {
                    let (x, y) = docked_pos(s, size.width as i32, size.height as i32);
                    set_pos(&win, x, y);
                }
            }
            let _ = win.show();
            let _ = win.set_focus();
            // 重置停留计时，避免贴边唤回后被自动隐藏逻辑立刻再藏起来
            LAST_MOUSE_IN.store(now_ms(), Ordering::Relaxed);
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
fn reorder_templates(ids: Vec<String>) -> Result<(), String> {
    templates::reorder(&ids)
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
    PINNED.store(pinned, Ordering::Relaxed);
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
            let screenshot_item = MenuItem::with_id(app, "screenshot", "截图（复制到剪贴板）", true, None::<&str>)?;
            let settings_item = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)?;
            let pin_item = MenuItem::with_id(app, "pin", "取消置顶", true, None::<&str>)?;
            let pin_item_for_menu = pin_item.clone();
            let folder_item = MenuItem::with_id(app, "folder", "打开模板目录", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[&show_item, &screenshot_item, &settings_item, &pin_item, &folder_item, &quit_item],
            )?;

            let icon = app
                .default_window_icon()
                .cloned()
                .ok_or("缺少应用图标")?;

            let _tray = TrayIconBuilder::new()
                .icon(icon)
                .tooltip("PromptAssistant")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "show" => toggle_window(app),
                    "screenshot" => {
                        let _ = open_screenshot(app.clone());
                    }
                    "settings" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                            let _ = win.eval("openSettings()");
                        }
                    }
                    "pin" => {
                        let pinned = !PINNED.load(Ordering::Relaxed);
                        PINNED.store(pinned, Ordering::Relaxed);
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.set_always_on_top(pinned);
                            let _ = win.eval(if pinned {
                                "toast('已置顶')"
                            } else {
                                "toast('已取消置顶')"
                            });
                        }
                        let _ = pin_item_for_menu
                            .set_text(if pinned { "取消置顶" } else { "置顶窗口" });
                    }
                    "folder" => {
                        let _ = open_folder();
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_window(tray.app_handle());
                    }
                })
                .build(app)?;

            register_hotkey(app.handle());
            register_template_hotkeys(app.handle());

            let app_handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(16));
                let h = app_handle.clone();
                let _ = app_handle.run_on_main_thread(move || edge_tick(&h));
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_templates,
            read_template,
            save_template,
            create_template,
            delete_template,
            reorder_templates,
            folder_path,
            open_folder,
            copy_text,
            set_window_size,
            set_pin,
            hide_window,
            minimize_window,
            close_app,
            open_screenshot,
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
