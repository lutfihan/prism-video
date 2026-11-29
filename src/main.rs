#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ffmpeg;
mod icon;
mod media_server;
mod windows_integration;

use ffmpeg::{ConvertJobItem, ConvertSettings, SystemInfo};
use media_server::MediaServer;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tao::dpi::{LogicalSize, Size};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Icon, WindowBuilder};
use wry::http::{header::CONTENT_TYPE, Response};
use wry::{DragDropEvent, WebContext, WebViewBuilder};

const INDEX_HTML: &str = include_str!("../ui/index.html");
const STYLES_CSS: &str = include_str!("../ui/styles.css");
const APP_JS: &str = include_str!("../ui/app.js");

#[derive(Debug)]
enum UserEvent {
    JsEvent(String),
    IpcMessage(String),
}

#[derive(Debug, Deserialize)]
struct IpcCommand {
    cmd: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    enable: Option<bool>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    items: Vec<ConvertJobItem>,
    #[serde(default)]
    settings: Option<ConvertSettings>,
}

struct SharedState {
    sys: Mutex<Option<SystemInfo>>,
    media: MediaServer,
    cancel_flag: Arc<AtomicBool>,
    next_id: AtomicU64,
    initial_files: Mutex<Vec<PathBuf>>,
}

fn emit_json(proxy: &EventLoopProxy<UserEvent>, value: Value) {
    let serialized = serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_string());
    let _ = proxy.send_event(UserEvent::JsEvent(serialized));
}

fn is_probably_video(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_lowercase().as_str(),
        "mp4"
            | "mkv"
            | "mov"
            | "avi"
            | "webm"
            | "m4v"
            | "ts"
            | "mts"
            | "m2ts"
            | "flv"
            | "wmv"
            | "mpg"
            | "mpeg"
            | "3gp"
            | "ogv"
            | "vob"
    )
}

fn collect_video_files_from_dir(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 3 || out.len() >= 500 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    children.sort();

    for path in children {
        if out.len() >= 500 {
            break;
        }
        if path.is_file() && is_probably_video(&path) {
            out.push(path);
        } else if path.is_dir() {
            collect_video_files_from_dir(&path, depth + 1, out);
        }
    }
}

/// Expands a mixed list of dropped/picked files and directories into concrete file paths.
fn expand_input_paths(inputs: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for p in inputs {
        if p.is_file() {
            files.push(p);
        } else if p.is_dir() {
            collect_video_files_from_dir(&p, 0, &mut files);
        }
    }
    files
}

