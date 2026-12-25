#[cfg(target_os = "macos")]
use crate::mac_update::Update;
#[cfg(target_os = "macos")]
use crate::macos as platform;
#[cfg(target_os = "windows")]
use crate::win32 as platform;
use crate::{
    media,
    runtime::{now, prepare_paste, Runtime},
    settings::SHORTCUTS,
};
use serde_json::{json, Value};
#[cfg(target_os = "windows")]
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::{
    path::PathBuf,
    str::FromStr,
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager, RunEvent, WebviewWindow, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
#[cfg(target_os = "windows")]
use tauri_plugin_updater::{Update, UpdaterExt};

pub struct AppState {
    pub runtime: Mutex<Runtime>,
    busy: AtomicBool,
    queue_busy: AtomicBool,
    modal: AtomicBool,
    showing: AtomicBool,
    hiding: AtomicBool,
    quitting: AtomicBool,
    flushed: AtomicBool,
    updating: AtomicBool,
    available_update: Mutex<Option<Update>>,
    #[cfg(target_os = "macos")]
    dock_free: AtomicBool,
    target: AtomicIsize,
    visibility: AtomicU64,
    latch: AtomicBool,
    ready: AtomicBool,
    search: AtomicU64,
    smoke: bool,
    operations: crate::serial::Serial,
}
impl AppState {
    fn new(runtime: Runtime, smoke: bool) -> Self {
        Self {
            runtime: Mutex::new(runtime),
            busy: AtomicBool::new(false),
            queue_busy: AtomicBool::new(false),
            modal: AtomicBool::new(false),
            showing: AtomicBool::new(false),
            hiding: AtomicBool::new(false),
            quitting: AtomicBool::new(false),
            flushed: AtomicBool::new(false),
            updating: AtomicBool::new(false),
            available_update: Mutex::new(None),
            #[cfg(target_os = "macos")]
            dock_free: AtomicBool::new(false),
            target: AtomicIsize::new(0),
            visibility: AtomicU64::new(0),
            latch: AtomicBool::new(false),
            ready: AtomicBool::new(false),
            search: AtomicU64::new(0),
            smoke,
            operations: crate::serial::Serial::default(),
        }
    }
}
struct Flag<'a>(&'a AtomicBool);
impl Drop for Flag<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}
#[cfg(all(test, target_os = "windows"))]
mod update_tests {
    use super::*;

    #[test]
    fn update_launch_requires_history_to_be_saved_and_failure_allows_retry() {
        let directory =
            std::env::temp_dir().join(format!("clipshelf-update-{}", uuid::Uuid::new_v4()));
        let runtime = Runtime::load(directory.clone(), None).unwrap();
        let s = AppState::new(runtime, true);
        {
            let mut runtime = s.runtime.lock().unwrap();
            runtime
                .store
                .add("synthetic update history", "fixture.exe", "", now());
            runtime.dirty = true;
            runtime.directory = directory.join("missing");
        }
        assert!(
            install_update(&s, || panic!("must not start installer when saving fails")).is_err()
        );
        s.runtime.lock().unwrap().directory = directory.clone();
        let result = install_update(&s, || {
            let saved = Runtime::load(directory.clone(), None).unwrap();
            assert_eq!(
                saved.store.items[0].text.as_ref(),
                "synthetic update history"
            );
            Err("synthetic installer failure".into())
        });
        assert_eq!(result.unwrap_err(), "synthetic installer failure");
        assert!(install_update(&s, || Ok(())).is_ok());
        std::fs::remove_dir_all(directory).unwrap();
    }
}
fn state(app: &tauri::AppHandle) -> Arc<AppState> {
    app.state::<Arc<AppState>>().inner().clone()
}
#[cfg(target_os = "windows")]
fn install_update(
    s: &AppState,
    install: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let ticket = s.operations.issue().ok_or("应用正在退出")?;
    let _turn = s.operations.wait(ticket);
    if s.quitting.load(Ordering::SeqCst) {
        return Err("应用正在退出".into());
    }
    if s.busy.swap(true, Ordering::SeqCst) {
        return Err("正在粘贴，请完成后再更新。".into());
    }
    let _busy = Flag(&s.busy);
    // Windows 安装器会直接退出进程。先保存已完成的操作，并持锁到安装器启动，阻止采集插入新历史。
    let mut runtime = s.runtime.lock().unwrap();
    runtime
        .save()
        .map_err(|_| "历史保存失败，已停止更新。请确认磁盘可写后重试。")?;
    install()
}
async fn update(
    app: &tauri::AppHandle,
    s: &Arc<AppState>,
    check: bool,
    args: Option<Value>,
) -> Result<Value, String> {
    #[cfg(target_os = "windows")]
    if !app.config().plugins.0.contains_key("updater") {
        return Err("此安装包未启用一键更新。".into());
    }
    if s.updating.swap(true, Ordering::SeqCst) {
        return Err("正在处理更新，请稍候。".into());
    }
    let _updating = Flag(&s.updating);
    if check {
        #[cfg(target_os = "windows")]
        let updater = app
            .updater_builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| "无法初始化更新检查。")?;
        #[cfg(target_os = "windows")]
        let available = updater
            .check()
            .await
            .map_err(|_| "无法检查更新，请确认网络可访问 GitHub 后重试。")?;
        #[cfg(target_os = "macos")]
        let available = {
            let current = app.package_info().version.clone();
            tauri::async_runtime::spawn_blocking(move || crate::mac_update::check(&current))
                .await
                .map_err(|_| "检查更新失败，请重试。")??
        };
        let result = json!({"version": available.as_ref().map(|update| &update.version)});
        *s.available_update.lock().unwrap() = available;
        return Ok(result);
    }
    let version = args
        .as_ref()
        .and_then(|args| args.get("version"))
        .and_then(Value::as_str);
    let update = s
        .available_update
        .lock()
        .unwrap()
        .take()
        .filter(|update| Some(update.version.as_str()) == version)
        .ok_or("请先重新检查更新。")?;
    #[cfg(target_os = "macos")]
    platform::open_update_download(&update.url)?;
    #[cfg(target_os = "windows")]
    download_and_install(s, update).await?;
    Ok(json!({"ok":true}))
}
#[cfg(target_os = "windows")]
async fn download_and_install(s: &Arc<AppState>, mut update: Update) -> Result<(), String> {
    // Tauri 的检查超时不会传给安装包下载。
    update.timeout = Some(Duration::from_secs(60));
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|_| "下载失败或更新签名验证未通过，请重新检查更新。")?;
    let s = Arc::clone(s);
    tauri::async_runtime::spawn_blocking(move || {
        install_update(&s, || {
            update
                .install(bytes)
                .map_err(|_| "无法启动更新安装程序，请重试。".into())
        })
    })
    .await
    .map_err(|_| "安装任务失败，请重试。")?
}
fn shelf(app: &tauri::AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("shelf")
}
#[cfg(target_os = "windows")]
fn window_target(window: &WebviewWindow) -> isize {
    window.hwnd().map(|h| h.0 as isize).unwrap_or(0)
}
#[cfg(target_os = "macos")]
fn window_target(_: &WebviewWindow) -> isize {
    std::process::id() as isize
}

#[cfg(target_os = "windows")]
const PASTE_MODIFIER: Modifiers = Modifiers::CONTROL;
#[cfg(target_os = "macos")]
const PASTE_MODIFIER: Modifiers = Modifiers::SUPER;

