// MiniPlayer — widget nghe nhạc YouTube.
// Lõi viết bằng Rust (Tauri 2), giao diện vẫn là src/index.html như bản cũ.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{
    ipc::CapabilityBuilder,
    menu::{CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder, SubmenuBuilder},
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, Url, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

/// Kích thước gốc của widget tính bằng CSS px.
const BASE_W: f64 = 560.0;
const BASE_H: f64 = 252.0;

/// Các mức phóng to / thu nhỏ cho widget.
const ZOOMS: [f64; 9] = [0.6, 0.75, 0.9, 1.0, 1.15, 1.3, 1.5, 1.75, 2.0];

/// YouTube từ chối phát khi trang mở thẳng từ ổ đĩa, nên giao diện được phục vụ
/// qua localhost. Cổng cố định để localStorage (màu, link, âm lượng) còn nguyên
/// giữa các lần mở app.
const PORT: u16 = 47831;

/// Quyền cho các lệnh của app, sinh tự động từ danh sách trong build.rs.
const APP_PERMISSIONS: [&str; 7] = [
    "allow-win-close",
    "allow-win-minimize",
    "allow-win-toggle-pin",
    "allow-win-is-pinned",
    "allow-win-zoom-step",
    "allow-win-menu",
    "allow-ui-ready",
];

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
struct WinState {
    x: Option<f64>,
    y: Option<f64>,
    zoom: f64,
    pinned: bool,
}

impl Default for WinState {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            zoom: 1.0,
            pinned: true,
        }
    }
}

struct AppState(Mutex<WinState>);

fn state_file<R: Runtime>(app: &AppHandle<R>) -> Option<std::path::PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|d| d.join("window.json"))
}

fn load_state<R: Runtime>(app: &AppHandle<R>) -> WinState {
    state_file(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<WinState>(&s).ok())
        .unwrap_or_default()
}

fn save_state<R: Runtime>(app: &AppHandle<R>) {
    let st = {
        match app.try_state::<AppState>() {
            Some(s) => s.0.lock().unwrap().clone(),
            None => return,
        }
    };
    if let Some(p) = state_file(app) {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string(&st) {
            let _ = std::fs::write(p, s);
        }
    }
}

fn nearest_zoom(z: f64) -> f64 {
    *ZOOMS
        .iter()
        .min_by(|a, b| {
            (**a - z)
                .abs()
                .partial_cmp(&(**b - z).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(&1.0)
}

fn current_zoom<R: Runtime>(app: &AppHandle<R>) -> f64 {
    app.try_state::<AppState>()
        .map(|s| s.0.lock().unwrap().zoom)
        .unwrap_or(1.0)
}

/// Đổi cỡ widget: phóng nội dung và đổi kích thước cửa sổ cho khớp.
fn apply_zoom<R: Runtime>(app: &AppHandle<R>, z: f64) {
    let z = nearest_zoom(z);
    if let Some(win) = app.get_webview_window("main") {
        // Cửa sổ đang khoá kích thước, mở tạm ra để đổi cỡ rồi khoá lại.
        let _ = win.set_resizable(true);
        let _ = win.set_size(LogicalSize::new(BASE_W * z, BASE_H * z));
        let _ = win.set_resizable(false);
        let _ = win.set_zoom(z);
        let _ = win.emit("zoom", z);
    }
    if let Some(s) = app.try_state::<AppState>() {
        s.0.lock().unwrap().zoom = z;
    }
    save_state(app);
}

fn step_zoom<R: Runtime>(app: &AppHandle<R>, dir: i32) {
    let cur = current_zoom(app);
    let i = ZOOMS
        .iter()
        .position(|z| (*z - cur).abs() < 1e-6)
        .unwrap_or(3) as i32;
    let n = (i + dir.signum()).clamp(0, ZOOMS.len() as i32 - 1) as usize;
    apply_zoom(app, ZOOMS[n]);
}

fn set_pinned<R: Runtime>(app: &AppHandle<R>, on: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(on);
    }
    if let Some(s) = app.try_state::<AppState>() {
        s.0.lock().unwrap().pinned = on;
    }
    save_state(app);
}

fn is_pinned<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_always_on_top().ok())
        .unwrap_or(true)
}

/// Menu chuột phải: đổi cỡ, ghim, thoát.
fn show_menu<R: Runtime>(app: &AppHandle<R>, win: &WebviewWindow<R>) -> tauri::Result<()> {
    let cur = current_zoom(app);

    let mut size_items = Vec::new();
    for (i, z) in ZOOMS.iter().enumerate() {
        let label = if (*z - 1.0).abs() < 1e-6 {
            format!("{}%  (mặc định)", (z * 100.0).round())
        } else {
            format!("{}%", (z * 100.0).round())
        };
        size_items.push(
            CheckMenuItemBuilder::with_id(format!("size:{i}"), label)
                .checked((*z - cur).abs() < 1e-6)
                .build(app)?,
        );
    }
    let mut sizes = SubmenuBuilder::new(app, "Kích thước");
    for it in &size_items {
        sizes = sizes.item(it);
    }
    let sizes = sizes.build()?;

    let zoom_in = MenuItemBuilder::with_id("zoom_in", "Phóng to\tCtrl + lăn lên").build(app)?;
    let zoom_out = MenuItemBuilder::with_id("zoom_out", "Thu nhỏ\tCtrl + lăn xuống").build(app)?;
    let reset = MenuItemBuilder::with_id("size:3", "Về cỡ mặc định").build(app)?;
    let pin = CheckMenuItemBuilder::with_id("pin", "Luôn nổi trên cùng")
        .checked(is_pinned(app))
        .build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Thoát").build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&sizes)
        .item(&zoom_in)
        .item(&zoom_out)
        .item(&reset)
        .separator()
        .item(&pin)
        .separator()
        .item(&quit)
        .build()?;

    win.popup_menu(&menu)?;
    Ok(())
}