fn spawn_probe_files(
    raw_paths: Vec<PathBuf>,
    state: Arc<SharedState>,
    proxy: EventLoopProxy<UserEvent>,
) {
    let valid_paths = expand_input_paths(raw_paths);
    if valid_paths.is_empty() {
        emit_json(
            &proxy,
            json!({
                "type": "file_error",
                "name": "Klasör",
                "error": "Desteklenen video dosyası bulunamadı."
            }),
        );
        return;
    }

    std::thread::spawn(move || {
        // Ensure system info is ready before probing
        let sys = loop {
            if let Some(s) = state.sys.lock().unwrap().clone() {
                break s;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        };

        let total = valid_paths.len();
        emit_json(&proxy, json!({ "type": "files_probing", "count": total }));

        // Probe up to 4 videos in parallel so multi-video imports feel instant
        let worker_count = total.min(4).max(1);
        let queue = Arc::new(Mutex::new(VecDeque::from(valid_paths)));
        let mut handles = Vec::with_capacity(worker_count);

        for _ in 0..worker_count {
            let q = Arc::clone(&queue);
            let st = Arc::clone(&state);
            let px = proxy.clone();
            let sys_c = sys.clone();

            handles.push(std::thread::spawn(move || loop {
                let next_path = { q.lock().unwrap().pop_front() };
                let Some(path) = next_path else { break };

                let id_num = st.next_id.fetch_add(1, Ordering::Relaxed);
                let id = format!("v{id_num}");
                let fname = path
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Dosya".to_string());

                match ffmpeg::probe_video(&sys_c, &path, id.clone()) {
                    Ok(mut item) => {
                        item.media_url = st.media.register(&id, path);
                        emit_json(&px, json!({ "type": "file_added", "item": item }));
                    }
                    Err(err) => {
                        if is_probably_video(&path) || total == 1 {
                            emit_json(
                                &px,
                                json!({ "type": "file_error", "name": fname, "error": err }),
                            );
                        }
                    }
                }
            }));
        }

        for h in handles {
            let _ = h.join();
        }

        emit_json(&proxy, json!({ "type": "files_probing", "count": 0 }));
    });
}

fn spawn_conversion(
    items: Vec<ConvertJobItem>,
    settings: ConvertSettings,
    state: Arc<SharedState>,
    proxy: EventLoopProxy<UserEvent>,
) {
    state.cancel_flag.store(false, Ordering::Relaxed);
    let cancel_flag = Arc::clone(&state.cancel_flag);

    std::thread::spawn(move || {
        let sys = match state.sys.lock().unwrap().clone() {
            Some(s) => s,
            None => {
                let s = ffmpeg::detect_system();
                *state.sys.lock().unwrap() = Some(s.clone());
                s
            }
        };

        let batch_start = Instant::now();
        let mut work_items = Vec::new();
        let mut skipped = 0_u32;

        // Smart Skip Filter: bypass videos already at or below target resolution
        for item in items {
            if ffmpeg::should_skip_item(&item, &settings) {
                skipped += 1;
                emit_json(
                    &proxy,
                    json!({
                        "type": "convert_item_skipped",
                        "item_id": item.id
                    }),
                );
            } else {
                work_items.push(item);
            }
        }

        let batch_total = work_items.len();
        let completed = Arc::new(AtomicU32::new(0));
        let failed = Arc::new(AtomicU32::new(0));

        if batch_total > 0 {
            let requested_workers = settings.parallel_jobs.clamp(1, 3);
            let is_cpu_mode = settings.encoder == "cpu"
                || (settings.encoder == "auto" && sys.best_encoder == "cpu");
            // CPU encoding already saturates all cores; GPU (multi-NVENC / QSV / AMF) scales across parallel workers
            let worker_count = if is_cpu_mode {
                1
            } else {
                requested_workers.min(batch_total).max(1)
            };

            let indexed: VecDeque<(usize, ConvertJobItem)> =
                work_items.into_iter().enumerate().collect();
            let queue = Arc::new(Mutex::new(indexed));
            let settings_arc = Arc::new(settings);
            let sys_arc = Arc::new(sys);
            let mut handles = Vec::with_capacity(worker_count);

            for _ in 0..worker_count {
                let q = Arc::clone(&queue);
                let st = Arc::clone(&state);
                let px = proxy.clone();
                let cf = Arc::clone(&cancel_flag);
                let cfg = Arc::clone(&settings_arc);
                let sys_c = Arc::clone(&sys_arc);
                let comp = Arc::clone(&completed);
                let fail = Arc::clone(&failed);

                handles.push(std::thread::spawn(move || loop {
                    if cf.load(Ordering::Relaxed) {
                        break;
                    }
                    let next = { q.lock().unwrap().pop_front() };
                    let Some((idx, item)) = next else { break };

                    let item_id = item.id.clone();
                    let p_start = px.clone();
                    let p_prog = px.clone();
                    let batch_index = idx + 1;

                    let res = ffmpeg::convert_video(
                        &sys_c,
                        &item,
                        &cfg,
                        &cf,
                        move |enc_label, tw, th, out_path| {
                            emit_json(
                                &p_start,
                                json!({
                                    "type": "convert_started",
                                    "item_id": item_id,
                                    "batch_index": batch_index,
                                    "batch_total": batch_total,
                                    "workers": worker_count,
                                    "encoder_label": enc_label,
                                    "target_w": tw,
                                    "target_h": th,
                                    "output_path": out_path.to_string_lossy()
                                }),
                            );
                        },
                        move |prog| {
                            emit_json(
                                &p_prog,
                                json!({
                                    "type": "convert_progress",
                                    "item_id": prog.item_id,
                                    "percent": prog.percent,
                                    "speed": prog.speed,
                                    "fps": prog.fps,
                                    "eta_sec": prog.eta_sec,
                                    "out_size_bytes": prog.out_size_bytes,
                                    "out_time_sec": prog.out_time_sec
                                }),
                            );
                        },
                    );

                    match res {
                        Ok(done) => {
                            comp.fetch_add(1, Ordering::Relaxed);
                            let cache_bust = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis())
                                .unwrap_or(0);
                            let out_url = if done.replaced {
                                let base = st.media.register(&item.id, done.output_path.clone());
                                format!("{base}?v={cache_bust}")
                            } else {
                                let out_key = format!("{}_out", item.id);
                                let base = st.media.register(&out_key, done.output_path.clone());
                                format!("{base}?v={cache_bust}")
                            };
                            emit_json(
                                &px,
                                json!({
                                    "type": "convert_item_done",
                                    "item_id": item.id,
                                    "output_path": done.output_path.to_string_lossy(),
                                    "output_media_url": out_url,
                                    "output_size_bytes": done.output_size_bytes,
                                    "elapsed_sec": done.elapsed_sec,
                                    "encoder_used": done.encoder_label,
                                    "replaced": done.replaced,
                                    "target_w": done.target_w,
                                    "target_h": done.target_h
                                }),
                            );
                        }
                        Err(err) => {
                            if cf.load(Ordering::Relaxed) {
                                break;
                            }
                            fail.fetch_add(1, Ordering::Relaxed);
                            emit_json(
                                &px,
                                json!({
                                    "type": "convert_item_error",
                                    "item_id": item.id,
                                    "error": err
                                }),
                            );
                        }
                    }
                }));
            }

            for h in handles {
                let _ = h.join();
            }
        }

        let cancelled = cancel_flag.load(Ordering::Relaxed);
        emit_json(
            &proxy,
            json!({
                "type": "convert_all_done",
                "completed": completed.load(Ordering::Relaxed),
                "failed": failed.load(Ordering::Relaxed),
                "skipped": skipped,
                "cancelled": cancelled,
                "total_elapsed_sec": batch_start.elapsed().as_secs_f64()
            }),
        );
    });
}