pub(crate) fn export_name(title: &str, id: &str) -> String {
    let source = if title.is_empty() {
        format!("ClipShelf-{}", crate::utf16::prefix(id, 8))
    } else {
        title.to_owned()
    };
    let mut name = crate::utf16::units(&source);
    for unit in &mut name {
        if *unit < 32 || [60, 62, 58, 34, 47, 92, 124, 63, 42].contains(unit) {
            *unit = 95;
        }
    }
    while name.last().is_some_and(|unit| [46, 32].contains(unit)) {
        name.pop();
    }
    name.truncate(80);
    if name.is_empty() {
        "ClipShelf".into()
    } else {
        crate::utf16::encode_units(&name)
    }
}

#[cfg(target_os = "macos")]
fn choose_file(
    app: &tauri::AppHandle,
    export: bool,
    default: String,
) -> Result<Option<PathBuf>, String> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSSavePanel};
    use objc2_foundation::{NSArray, NSString, NSURL};

    let picture_dir = app.path().picture_dir().ok();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    app.run_on_main_thread(move || {
        let mtm = MainThreadMarker::new().expect("AppKit 文件对话框必须在主线程打开");
        let png = NSString::from_str("public.png");
        let url = if export {
            let panel = NSSavePanel::savePanel(mtm);
            // 文件类型由保存面板校验，避免用 PNG 数据覆盖其他格式的文件。
            #[allow(deprecated)]
            panel.setAllowedFileTypes(Some(&NSArray::from_slice(&[&*png])));
            if let Some(directory) = picture_dir.and_then(|path| NSURL::from_file_path(&path)) {
                panel.setDirectoryURL(Some(&directory));
            }
            panel.setNameFieldStringValue(&NSString::from_str(&crate::utf16::lossy(&default)));
            (panel.runModal() == NSModalResponseOK)
                .then(|| panel.URL())
                .flatten()
        } else {
            let panel = NSOpenPanel::openPanel(mtm);
            panel.setCanChooseDirectories(false);
            panel.setAllowsMultipleSelection(false);
            let jpeg = NSString::from_str("public.jpeg");
            #[allow(deprecated)]
            panel.setAllowedFileTypes(Some(&NSArray::from_slice(&[&*png, &*jpeg])));
            (panel.runModal() == NSModalResponseOK)
                .then(|| panel.URL())
                .flatten()
        };
        let _ = tx.send(
            url.map(|url| url.to_file_path().ok_or("无法读取文件路径"))
                .transpose(),
        );
    })
    .map_err(|_| "无法打开文件对话框")?;
    rx.recv()
        .map_err(|_| "无法打开文件对话框")?
        .map_err(str::to_owned)
}

#[cfg(target_os = "macos")]
fn error_dialog(message: &str) {
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        eprintln!("{message}");
        return;
    };
    let alert = objc2_app_kit::NSAlert::new(mtm);
    alert.setMessageText(&objc2_foundation::NSString::from_str("ClipShelf"));
    alert.setInformativeText(&objc2_foundation::NSString::from_str(message));
    alert.runModal();
}
#[cfg(target_os = "windows")]
use platform::error_dialog;
pub fn broadcast(app: &tauri::AppHandle) {
    if let Some(window) = shelf(app) {
        if window.is_visible().unwrap_or(false) {
            let s = state(app);
            let packet = s.runtime.lock().unwrap().packet(false);
            let _ = window.emit("state-changed", packet);
        }
    }
}
fn notice_error(app: &tauri::AppHandle, error: String) {
    state(app).runtime.lock().unwrap().error = error;
    broadcast(app);
}
fn emit_packet(app: &tauri::AppHandle, packet: &Value) {
    if let Some(window) = shelf(app) {
        if window.is_visible().unwrap_or(false) {
            let _ = window.emit("state-changed", packet);
        }
    }
}
fn fit(app: &tauri::AppHandle, _target: isize, height: Option<f64>) {
    let Some(window) = shelf(app) else {
        return;
    };
    let s = state(app);
    let runtime = s.runtime.lock().unwrap();
    let desired = height.unwrap_or(if runtime.store.settings.compact {
        crate::settings::COMPACT_HEIGHT
    } else {
        f64::from(runtime.store.settings.height)
    });
    drop(runtime);
    #[cfg(target_os = "windows")]
    let (x, y, width, height, scale) = platform::work_area(_target);
    #[cfg(target_os = "macos")]
    let (x, y, width, height, scale) = {
        let layout = height.is_none().then(|| platform::window_layout(_target));
        let target_monitor = layout
            .as_ref()
            .and_then(|l| l.target_center())
            .and_then(|(x, y)| window.monitor_from_point(x, y).ok().flatten());
        let monitor = target_monitor.or_else(|| {
            if window.is_visible().unwrap_or(false) {
                window.current_monitor().ok().flatten()
            } else {
                use objc2_core_graphics::CGEvent;
                let event = CGEvent::new(None)?;
                let position = CGEvent::location(Some(&event));
                window
                    .monitor_from_point(position.x, position.y)
                    .ok()
                    .flatten()
            }
        });
        let Some(monitor) = monitor.or_else(|| window.primary_monitor().ok().flatten()) else {
            return;
        };
        let scale = monitor.scale_factor();
        let pos = monitor.position();
        let size = monitor.size();
        if let Some(layout) = layout {
            let screen = [
                pos.x as f64,
                pos.y as f64,
                size.width as f64,
                size.height as f64,
            ]
            .map(|n| n / scale);
            s.dock_free.store(layout.fills(screen), Ordering::SeqCst);
        }
        if s.dock_free.load(Ordering::SeqCst) {
            (pos.x, pos.y, size.width as i32, size.height as i32, scale)
        } else {
            let area = monitor.work_area();
            (
                area.position.x,
                area.position.y,
                area.size.width as i32,
                area.size.height as i32,
                scale,
            )
        }
    };
    #[cfg(target_os = "macos")]
    let (side, bottom) = (
        0.0,
        if s.dock_free.load(Ordering::SeqCst) {
            0.0
        } else {
            12.0
        },
    );
    #[cfg(target_os = "windows")]
    let (side, bottom) = (8.0, 4.0);
    let side_inset = (side * scale).round() as i32;
    let bottom_inset = (bottom * scale).round() as i32;
    let panel_width = (width - 2 * side_inset).max(1);
    let panel_height = (desired * scale)
        .round()
        .min(f64::from(height - side_inset - bottom_inset))
        .max(1.0) as u32;
    let position = tauri::PhysicalPosition::new(
        x + (width - panel_width) / 2,
        y + height - panel_height as i32 - bottom_inset,
    );
    let size = tauri::PhysicalSize::new(panel_width as u32, panel_height);
    #[cfg(target_os = "windows")]
    let (same_scale, desired_size, desired_position) = (true, size, position);
    #[cfg(target_os = "macos")]
    // Tao 按窗口当前屏幕的倍率解释物理坐标，跨屏移动时必须传目标屏幕的逻辑坐标。
    let (same_scale, desired_size, desired_position) = (
        window.scale_factor().ok() == Some(scale),
        size.to_logical::<f64>(scale),
        position.to_logical::<f64>(scale),
    );
    if !same_scale || window.inner_size().ok() != Some(size) {
        let _ = window.set_size(desired_size);
    }
    if !same_scale || window.outer_position().ok() != Some(position) {
        let _ = window.set_position(desired_position);
    }
}
fn hide(app: &tauri::AppHandle, immediate: bool) {
    let Some(window) = shelf(app) else {
        return;
    };
    if !window.is_visible().unwrap_or(false) {
        return;
    }
    let s = state(app);
    if !immediate && s.hiding.swap(true, Ordering::SeqCst) {
        return;
    }
    let epoch = s.visibility.fetch_add(1, Ordering::SeqCst) + 1;
    let reduce = s.runtime.lock().unwrap().store.settings.reduce_motion;
    let _ = window.emit("shelf-hide", ());
    if immediate || reduce {
        s.hiding.store(false, Ordering::SeqCst);
        let _ = window.hide();
        let _ = window.emit("shelf-suspend", ());
    } else {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(135));
            if s.visibility.load(Ordering::SeqCst) == epoch {
                s.hiding.store(false, Ordering::SeqCst);
                let _ = window.hide();
                let _ = window.emit("shelf-suspend", ());
            }
        });
    }
}
#[cfg(target_os = "macos")]
const RELOAD_PASTE_ACCESS: i32 = 84;