#[tauri::command]
fn win_close(app: AppHandle) {
    save_state(&app);
    app.exit(0);
}

#[tauri::command]
fn win_minimize(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
fn win_toggle_pin(app: AppHandle) -> bool {
    let on = !is_pinned(&app);
    set_pinned(&app, on);
    on
}

#[tauri::command]
fn win_is_pinned(app: AppHandle) -> bool {
    is_pinned(&app)
}

#[tauri::command]
fn win_zoom_step(app: AppHandle, dir: i32) {
    step_zoom(&app, dir);
}

#[tauri::command]
fn win_menu(app: AppHandle, window: WebviewWindow) {
    let _ = show_menu(&app, &window);
}

/// Giao diện gọi khi đã dựng xong: áp mức phóng rồi mới hiện cửa sổ,
/// để người dùng không thấy khung nhảy cỡ lúc mở app.
#[tauri::command]
fn ui_ready(app: AppHandle) {
    let z = current_zoom(&app);
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_zoom(z);
        let _ = win.emit("zoom", z);
        let _ = win.show();
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_localhost::Builder::new(PORT).build())
        .manage(AppState(Mutex::new(WinState::default())))
        .invoke_handler(tauri::generate_handler![
            win_close,
            win_minimize,
            win_toggle_pin,
            win_is_pinned,
            win_zoom_step,
            win_menu,
            ui_ready
        ])
        .on_menu_event(|app, event| {
            let id = event.id().0.clone();
            if let Some(idx) = id.strip_prefix("size:") {
                if let Ok(i) = idx.parse::<usize>() {
                    if i < ZOOMS.len() {
                        apply_zoom(app, ZOOMS[i]);
                    }
                }
                return;
            }
            match id.as_str() {
                "zoom_in" => step_zoom(app, 1),
                "zoom_out" => step_zoom(app, -1),
                "pin" => {
                    let on = !is_pinned(app);
                    set_pinned(app, on);
                }
                "quit" => {
                    save_state(app);
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_window_event(|window, event| match event {
            // Nhớ vị trí trong bộ nhớ khi kéo, ghi ra đĩa lúc đóng app.
            WindowEvent::Moved(_) => {
                let app = window.app_handle();
                if let (Ok(pos), Ok(sf)) = (window.outer_position(), window.scale_factor()) {
                    let lp = pos.to_logical::<f64>(sf);
                    if let Some(s) = app.try_state::<AppState>() {
                        let mut st = s.0.lock().unwrap();
                        st.x = Some(lp.x);
                        st.y = Some(lp.y);
                    }
                }
            }
            WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => {
                save_state(window.app_handle());
            }
            _ => {}
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let saved = load_state(&handle);
            let zoom = nearest_zoom(saved.zoom);
            {
                let s = handle.state::<AppState>();
                let mut st = s.0.lock().unwrap();
                *st = WinState { zoom, ..saved.clone() };
            }

            // Giao diện chạy trên localhost nên phải cấp quyền gọi lệnh từ đó.
            let url: Url = format!("http://localhost:{PORT}").parse().unwrap();
            let mut cap = CapabilityBuilder::new("localhost")
                .remote(format!("http://localhost:{PORT}/"))
                .remote(format!("http://localhost:{PORT}/*"))
                .window("main")
                .permission("core:default");
                .permission("core:default")
                .permission("core:window:allow-start-dragging");
            for p in APP_PERMISSIONS {
                cap = cap.permission(p);
            }
            app.add_capability(cap)?;

            let w = BASE_W * zoom;
            let h = BASE_H * zoom;
            let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("MiniPlayer")
                .inner_size(w, h)
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .resizable(false)
                .maximizable(false)
                .always_on_top(saved.pinned)
                .visible(false);
            if let (Some(x), Some(y)) = (saved.x, saved.y) {
                builder = builder.position(x, y);
            }
            let win = builder.build()?;

            // Lần đầu mở: đặt ở góc dưới bên phải màn hình.
            if saved.x.is_none() || saved.y.is_none() {
                if let Ok(Some(m)) = win.primary_monitor() {
                    let sf = m.scale_factor();
                    let area = m.work_area();
                    let ax = area.position.x as f64 / sf;
                    let ay = area.position.y as f64 / sf;
                    let aw = area.size.width as f64 / sf;
                    let ah = area.size.height as f64 / sf;
                    let _ = win.set_position(LogicalPosition::new(
                        ax + aw - w - 24.0,
                        ay + ah - h - 24.0,
                    ));
                }
            }
            let _ = win.set_zoom(zoom);

            // Phòng khi giao diện lỗi và không gọi ui_ready: vẫn hiện cửa sổ.
            let fallback = handle.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(3000));
                if let Some(w) = fallback.get_webview_window("main") {
                    if !w.is_visible().unwrap_or(true) {
                        let _ = w.show();
                    }
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("không khởi động được MiniPlayer");
}