#[cfg(windows)]
fn normalize_win_path(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = resolved.to_string_lossy();
    s.strip_prefix(r"\\?\")
        .unwrap_or(&s)
        .replace('/', "\\")
}

#[cfg(windows)]
fn reveal_in_explorer(path: &Path) -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;

    let clean = normalize_win_path(path);

    #[link(name = "shell32")]
    extern "system" {
        fn ILCreateFromPathW(psz_path: *const u16) -> *mut std::ffi::c_void;
        fn ILFree(pidl: *mut std::ffi::c_void);
        fn SHOpenFolderAndSelectItems(
            pidl_folder: *const std::ffi::c_void,
            cidl: u32,
            apidl: *const *const std::ffi::c_void,
            dw_flags: u32,
        ) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(pv_reserved: *mut std::ffi::c_void, dw_coinit: u32) -> i32;
        fn CoUninitialize();
    }

    let wide: Vec<u16> = OsStr::new(&clean)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut ok = false;
    unsafe {
        let hr_com = CoInitializeEx(std::ptr::null_mut(), 0x2); // COINIT_APARTMENTTHREADED
        let pidl = ILCreateFromPathW(wide.as_ptr());
        if !pidl.is_null() {
            // cidl = 0 with a file PIDL opens its parent folder and highlights the exact file!
            let hr = SHOpenFolderAndSelectItems(pidl, 0, std::ptr::null(), 0);
            ILFree(pidl);
            if hr >= 0 {
                ok = true;
            }
        }
        if hr_com == 0 || hr_com == 1 {
            CoUninitialize();
        }
    }

    if !ok {
        // Safe fallback: quote ONLY around the path, NEVER around /select,
        ok = std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{clean}\""))
            .spawn()
            .is_ok();
    }
    ok
}

#[cfg(windows)]
fn open_with_default_app(path: &Path) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    let clean = normalize_win_path(path);

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut std::ffi::c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    let op: Vec<u16> = OsStr::new("open").encode_wide().chain(std::iter::once(0)).collect();
    let file: Vec<u16> = OsStr::new(&clean).encode_wide().chain(std::iter::once(0)).collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1, // SW_SHOWNORMAL
        );
    }
}