fn external_target(candidate: Option<isize>, own: isize) -> isize {
    candidate.filter(|&pid| pid != 0 && pid != own).unwrap_or(0)
}

#[test]
fn missing_or_self_target_never_reuses_the_previous_app() {
    assert_eq!(external_target(Some(41), 90), 41);
    assert_eq!(external_target(Some(72), 90), 72);
    assert_eq!(external_target(Some(90), 90), 0);
    assert_eq!(external_target(None, 90), 0);
}

fn emit_show(window: &WebviewWindow, preserve: bool) {
    #[cfg(target_os = "macos")]
    let auto_paste = platform::can_auto_paste();
    #[cfg(target_os = "windows")]
    let auto_paste = true;
    let _ = window.emit(
        "shelf-show",
        json!({"preserve":preserve,"autoPaste":auto_paste}),
    );
}
fn show(app: &tauri::AppHandle, target: Option<isize>) {
    let Some(window) = shelf(app) else {
        return;
    };
    let s = state(app);
    if s.busy.load(Ordering::SeqCst)
        || s.modal.load(Ordering::SeqCst)
        || s.quitting.load(Ordering::SeqCst)
    {
        return;
    }
    if s.showing.swap(true, Ordering::SeqCst) {
        return;
    }
    let _showing = Flag(&s.showing);
    let target = external_target(target, window_target(&window));
    #[cfg(target_os = "macos")]
    if target != 0 && platform::foreground() != target {
        // 排队期间用户切换了应用，取消这次过期的唤起。
        return;
    }
    let visible = window.is_visible().unwrap_or(false);
    if visible
        && !s.hiding.swap(false, Ordering::SeqCst)
        && !(cfg!(target_os = "macos") && target != 0 && !window.is_focused().unwrap_or(false))
    {
        hide(app, false);
        return;
    }
    // 退出动画被打断、固定面板重新唤起时也必须替换目标。
    s.visibility.fetch_add(1, Ordering::SeqCst);
    s.target.store(target, Ordering::SeqCst);
    if visible {
        #[cfg(target_os = "macos")]
        fit(app, target, None);
        emit_show(&window, true);
        let _ = window.emit("shelf-visible", ());
        let _ = window.set_focus();
        return;
    }
    fit(app, target, None);
    let packet = s.runtime.lock().unwrap().packet(false);
    let _ = window.emit("state-changed", packet);
    emit_show(&window, false);
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit("shelf-visible", ());
}
fn tray_target() -> Option<isize> {
    #[cfg(target_os = "macos")]
    let target = Some(platform::foreground());
    #[cfg(target_os = "windows")]
    let target = None;
    target
}
#[cfg(target_os = "macos")]
fn open_from_launcher(app: &tauri::AppHandle) {
    let Some(s) = app.try_state::<Arc<AppState>>() else {
        return;
    };
    let s = s.inner().clone();
    if !s.ready.load(Ordering::SeqCst) || s.quitting.load(Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(window) = shelf(&app) {
            if window.is_visible().unwrap_or(false) && !s.hiding.load(Ordering::SeqCst) {
                let _ = window.set_focus();
            } else {
                show(&app, None);
            }
        }
    });
}
fn toggle_shortcut(app: tauri::AppHandle) {
    let s = state(&app);
    if s.latch.swap(true, Ordering::SeqCst) {
        return;
    }
    let target = platform::foreground();
    std::thread::spawn(move || {
        let start = Instant::now();
        show(&app, Some(target));
        while platform::key_down(0x56) || start.elapsed() < Duration::from_millis(180) {
            if s.quitting.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        s.latch.store(false, Ordering::SeqCst);
    });
}
fn shortcut_unavailable(keys: &str) -> String {
    format!("{keys} 注册失败，请在偏好设置中更换快捷键。")
}

fn configure(app: &tauri::AppHandle, next: &crate::settings::Settings) -> Result<(), String> {
    let s = state(app);
    if s.smoke {
        return Ok(());
    }
    let shortcut = Shortcut::from_str(&next.shortcut).map_err(|_| "快捷键无效")?;
    if !app.global_shortcut().is_registered(shortcut) {
        app.global_shortcut()
            .register(shortcut)
            .map_err(|_| format!("{} 已被其他应用占用，请选择其他快捷键", next.shortcut))?;
    }
    #[cfg(target_os = "windows")]
    if platform::startup_read() != next.open_at_login {
        platform::startup_set(next.open_at_login)?;
    }
    // 新快捷键和系统设置成功后再释放旧键，失败仍可恢复原快捷键。
    for old in SHORTCUTS {
        if old != next.shortcut {
            if let Ok(key) = Shortcut::from_str(old) {
                let _ = app.global_shortcut().unregister(key);
            }
        }
    }
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(format!("ClipShelf · {}", next.shortcut)));
    }
    Ok(())
}
fn use_content(
    app: &tauri::AppHandle,
    ids: &[String],
    copy_only: bool,
    plain: bool,
) -> Result<Value, String> {
    let s = state(app);
    let window = shelf(app).ok_or("面板不存在")?;
    let target = s.target.load(Ordering::SeqCst);
    let (payload, image, shortcut) = {
        let mut runtime = s.runtime.lock().unwrap();
        runtime.capture_epoch += 1;
        let mut seen = std::collections::HashSet::new();
        let selected: Vec<_> = ids
            .iter()
            .filter(|id| seen.insert(*id))
            .filter_map(|id| runtime.store.items.iter().find(|item| &item.id == id))
            .collect();
        let payload = prepare_paste(&selected, &runtime.store.settings, plain)?;
        let image = if let Some(id) = &payload.media_id {
            Some(media::decode(&runtime.media.read(id, false)?)?)
        } else {
            None
        };
        (payload, image, runtime.store.settings.shortcut.clone())
    };
    if s.smoke {
        return Ok(json!({"ok":true,"copied":copy_only,"simulated":true}));
    }
    let seq = if let Some(image) = image {
        platform::write_image(window_target(&window), &image)?
    } else {
        platform::write_text(window_target(&window), &payload.text, &payload.html)?
    };
    {
        let mut runtime = s.runtime.lock().unwrap();
        runtime.last_sequence = seq;
        #[cfg(target_os = "windows")]
        {
            runtime.last_signature = if let Some(id) = &payload.media_id {
                format!("image:{id}")
            } else {
                let html = if payload.html.is_empty() {
                    String::new()
                } else {
                    platform::parse_html(&platform::html_bytes(&payload.html))
                };
                media::hash(format!("{}\0{html}", payload.text).as_bytes())
            };
        }
    }
    if copy_only {
        return Ok(json!({"ok":true,"copied":true}));
    }
    if target == 0 {
        return Err(format!(
            "已复制。请从目标应用按 {shortcut} 呼出面板，再直接粘贴。"
        ));
    }
    #[cfg(target_os = "windows")]
    let result = platform::paste(target, window_target(&window));
    #[cfg(target_os = "macos")]
    let result = match platform::paste(target, window_target(&window), seq) {
        Ok(platform::PasteOutcome::Manual) => {
            hide(app, true);
            return Ok(json!({"ok":true,"copied":true,"manualPaste":true}));
        }
        Ok(platform::PasteOutcome::Sent) => Ok(()),
        Err(error) => Err(error),
    };
    match result {
        Ok(()) => {
            let mut runtime = s.runtime.lock().unwrap();
            if runtime.error.starts_with("已复制；自动粘贴失败") {
                runtime.error.clear();
            }
            drop(runtime);
            hide(app, true);
            Ok(json!({"ok":true}))
        }
        Err(error) => {
            if !window.is_focused().unwrap_or(false) {
                hide(app, true);
            }
            #[cfg(target_os = "macos")]
            if platform::sequence() != seq {
                return Err("剪贴板内容已更新，请重新选择需要粘贴的记录。".into());
            }
            let key = if cfg!(target_os = "macos") {
                "⌘V"
            } else {
                "Ctrl+V"
            };
            let error = format!("已复制；自动粘贴失败，可回原窗口按 {key}。{error}");
            notice_error(app, error.clone());
            Err(error)
        }
    }
}
fn should_advance_queue(result: &Value) -> bool {
    // 未授权时只是把内容交给用户手动粘贴，不能假定这一项已经用过。
    result["ok"] == true && result["manualPaste"] != true
}

#[cfg(test)]
#[test]
fn queue_keeps_manual_fallback_but_advances_for_explicit_copy_and_paste() {
    assert!(!should_advance_queue(
        &json!({"ok":true,"copied":true,"manualPaste":true})
    ));
    assert!(!should_advance_queue(&json!({"ok":false})));
    assert!(should_advance_queue(&json!({"ok":true,"copied":true})));
    assert!(should_advance_queue(&json!({"ok":true})));
}

fn next_queue(
    app: &tauri::AppHandle,
    copy: bool,
    captured_target: Option<isize>,
) -> Result<Value, String> {
    let s = state(app);
    #[cfg(target_os = "macos")]
    if !copy && !s.smoke && !platform::can_auto_paste() {
        return Err("自动粘贴未开启，请在面板中选择“复制下一项”，再按 ⌘V。".into());
    }
    if let Some(target) = captured_target {
        let own = window_target(&shelf(app).ok_or("面板不存在")?);
        if target != own {
            s.target.store(target, Ordering::SeqCst);
        }
    }
    let id = {
        let mut runtime = s.runtime.lock().unwrap();
        runtime.clean_queue();
        runtime.queue.first().cloned().ok_or("顺序粘贴队列为空")?
    };
    let result = use_content(app, std::slice::from_ref(&id), copy, false)?;
    if should_advance_queue(&result) {
        let mut runtime = s.runtime.lock().unwrap();
        if runtime.queue.first() == Some(&id) {
            runtime.queue.remove(0);
        }
    }
    broadcast(app);
    Ok(result)
}
fn ids(value: Option<&Value>) -> Result<Vec<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(id)) => Ok(vec![id.clone()]),
        Some(Value::Array(values)) if values.len() <= 2000 => values
            .iter()
            .map(|id| id.as_str().map(str::to_owned).ok_or("内容标识无效".into()))
            .collect(),
        _ => Err("内容标识无效".into()),
    }
}
fn string<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or("")
}
fn dispatch(app: &tauri::AppHandle, command: &str, args: &Value) -> Result<Value, String> {
    let s = state(app);
    match command {
        "state" => {
            let mut runtime = s.runtime.lock().unwrap();
            #[cfg(target_os = "windows")]
            if !s.smoke {
                runtime.store.settings.open_at_login = platform::startup_read();
            }
            Ok(runtime.packet(true))
        }
        #[cfg(target_os = "macos")]
        "source-icon" => {
            let id = string(args, "id");
            let bundle = s
                .runtime
                .lock()
                .unwrap()
                .store
                .items
                .iter()
                .find(|item| item.id == id && item.source_bundle == string(args, "bundle"))
                .map(|item| item.source_bundle.clone());
            Ok(json!(bundle.as_deref().and_then(platform::source_icon)))
        }
        #[cfg(target_os = "macos")]
        "paste-settings" => {
            platform::open_paste_settings()?;
            Ok(json!({"ok":true,"autoPaste":platform::can_auto_paste()}))
        }
        #[cfg(target_os = "macos")]
        "paste-access" => Ok(json!({"ok":true,"autoPaste":platform::can_auto_paste()})),
        #[cfg(target_os = "macos")]
        "reload-paste-access" if !s.smoke => {
            if platform::can_auto_paste() {
                return Ok(json!({"ok":true,"autoPaste":true}));
            }
            // 先走正常退出流程，等待写入和历史保存完成后才能重新启动。
            app.exit(RELOAD_PASTE_ACCESS);
            Ok(json!({"ok":true,"restarting":true}))
        }
        "ready" => {
            if !s.ready.swap(true, Ordering::SeqCst)
                && !std::env::args().any(|arg| arg == "--background")
            {
                show(app, None);
            }
            Ok(json!({"ok":true}))
        }
        "text" => {
            let runtime = s.runtime.lock().unwrap();
            let item = runtime
                .store
                .items
                .iter()
                .find(|item| item.id == string(args, "id"))
                .ok_or("内容已删除")?;
            Ok(json!({"ok":true,"text":item.text}))
        }
        "mutate" => {
            let action = string(args, "action");
            let ids = ids(args.get("id"))?;
            #[cfg(target_os = "macos")]
            let sequence = if ["pause", "settings"].contains(&action) {
                platform::sequence()
            } else {
                0
            };
            let mut runtime = s.runtime.lock().unwrap();
            let previous = runtime.store.settings.clone();
            runtime.mutate(action, &ids, args.get("value"), |settings| {
                configure(app, settings)
            })?;
            if action == "settings" {
                if runtime.shortcut.is_empty()
                    && runtime.error == shortcut_unavailable(&previous.shortcut)
                {
                    runtime.error.clear();
                }
                runtime.shortcut = runtime.store.settings.shortcut.clone();
            }
            #[cfg(target_os = "macos")]
            if action == "pause"
                || (action == "settings"
                    && (previous.capture_images != runtime.store.settings.capture_images
                        || previous.ignore_confidential
                            != runtime.store.settings.ignore_confidential
                        || previous.ignored_apps != runtime.store.settings.ignored_apps))
            {
                // 采集策略变更只对下一次复制生效，其他偏好更改不跳过待采集的内容。
                runtime.last_sequence = sequence;
            }
            #[cfg(target_os = "windows")]
            if ["pause", "settings"].contains(&action) {
                runtime.last_signature.clear();
                runtime.last_sequence =
                    if !previous.capture_images && runtime.store.settings.capture_images {
                        0
                    } else {
                        platform::sequence()
                    };
            }
            let packet = runtime.packet(false);
            drop(runtime);
            emit_packet(app, &packet);
            if action == "settings" || action == "undo" {
                fit(app, s.target.load(Ordering::SeqCst), None);
            }
            Ok(json!({"ok":true,"state":packet}))
        }
        "image" => {
            let data = s.runtime.lock().unwrap().image(
                string(args, "id"),
                args.get("thumbnail")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
            )?;
            Ok(json!({"ok":true,"dataUrl":data}))
        }
        "image-rotate" => {
            let rotation = args
                .get("rotation")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("旋转角度无效")?;
            let mut runtime = s.runtime.lock().unwrap();
            runtime.rotate_image(string(args, "id"), rotation)?;
            let packet = runtime.packet(false);
            drop(runtime);
            emit_packet(app, &packet);
            Ok(json!({"ok":true,"state":packet}))
        }
        "image-import" | "image-export" => {
            if s.smoke {
                return Ok(json!({"ok":true,"canceled":true}));
            }
            let export = command == "image-export";
            let (default, bytes) = if export {
                let mut runtime = s.runtime.lock().unwrap();
                let item = runtime
                    .store
                    .items
                    .iter()
                    .find(|item| item.id == string(args, "id"))
                    .ok_or("图片不存在")?;
                let image = item.image.as_ref().ok_or("图片不存在")?.media_id.clone();
                let name = format!("{}.png", export_name(&item.title, &item.id));
                (name, Some(runtime.media.read(&image, false)?))
            } else {
                (String::new(), None)
            };
            #[cfg(target_os = "windows")]
            let path = {
                let window = shelf(app).ok_or("面板不存在")?;
                let default = if export {
                    let path = app
                        .path()
                        .picture_dir()
                        .unwrap_or_else(|_| {
                            std::env::var_os("USERPROFILE")
                                .map(PathBuf::from)
                                .unwrap_or_default()
                                .join("Pictures")
                        })
                        .join(std::ffi::OsString::from_wide(&crate::utf16::units(
                            &default,
                        )));
                    crate::utf16::encode_units(&path.as_os_str().encode_wide().collect::<Vec<_>>())
                } else {
                    default
                };
                platform::choose_file(window_target(&window), export, &default)?
            };
            #[cfg(target_os = "macos")]
            let path = choose_file(app, export, default)?;
            let Some(path) = path else {
                return Ok(json!({"ok":true,"canceled":true}));
            };
            // 不等待用户关对话框，但用户确认后的文件写盘必须在退出保存屏障之前完成。
            let ticket = s.operations.issue().ok_or("应用正在退出")?;
            let _turn = s.operations.wait(ticket);
            if s.quitting.load(Ordering::SeqCst) {
                return Err("应用正在退出".into());
            }
            if let Some(bytes) = bytes {
                #[cfg(target_os = "windows")]
                std::fs::write(path, bytes.as_ref()).map_err(|_| "图片导出失败")?;
                #[cfg(target_os = "macos")]
                media::atomic_write(&path, bytes.as_ref())
                    .map_err(|error| format!("图片导出失败：{error}"))?;
                Ok(json!({"ok":true}))
            } else {
                let mut runtime = s.runtime.lock().unwrap();
                if s.quitting.load(Ordering::SeqCst) {
                    return Err("应用正在退出".into());
                }
                let id = runtime.import_image(&path)?;
                let packet = runtime.packet(false);
                drop(runtime);
                emit_packet(app, &packet);
                Ok(json!({"ok":true,"id":id,"state":packet}))
            }
        }
        "use" => use_content(
            app,
            &ids(args.get("id"))?,
            args.get("copyOnly")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            args.get("plain").and_then(Value::as_bool).unwrap_or(false),
        ),
        "stack" => {
            let action = string(args, "action");
            if ["next", "copy"].contains(&action) {
                return next_queue(app, action == "copy", None);
            }
            let mut runtime = s.runtime.lock().unwrap();
            if s.busy.load(Ordering::SeqCst) || s.queue_busy.load(Ordering::SeqCst) {
                return Err("正在粘贴，请稍候".into());
            }
            match action {
                "add" => runtime.queue_add(&ids(args.get("ids"))?)?,
                "clear" => runtime.queue.clear(),
                "reverse" => runtime.queue.reverse(),
                _ => return Err("队列操作无效".into()),
            }
            drop(runtime);
            broadcast(app);
            Ok(json!({"ok":true}))
        }
        "hide" => {
            hide(app, false);
            Ok(json!({"ok":true}))
        }
        "smoke-exit" if s.smoke => {
            app.exit(0);
            Ok(json!({"ok":true}))
        }
        "resize" => {
            let height = args
                .get("height")
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite())
                .ok_or("高度无效")?
                .clamp(crate::settings::MIN_HEIGHT, crate::settings::MAX_HEIGHT);
            fit(app, s.target.load(Ordering::SeqCst), Some(height));
            if args.get("finish").and_then(Value::as_bool) == Some(true) {
                let window = shelf(app).ok_or("面板不存在")?;
                let height = window.inner_size().map_err(|_| "无法读取窗口高度")?.height as f64
                    / window.scale_factor().map_err(|_| "无法读取窗口缩放")?;
                let mut runtime = s.runtime.lock().unwrap();
                let before = runtime.store.settings.clone();
                runtime.store.settings.height = height.round() as u32;
                runtime.store.settings.compact = height < crate::settings::COMPACT_THRESHOLD;
                if let Err(error) = runtime.save() {
                    runtime.store.settings = before;
                    return Err(error);
                }
                drop(runtime);
                broadcast(app);
            }
            Ok(json!({"ok":true}))
        }
        _ => Err("未知操作".into()),
    }
}
#[tauri::command]
async fn clips(
    app: tauri::AppHandle,
    command: String,
    args: Option<Value>,
) -> Result<Value, String> {
    let shared = state(&app);
    if shared.quitting.load(Ordering::SeqCst) {
        return Err("应用正在退出".into());
    }
    #[cfg(target_os = "windows")]
    let update_action = "update-install";
    #[cfg(target_os = "macos")]
    let update_action = "update-download";
    if command == "update-check" || command == update_action {
        return update(&app, &shared, command == "update-check", args).await;
    }
    // 在接收请求时占位，重复点击必须立即拒绝，不能在线程池排队后再次粘贴。
    let modal = ["image-import", "image-export"].contains(&command.as_str());
    let queue = command == "stack"
        && args
            .as_ref()
            .is_some_and(|args| ["next", "copy"].contains(&string(args, "action")));
    let busy = command == "use" || queue;
    if modal && shared.modal.swap(true, Ordering::SeqCst) {
        return Ok(json!({"ok":false,"error":"文件对话框已打开"}));
    }
    if queue && shared.queue_busy.swap(true, Ordering::SeqCst) {
        return Ok(json!({"ok":false,"error":"正在粘贴队列内容"}));
    }
    if busy
        && ((!queue && shared.queue_busy.load(Ordering::SeqCst))
            || shared.busy.swap(true, Ordering::SeqCst))
    {
        if queue {
            shared.queue_busy.store(false, Ordering::SeqCst);
        }
        return Ok(json!({"ok":false,"error":"正在粘贴，请稍候"}));
    }
    if shared.quitting.load(Ordering::SeqCst) {
        if modal {
            shared.modal.store(false, Ordering::SeqCst);
        }
        if queue {
            shared.queue_busy.store(false, Ordering::SeqCst);
        }
        if busy {
            shared.busy.store(false, Ordering::SeqCst);
        }
        return Err("应用正在退出".into());
    }
    let ticket = if ["mutate", "image-rotate", "resize"].contains(&command.as_str()) {
        Some(shared.operations.issue().ok_or("应用正在退出")?)
    } else {
        None
    };
    let request = if command == "search" {
        state(&app).search.fetch_add(1, Ordering::SeqCst) + 1
    } else {
        0
    };
    let result = tauri::async_runtime::spawn_blocking(move || {
        let _modal = modal.then(|| Flag(&shared.modal));
        let _queue = queue.then(|| Flag(&shared.queue_busy));
        let _busy = busy.then(|| Flag(&shared.busy));
        // blocking 线程池不保证启动顺序；票据保持原 stateTask 的请求顺序。
        let _turn = ticket.map(|ticket| shared.operations.wait(ticket));
        let args = args.unwrap_or_else(|| json!({}));
        let result = if command == "search" {
            search(&app, string(&args, "query"), request)
        } else {
            dispatch(&app, &command, &args)
        };
        match result {
            Err(error) if command != "search" && command != "state" => {
                broadcast(&app);
                Ok(json!({"ok":false,"error":error}))
            }
            result => result,
        }
    })
    .await
    .map_err(|_| "后台任务失败".to_owned())?;
    result
}
fn search(app: &tauri::AppHandle, query: &str, request: u64) -> Result<Value, String> {
    if crate::utf16::len(query) > 4096 {
        return Err("搜索内容过长".into());
    }
    let s = state(app);
    let (items, revision) = {
        let runtime = s.runtime.lock().unwrap();
        (runtime.store.items.clone(), runtime.revision())
    };
    let words = crate::utf16::Search::new(query)?;
    let mut matches = Vec::new();
    let mut chars = 0;
    for (index, item) in items.iter().enumerate() {
        if s.search.load(Ordering::SeqCst) != request {
            return Ok(json!({"matches":[],"revision":revision,"query":query}));
        }
        if let Some(priority) = words.priority(&item.text, &item.title, &item.source) {
            matches.push((&item.id, priority));
        }
        chars += item.text.len();
        if index % 32 == 31 || chars >= 524288 {
            std::thread::yield_now();
            chars = 0;
        }
    }
    Ok(json!({"matches":matches,"revision":revision,"query":query}))
}
fn record_packet(
    runtime: &mut Runtime,
    packet: platform::Packet,
    origin: crate::store::SourceApp,
) -> Result<bool, String> {
    // macOS 已按 changeCount 跳过同一次写入。新版本即使内容相同也要交给历史库，
    // 由它更新来源、时间或重新建立已删除的记录。
    let added = match packet {
        platform::Packet::Text { text, html } => {
            if crate::content::trim(&text).is_empty() {
                return Ok(false);
            }
            #[cfg(target_os = "windows")]
            {
                let signature = media::hash(format!("{text}\0{html}").as_bytes());
                if runtime.last_signature == signature {
                    return Ok(false);
                }
                runtime.last_signature = signature;
            }
            runtime.store.add(&text, origin, &html, now())
        }
        platform::Packet::Image(image) => {
            let metadata = runtime.write_image(&image)?;
            #[cfg(target_os = "windows")]
            {
                let signature = format!("image:{}", metadata.media_id);
                if runtime.last_signature == signature {
                    return Ok(false);
                }
                runtime.last_signature = signature;
            }
            runtime.store.add_image(metadata, origin, now())?
        }
    };
    if !added {
        runtime.collect();
        return Err("历史容量已满，固定内容较多；请清理部分收藏或分组后再复制".into());
    }
    Ok(true)
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn recopy_updates_origin_and_recovers_deleted_text_and_images() {
    let directory = std::env::temp_dir().join(format!("clipshelf-recopy-{}", uuid::Uuid::new_v4()));
    let mut runtime = Runtime::load(directory.clone(), None).unwrap();
    let text = || platform::Packet::Text {
        text: "example".into(),
        html: "<b>example</b>".into(),
    };
    let picture = || platform::Packet::Image(image::DynamicImage::new_rgb8(4, 8));
    for packet in [text as fn() -> platform::Packet, picture] {
        assert!(record_packet(&mut runtime, packet(), "Editor".into()).unwrap());
        let first = runtime.store.items[0].id.clone();
        assert!(record_packet(&mut runtime, packet(), "Safari".into()).unwrap());
        assert_eq!(runtime.store.items.len(), 1);
        assert_eq!(runtime.store.items[0].id, first);
        assert_eq!(runtime.store.items[0].source, "Safari");
        runtime
            .mutate("delete", &[first], None, |_| Ok(()))
            .unwrap();
        assert!(record_packet(&mut runtime, packet(), "Safari".into()).unwrap());
        assert_eq!(runtime.store.items.len(), 1);
        runtime.mutate("clear", &[], None, |_| Ok(())).unwrap();
    }
    drop(runtime);
    std::fs::remove_dir_all(directory).unwrap();
}

fn monitor(app: tauri::AppHandle, events: std::sync::mpsc::Receiver<()>) {
    let s = state(&app);
    let event_mode = s.runtime.lock().unwrap().events;
    let mut next_poll = Instant::now();
    let mut retries: Vec<Instant> = Vec::new();
    let mut dirty_since: Option<Instant> = None;
    let mut storage_error = String::new();
    while !s.quitting.load(Ordering::SeqCst) {
        let current = Instant::now();
        let mut wait = next_poll
            .saturating_duration_since(current)
            .min(Duration::from_millis(500));
        if let Some(at) = dirty_since {
            wait = wait.min((at + Duration::from_millis(120)).saturating_duration_since(current));
        }
        for at in &retries {
            wait = wait.min(at.saturating_duration_since(current));
        }
        let wait = wait.max(Duration::from_millis(10));
        let event = if event_mode {
            events.recv_timeout(wait).is_ok()
        } else {
            std::thread::sleep(wait);
            false
        };
        if event {
            while events.try_recv().is_ok() {}
            std::thread::sleep(Duration::from_millis(40));
            retries = vec![
                Instant::now() + Duration::from_millis(120),
                Instant::now() + Duration::from_millis(410),
            ];
        }
        let current = Instant::now();
        let retry = retries.iter().any(|at| *at <= current);
        retries.retain(|at| *at > current);
        let mut changed = false;
        #[cfg(target_os = "macos")]
        let mut resumed_epoch = None;
        {
            let mut runtime = s.runtime.lock().unwrap();
            if runtime.store.resume_expired(now()) {
                runtime.capture_epoch += 1;
                #[cfg(target_os = "windows")]
                {
                    runtime.last_signature.clear();
                    runtime.last_sequence = platform::sequence();
                }
                #[cfg(target_os = "macos")]
                {
                    resumed_epoch = Some(runtime.capture_epoch);
                }
                runtime.dirty = true;
                changed = true;
                dirty_since = Some(current);
            }
            if runtime.dirty
                && dirty_since
                    .is_some_and(|at| current.duration_since(at) >= Duration::from_millis(120))
            {
                match runtime.save() {
                    Ok(()) => {
                        if !storage_error.is_empty() && runtime.error == storage_error {
                            runtime.error.clear();
                            changed = true;
                        }
                        storage_error.clear();
                        runtime.collect();
                        dirty_since = None;
                    }
                    Err(error) => {
                        storage_error = error.clone();
                        runtime.error = error;
                        dirty_since = Some(current + Duration::from_secs(1));
                        changed = true;
                    }
                }
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(epoch) = resumed_epoch {
            // NSPasteboard 需要主线程，释放状态锁后才能等待它返回。
            let sequence = platform::sequence();
            let mut runtime = s.runtime.lock().unwrap();
            if runtime.capture_epoch == epoch && !s.busy.load(Ordering::SeqCst) {
                runtime.last_sequence = sequence;
            }
        }
        if (event || retry || current >= next_poll) && !s.busy.load(Ordering::SeqCst) {
            let poll_ms = if event_mode {
                5000
            } else if cfg!(target_os = "macos") {
                250
            } else {
                750
            };
            next_poll = current + Duration::from_millis(poll_ms);
            let (settings, epoch, paused, last) = {
                let runtime = s.runtime.lock().unwrap();
                (
                    runtime.store.settings.clone(),
                    runtime.capture_epoch,
                    runtime.store.paused,
                    runtime.last_sequence,
                )
            };
            #[cfg(target_os = "windows")]
            let (sequence, may_capture) = (platform::sequence(), true);
            #[cfg(target_os = "macos")]
            let (sequence, may_capture) = {
                let (sequence, denied) = platform::capture_sample();
                let policy_changed = s
                    .runtime
                    .lock()
                    .unwrap()
                    .update_capture_permission(sequence, denied);
                changed |= policy_changed;
                (sequence, !denied && !policy_changed)
            };
            if may_capture
                && !paused
                && (sequence != last || (cfg!(target_os = "windows") && last == 0))
            {
                #[cfg(target_os = "windows")]
                let source = platform::source();
                #[cfg(target_os = "macos")]
                let source = String::new();
                let reason = platform::ignored(&settings, &source);
                {
                    let mut runtime = s.runtime.lock().unwrap();
                    let blocked = reason == Some("unknown-source");
                    if runtime.capture_blocked != blocked {
                        runtime.capture_blocked = blocked;
                        changed = true;
                    }
                    #[cfg(target_os = "macos")]
                    if reason.is_some()
                        && runtime.capture_epoch == epoch
                        && !s.busy.load(Ordering::SeqCst)
                    {
                        runtime.last_sequence = sequence;
                    }
                }
                if reason.is_none() {
                    let packet = platform::read(&settings);
                    #[cfg(target_os = "macos")]
                    let origin = if matches!(&packet, Ok(Some(_))) {
                        platform::source(sequence)
                    } else {
                        crate::store::SourceApp::default()
                    };
                    #[cfg(target_os = "windows")]
                    let origin = crate::store::SourceApp::from(source.as_str());
                    #[cfg(target_os = "windows")]
                    let capture_still_valid = platform::sequence() == sequence;
                    #[cfg(target_os = "macos")]
                    let capture_still_valid = {
                        let (current, denied) = platform::capture_sample();
                        if denied {
                            changed |= s
                                .runtime
                                .lock()
                                .unwrap()
                                .update_capture_permission(current, true);
                        }
                        !denied && current == sequence
                    };
                    if capture_still_valid {
                        let mut runtime = s.runtime.lock().unwrap();
                        if !runtime.store.paused
                            && runtime.capture_epoch == epoch
                            && !s.busy.load(Ordering::SeqCst)
                            && !s.quitting.load(Ordering::SeqCst)
                        {
                            #[cfg(target_os = "macos")]
                            {
                                // 用户拒绝访问时读取可能为空；同一版本不反复触发系统授权。
                                runtime.last_sequence = sequence;
                            }
                            let captured = match packet {
                                Ok(Some(packet)) => {
                                    runtime.last_sequence = sequence;
                                    record_packet(&mut runtime, packet, origin)
                                }
                                Ok(None) => Ok(false),
                                Err(error) => Err(error),
                            };
                            match captured {
                                Ok(true) => {
                                    runtime.last_sequence = sequence;
                                    runtime.dirty = true;
                                    runtime.error.clear();
                                    changed = true;
                                    dirty_since = Some(current);
                                }
                                Ok(false) => {
                                    runtime.collect();
                                }
                                Err(error) => {
                                    if runtime.error != error {
                                        runtime.error = error;
                                        changed = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if changed {
            broadcast(&app);
        }
    }
}
pub fn run() {
    use tauri::{
        image::Image,
        menu::{Menu, MenuItem},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
        WebviewUrl, WebviewWindowBuilder,
    };
    let smoke = std::env::args().any(|arg| arg == "--smoke");
    let mut builder = tauri::Builder::default();
    if !smoke {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _| {
            if !argv.iter().any(|arg| arg == "--background") {
                #[cfg(target_os = "macos")]
                open_from_launcher(app);
                #[cfg(target_os = "windows")]
                {
                    let app = app.clone();
                    std::thread::spawn(move || show(&app, None));
                }
            }
        }));
    }
    let builder = builder
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, triggered, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    if triggered
                        == &Shortcut::new(Some(PASTE_MODIFIER | Modifiers::ALT), Code::KeyP)
                    {
                        let s = state(app);
                        let target = platform::foreground();
                        #[cfg(target_os = "macos")]
                        if !platform::can_auto_paste() {
                            let app = app.clone();
                            std::thread::spawn(move || {
                                if shelf(&app).is_some_and(|w| !w.is_visible().unwrap_or(false)) {
                                    show(&app, Some(target));
                                }
                                if let Some(w) = shelf(&app) {
                                    let _ = w.emit("notice", "请选择“复制下一项”，再按 ⌘V 粘贴。");
                                }
                            });
                            return;
                        }
                        if s.quitting.load(Ordering::SeqCst)
                            || s.queue_busy.swap(true, Ordering::SeqCst)
                        {
                            return;
                        }
                        if s.busy.swap(true, Ordering::SeqCst) {
                            s.queue_busy.store(false, Ordering::SeqCst);
                            return;
                        }
                        let Some(ticket) = s.operations.issue() else {
                            s.queue_busy.store(false, Ordering::SeqCst);
                            s.busy.store(false, Ordering::SeqCst);
                            return;
                        };
                        let app = app.clone();
                        std::thread::spawn(move || {
                            let _queue = Flag(&s.queue_busy);
                            let _busy = Flag(&s.busy);
                            let _turn = s.operations.wait(ticket);
                            if let Err(error) = next_queue(&app, false, Some(target)) {
                                notice_error(&app, error);
                            }
                        });
                    } else {
                        toggle_shortcut(app.clone());
                    }
                })
                .build(),
        )
        .setup(move |app| {
            #[cfg(target_os = "windows")]
            if app.config().plugins.0.contains_key("updater") {
                app.handle()
                    .plugin(tauri_plugin_updater::Builder::new().build())?;
            }
            #[cfg(target_os = "windows")]
            let directory = if smoke && std::env::var_os("CLIPSHELF_DATA_DIR").is_none() {
                std::env::temp_dir().join(format!("clipshelf-smoke-{}", std::process::id()))
            } else {
                crate::data_dir()
            };
            #[cfg(target_os = "macos")]
            let directory = match std::env::var_os("CLIPSHELF_DATA_DIR") {
                Some(path) => PathBuf::from(path),
                None if smoke => {
                    std::env::temp_dir().join(format!("clipshelf-smoke-{}", std::process::id()))
                }
                None => app.path().app_data_dir()?,
            };
            #[cfg(target_os = "windows")]
            let legacy = std::env::args()
                .collect::<Vec<_>>()
                .windows(2)
                .find(|pair| pair[0] == "--import-legacy")
                .map(|pair| PathBuf::from(&pair[1]))
                .or_else(|| {
                    if std::env::var_os("CLIPSHELF_DATA_DIR").is_none() {
                        std::env::var_os("APPDATA")
                            .map(|base| PathBuf::from(base).join("ClipShelf"))
                    } else {
                        None
                    }
                });
            #[cfg(target_os = "macos")]
            let legacy: Option<PathBuf> = None;
            let mut runtime = Runtime::load(directory.clone(), legacy.as_deref())
                .map_err(std::io::Error::other)?;
            #[cfg(target_os = "windows")]
            if !smoke {
                runtime.store.settings.open_at_login = platform::startup_read();
            }
            #[cfg(target_os = "macos")]
            {
                platform::observe_switches();
                // 后台挂载后只采集新的复制动作，避免启动时读出已有系统剪贴板。
                (runtime.last_sequence, runtime.capture_permission_denied) =
                    platform::capture_sample();
            }
            let desired = runtime.store.settings.shortcut.clone();
            app.manage(Arc::new(AppState::new(runtime, smoke)));
            let window_builder =
                WebviewWindowBuilder::new(app, "shelf", WebviewUrl::App("index.html".into()))
                    .title("ClipShelf")
                    .visible(false)
                    .inner_size(1400.0, 390.0)
                    .resizable(false)
                    .decorations(false)
                    .shadow(cfg!(target_os = "macos"))
                    .always_on_top(true)
                    .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                    .on_navigation(|url| {
                        url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost")
                    });
            // 远程调试仅在隔离 smoke 模式启用，普通启动不开放调试端口。
            #[cfg(target_os = "windows")]
            let window_builder = {
                let mut builder = window_builder
                    .transparent(true)
                    .skip_taskbar(true)
                    .data_directory(directory.join("webview2"));
                if smoke {
                    builder = builder.additional_browser_args(
                        "--remote-debugging-port=9225 --remote-debugging-address=127.0.0.1",
                    );
                }
                builder
            };
            #[cfg(target_os = "macos")]
            let window_builder = window_builder.transparent(true).effects(
                tauri::utils::config::WindowEffectsConfig {
                    // macOS 26+ 使用原生透明液态玻璃；macOS 15 及以下回退到更通透的 HudWindow。
                    effects: vec![
                        tauri::utils::WindowEffect::LiquidGlassClear,
                        tauri::utils::WindowEffect::HudWindow,
                    ],
                    state: Some(tauri::utils::WindowEffectState::Active),
                    radius: Some(22.0),
                    ..Default::default()
                },
            );
            let window = window_builder.build()?;
            #[cfg(target_os = "macos")]
            {
                let handle = app.handle().clone();
                platform::observe_layout(move || {
                    let app = handle.clone();
                    let s = state(&app);
                    let epoch = s.visibility.load(Ordering::SeqCst);
                    // 等待空间切换动画结束，避免读到过渡中的窗口或覆盖新的快捷键唤起。
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(350));
                        if s.visibility.load(Ordering::SeqCst) == epoch
                            && !s.showing.load(Ordering::SeqCst)
                            && !s.hiding.load(Ordering::SeqCst)
                            && shelf(&app).is_some_and(|w| w.is_visible().unwrap_or(false))
                        {
                            fit(&app, 0, None);
                        }
                    });
                });
            }
            let dark = window.theme().ok() == Some(tauri::Theme::Dark);
            let s = state(app.handle());
            s.runtime.lock().unwrap().dark = dark;
            let open = MenuItem::with_id(app, "open", "打开 ClipShelf", true, None::<&str>)?;
            let pause = MenuItem::with_id(app, "pause", "暂停 / 继续记录", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &pause, &quit])?;
            TrayIconBuilder::with_id("main")
                .icon(Image::from_bytes(include_bytes!("../icons/256x256.png"))?)
                .tooltip("ClipShelf")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    let app = app.clone();
                    let id = event.id().as_ref().to_owned();
                    let s = state(&app);
                    let target = (id == "open").then(tray_target).flatten();
                    let ticket = if id == "pause" {
                        let Some(ticket) = s.operations.issue() else {
                            return;
                        };
                        Some(ticket)
                    } else {
                        None
                    };
                    std::thread::spawn(move || {
                        let _turn = ticket.map(|ticket| s.operations.wait(ticket));
                        match id.as_str() {
                            "open" => show(&app, target),
                            "pause" => {
                                let result = dispatch(&app, "mutate", &json!({"action":"pause"}));
                                if let Err(error) = result {
                                    notice_error(&app, error);
                                }
                            }
                            "quit" => app.exit(0),
                            _ => {}
                        }
                    });
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        let app = tray.app_handle().clone();
                        let target = tray_target();
                        std::thread::spawn(move || show(&app, target));
                    }
                })
                .build(app)?;
            if !smoke {
                if app
                    .global_shortcut()
                    .register(Shortcut::from_str(&desired)?)
                    .is_err()
                {
                    s.runtime.lock().unwrap().error = shortcut_unavailable(&desired);
                } else {
                    s.runtime.lock().unwrap().shortcut = desired;
                }
                let stack = app
                    .global_shortcut()
                    .register(Shortcut::new(
                        Some(PASTE_MODIFIER | Modifiers::ALT),
                        Code::KeyP,
                    ))
                    .is_ok();
                s.runtime.lock().unwrap().stack_shortcut = stack;
                let (tx, rx) = std::sync::mpsc::channel();
                #[cfg(target_os = "windows")]
                {
                    s.runtime.lock().unwrap().events = platform::listen(tx);
                }
                #[cfg(target_os = "macos")]
                let _ = tx;
                let handle = app.handle().clone();
                std::thread::spawn(move || monitor(handle, rx));
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            let app = window.app_handle();
            let s = state(app);
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let app = app.clone();
                    std::thread::spawn(move || hide(&app, false));
                }
                #[cfg(target_os = "macos")]
                WindowEvent::Focused(true) if !s.showing.load(Ordering::SeqCst) => {
                    // 固定面板直接点回时，只接受刚刚失去激活的外部应用。
                    if let Some(pid) = platform::recent_target() {
                        let _ =
                            s.target
                                .compare_exchange(0, pid, Ordering::SeqCst, Ordering::SeqCst);
                    }
                }
                WindowEvent::Focused(false)
                    if !s.modal.load(Ordering::SeqCst)
                        && !s.busy.load(Ordering::SeqCst)
                        && !s.showing.load(Ordering::SeqCst) =>
                {
                    #[cfg(target_os = "macos")]
                    s.target.store(0, Ordering::SeqCst);
                    let epoch = s.visibility.load(Ordering::SeqCst);
                    let app = app.clone();
                    std::thread::spawn(move || {
                        let hide_on_blur = s.runtime.lock().unwrap().store.settings.hide_on_blur;
                        if hide_on_blur
                            && s.visibility.load(Ordering::SeqCst) == epoch
                            && !s.showing.load(Ordering::SeqCst)
                            && shelf(&app).is_some_and(|w| !w.is_focused().unwrap_or(false))
                        {
                            hide(&app, false);
                        }
                    });
                }
                WindowEvent::ThemeChanged(theme) => {
                    let dark = *theme == tauri::Theme::Dark;
                    let app = app.clone();
                    std::thread::spawn(move || {
                        state(&app).runtime.lock().unwrap().dark = dark;
                        broadcast(&app);
                    });
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![clips]);
    let built = builder.build(tauri::generate_context!());
    #[cfg(target_os = "macos")]
    let built = built.map(|mut app| {
        // Tao 在调用 setup 前已应用启动策略，必须在事件循环启动前设为菜单栏应用。
        app.set_activation_policy(tauri::ActivationPolicy::Accessory);
        app
    });
    match built {
        Ok(app) => app.run(|app, event| {
            #[cfg(target_os = "macos")]
            if matches!(event, RunEvent::Reopen { .. }) {
                open_from_launcher(app);
            }
            if let RunEvent::ExitRequested {
                api, code: _code, ..
            } = event
            {
                let s = state(app);
                if s.flushed.load(Ordering::SeqCst) {
                    return;
                }
                api.prevent_exit();
                if s.quitting.swap(true, Ordering::SeqCst) {
                    return;
                }
                let app = app.clone();
                let final_ticket = s.operations.seal();
                std::thread::spawn(move || {
                    let _turn = s.operations.wait(final_ticket);
                    while s.busy.load(Ordering::SeqCst) || s.queue_busy.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    let mut runtime = s.runtime.lock().unwrap();
                    if let Err(error) = runtime.save() {
                        let message = format!("历史暂未保存，已保留上次成功保存的历史。{error}");
                        #[cfg(target_os = "windows")]
                        error_dialog(&message);
                        #[cfg(target_os = "macos")]
                        {
                            drop(runtime);
                            s.flushed.store(true, Ordering::SeqCst);
                            let handle = app.clone();
                            if app
                                .run_on_main_thread(move || {
                                    error_dialog(&message);
                                    handle.exit(0);
                                })
                                .is_err()
                            {
                                app.exit(0);
                            }
                            return;
                        }
                    } else {
                        runtime.undo = None;
                        runtime.collect();
                    }
                    s.flushed.store(true, Ordering::SeqCst);
                    drop(runtime);
                    #[cfg(target_os = "macos")]
                    if _code == Some(RELOAD_PASTE_ACCESS) {
                        app.request_restart();
                        return;
                    }
                    app.exit(0);
                });
            }
        }),
        Err(error) => error_dialog(&format!("ClipShelf 启动失败，原文件未覆盖。{error}")),
    }
}