#[cfg(windows)]
fn apply_windows11_polish(window: &tao::window::Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };

    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    let pref = DWMWCP_ROUND as u32;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &pref as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

fn main() {
    let cli_files: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();

    let state = Arc::new(SharedState {
        sys: Mutex::new(None),
        media: MediaServer::start(),
        cancel_flag: Arc::new(AtomicBool::new(false)),
        next_id: AtomicU64::new(1),
        initial_files: Mutex::new(cli_files),
    });

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Start hardware/FFmpeg probe immediately in background while window creates
    {
        let st = Arc::clone(&state);
        let px = proxy.clone();
        std::thread::spawn(move || {
            let sys = ffmpeg::detect_system();
            *st.sys.lock().unwrap() = Some(sys.clone());
            emit_json(
                &px,
                json!({
                    "type": "system_info",
                    "has_ffmpeg": sys.has_ffmpeg,
                    "gpu_name": sys.gpu_name,
                    "encoders": sys.encoders,
                    "best_encoder": sys.best_encoder
                }),
            );
        });
    }

    let (icon_rgba, icon_w, icon_h) = icon::build_app_icon_rgba();
    let app_icon = Icon::from_rgba(icon_rgba, icon_w, icon_h).ok();

    let window = WindowBuilder::new()
        .with_title("Prism — Hızlı Video Dönüştürücü")
        .with_inner_size(Size::Logical(LogicalSize::new(1110.0, 778.0)))
        .with_min_inner_size(Size::Logical(LogicalSize::new(900.0, 620.0)))
        .with_decorations(false)
        .with_resizable(true)
        .with_window_icon(app_icon)
        .build(&event_loop)
        .expect("Pencere oluşturulamadı");

    #[cfg(windows)]
    apply_windows11_polish(&window);

    let full_html = Arc::new(
        INDEX_HTML
            .replace("/*__INLINE_CSS__*/", STYLES_CSS)
            .replace("/*__INLINE_JS__*/", APP_JS),
    );

    let ipc_proxy = proxy.clone();
    let dnd_proxy = proxy.clone();
    let dnd_state = Arc::clone(&state);
    let html_for_proto = Arc::clone(&full_html);

    let webview_data_dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Prism")
        .join("WebView2");
    let _ = std::fs::create_dir_all(&webview_data_dir);
    let mut web_context = WebContext::new(Some(webview_data_dir));

    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_custom_protocol("prism".into(), move |_webview_id, _request| {
            Response::builder()
                .header(CONTENT_TYPE, "text/html; charset=utf-8")
                .body(html_for_proto.as_bytes().to_vec().into())
                .unwrap()
        })
        .with_url("http://prism.localhost/")
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(UserEvent::IpcMessage(req.body().to_string()));
        })
        .with_drag_drop_handler(move |ev| match ev {
            DragDropEvent::Enter { .. } => {
                emit_json(&dnd_proxy, json!({ "type": "drag_hover", "active": true }));
                true
            }
            DragDropEvent::Over { .. } => true,
            DragDropEvent::Leave => {
                emit_json(&dnd_proxy, json!({ "type": "drag_hover", "active": false }));
                true
            }
            DragDropEvent::Drop { paths, .. } => {
                emit_json(&dnd_proxy, json!({ "type": "drag_hover", "active": false }));
                spawn_probe_files(paths, Arc::clone(&dnd_state), dnd_proxy.clone());
                true
            }
            _ => false,
        })
        .with_devtools(cfg!(debug_assertions))
        .build(&window)
        .expect("WebView2 oluşturulamadı");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                state.cancel_flag.store(true, Ordering::Relaxed);
                *control_flow = ControlFlow::Exit;
            }

            Event::UserEvent(UserEvent::JsEvent(payload)) => {
                let script = format!("window.__PRISM_EVENT__ && window.__PRISM_EVENT__({payload});");
                let _ = webview.evaluate_script(&script);
            }

            Event::UserEvent(UserEvent::IpcMessage(body)) => {
                let Ok(cmd) = serde_json::from_str::<IpcCommand>(&body) else {
                    return;
                };

                match cmd.cmd.as_str() {
                    "init" => {
                        if let Some(sys) = state.sys.lock().unwrap().clone() {
                            emit_json(
                                &proxy,
                                json!({
                                    "type": "system_info",
                                    "has_ffmpeg": sys.has_ffmpeg,
                                    "gpu_name": sys.gpu_name,
                                    "encoders": sys.encoders,
                                    "best_encoder": sys.best_encoder
                                }),
                            );
                        }
                        let initial = {
                            let mut g = state.initial_files.lock().unwrap();
                            std::mem::take(&mut *g)
                        };
                        if !initial.is_empty() {
                            spawn_probe_files(initial, Arc::clone(&state), proxy.clone());
                        }
                        let px_int = proxy.clone();
                        std::thread::spawn(move || {
                            let status = windows_integration::check_status();
                            emit_json(
                                &px_int,
                                json!({
                                    "type": "integration_status",
                                    "has_desktop_shortcut": status.has_desktop_shortcut,
                                    "has_context_menu": status.has_context_menu,
                                    "exe_path": status.exe_path
                                }),
                            );
                        });
                    }

                    "toggle_desktop_shortcut" => {
                        let enable = cmd.enable.unwrap_or(true);
                        let px = proxy.clone();
                        std::thread::spawn(move || {
                            #[cfg(windows)]
                            let res = if enable {
                                windows_integration::create_desktop_shortcut().map(|_| ())
                            } else {
                                windows_integration::remove_desktop_shortcut()
                            };
                            #[cfg(not(windows))]
                            let res: Result<(), String> = Err("Windows only".into());

                            let status = windows_integration::check_status();
                            emit_json(
                                &px,
                                json!({
                                    "type": "integration_status",
                                    "has_desktop_shortcut": status.has_desktop_shortcut,
                                    "has_context_menu": status.has_context_menu,
                                    "exe_path": status.exe_path,
                                    "action": "desktop_shortcut",
                                    "ok": res.is_ok(),
                                    "error": res.err()
                                }),
                            );
                        });
                    }

                    "toggle_context_menu" => {
                        let enable = cmd.enable.unwrap_or(true);
                        let label = cmd
                            .label
                            .unwrap_or_else(|| "Prism ile Dönüştür".to_string());
                        let px = proxy.clone();
                        std::thread::spawn(move || {
                            #[cfg(windows)]
                            let res = if enable {
                                windows_integration::install_context_menu(&label)
                            } else {
                                windows_integration::remove_context_menu()
                            };
                            #[cfg(not(windows))]
                            let res: Result<(), String> = Err("Windows only".into());

                            let status = windows_integration::check_status();
                            emit_json(
                                &px,
                                json!({
                                    "type": "integration_status",
                                    "has_desktop_shortcut": status.has_desktop_shortcut,
                                    "has_context_menu": status.has_context_menu,
                                    "exe_path": status.exe_path,
                                    "action": "context_menu",
                                    "ok": res.is_ok(),
                                    "error": res.err()
                                }),
                            );
                        });
                    }

                    "install_ffmpeg" => {
                        let st = Arc::clone(&state);
                        let px = proxy.clone();
                        std::thread::spawn(move || {
                            emit_json(&px, json!({ "type": "ffmpeg_install_state", "installing": true }));
                            #[cfg(windows)]
                            let res = windows_integration::install_ffmpeg_via_winget();
                            #[cfg(not(windows))]
                            let res: Result<(), String> = Err("Windows only".into());

                            let sys = ffmpeg::detect_system();
                            *st.sys.lock().unwrap() = Some(sys.clone());
                            emit_json(
                                &px,
                                json!({
                                    "type": "system_info",
                                    "has_ffmpeg": sys.has_ffmpeg,
                                    "gpu_name": sys.gpu_name,
                                    "encoders": sys.encoders,
                                    "best_encoder": sys.best_encoder
                                }),
                            );
                            emit_json(
                                &px,
                                json!({
                                    "type": "ffmpeg_install_state",
                                    "installing": false,
                                    "ok": res.is_ok() && sys.has_ffmpeg,
                                    "error": res.err()
                                }),
                            );
                        });
                    }

                    "win_drag" => {
                        let _ = window.drag_window();
                    }

                    "win_minimize" => {
                        window.set_minimized(true);
                    }

                    "win_toggle_maximize" => {
                        window.set_maximized(!window.is_maximized());
                    }

                    "win_close" => {
                        state.cancel_flag.store(true, Ordering::Relaxed);
                        *control_flow = ControlFlow::Exit;
                    }

                    "pick_files" => {
                        let st = Arc::clone(&state);
                        let px = proxy.clone();
                        std::thread::spawn(move || {
                            let picked = rfd::FileDialog::new()
                                .set_title("Videoları Seçin (Ctrl/Shift ile birden çok seçebilirsiniz)")
                                .add_filter(
                                    "Video Dosyaları",
                                    &[
                                        "mp4", "mkv", "mov", "avi", "webm", "m4v", "ts", "mts",
                                        "m2ts", "flv", "wmv", "mpg", "mpeg",
                                    ],
                                )
                                .add_filter("Tüm Dosyalar", &["*"])
                                .pick_files();
                            if let Some(files) = picked {
                                spawn_probe_files(files, st, px);
                            }
                        });
                    }

                    "pick_folder" => {
                        let st = Arc::clone(&state);
                        let px = proxy.clone();
                        std::thread::spawn(move || {
                            if let Some(folder) = rfd::FileDialog::new()
                                .set_title("Videoların Bulunduğu Klasörü Seçin")
                                .pick_folder()
                            {
                                spawn_probe_files(vec![folder], st, px);
                            }
                        });
                    }

                    "remove_item" => {
                        if let Some(id) = cmd.id {
                            state.media.unregister_prefix(&id);
                        }
                    }

                    "clear_queue" => {
                        state.media.clear();
                    }

                    "pick_output_dir" => {
                        let px = proxy.clone();
                        std::thread::spawn(move || {
                            if let Some(folder) = rfd::FileDialog::new()
                                .set_title("Çıktı Klasörünü Seçin")
                                .pick_folder()
                            {
                                emit_json(
                                    &px,
                                    json!({
                                        "type": "output_dir_changed",
                                        "dir": folder.to_string_lossy()
                                    }),
                                );
                            }
                        });
                    }

                    "reset_output_dir" => {
                        emit_json(&proxy, json!({ "type": "output_dir_changed", "dir": null }));
                    }

                    "start_convert" => {
                        if let Some(settings) = cmd.settings {
                            spawn_conversion(cmd.items, settings, Arc::clone(&state), proxy.clone());
                        }
                    }

                    "cancel_convert" => {
                        state.cancel_flag.store(true, Ordering::Relaxed);
                    }

                    "reveal_file" => {
                        if let Some(p) = cmd.path {
                            let target = PathBuf::from(p);
                            let px = proxy.clone();
                            std::thread::spawn(move || {
                                if !target.exists() {
                                    emit_json(
                                        &px,
                                        json!({
                                            "type": "file_error",
                                            "name": "Klasör",
                                            "error": "Dönüştürülen dosya konumunda bulunamadı."
                                        }),
                                    );
                                    return;
                                }
                                #[cfg(windows)]
                                {
                                    reveal_in_explorer(&target);
                                }
                            });
                        }
                    }

                    "open_file" => {
                        if let Some(p) = cmd.path {
                            let target = PathBuf::from(p);
                            std::thread::spawn(move || {
                                #[cfg(windows)]
                                {
                                    open_with_default_app(&target);
                                }
                            });
                        }
                    }

                    _ => {}
                }
            }

            _ => {}
        }
    });
}

#[cfg(all(test, windows))]
mod win_shell_tests {
    use super::*;

    #[test]
    fn test_normalize_path_with_spaces_and_turkish() {
        let dir = std::env::temp_dir().join("Prism Test Klasörü");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("Desktop 2026.11.20 - 21.22.51.02.DVR_1080p.mp4");
        std::fs::write(&file, b"ok").unwrap();

        let norm = normalize_win_path(&file);
        assert!(!norm.starts_with(r"\\?\"), "Should strip UNC prefix: {norm}");
        assert!(!norm.contains('/'), "Should use backslashes: {norm}");
        assert!(norm.ends_with(r"Prism Test Klasörü\Desktop 2026.11.20 - 21.22.51.02.DVR_1080p.mp4"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
