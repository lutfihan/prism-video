use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfo {
    pub has_ffmpeg: bool,
    pub ffmpeg_path: String,
    pub ffprobe_path: String,
    pub gpu_name: Option<String>,
    pub encoders: Vec<String>,
    pub best_encoder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoItem {
    pub id: String,
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub duration_sec: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub video_codec: String,
    pub audio_codec: String,
    pub bitrate: u64,
    pub res_label: String,
    pub thumbnail_data_url: Option<String>,
    #[serde(default)]
    pub media_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertJobItem {
    pub id: String,
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub duration_sec: f64,
    pub audio_codec: String,
    pub video_codec: String,
    #[serde(default)]
    pub trim_start: Option<f64>,
    #[serde(default)]
    pub trim_end: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertSettings {
    pub resolution: String,
    pub custom_width: Option<u32>,
    pub custom_height: Option<u32>,
    pub speed: String,   // "turbo" | "balanced" | "quality"
    pub format: String,  // "mp4" | "mkv" | "mov"
    pub codec: String,   // "h264" | "hevc" | "av1"
    pub fps: String,     // "original" | "60" | "30" | "24"
    pub encoder: String, // "auto" | "nvenc" | "qsv" | "amf" | "cpu"
    pub output_dir: Option<String>,
    #[serde(default = "default_output_mode")]
    pub output_mode: String, // "copy" | "replace"
    #[serde(default)]
    pub target_size_mb: Option<f64>,
    #[serde(default)]
    pub mute_audio: bool,
    #[serde(default)]
    pub skip_lower_or_equal: bool,
    #[serde(default = "default_parallel_jobs")]
    pub parallel_jobs: usize,
}

fn default_parallel_jobs() -> usize {
    1
}

fn default_output_mode() -> String {
    "copy".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgressUpdate {
    pub item_id: String,
    pub percent: f64,
    pub speed: f64,
    pub fps: f64,
    pub eta_sec: Option<f64>,
    pub out_size_bytes: u64,
    pub out_time_sec: f64,
}

#[derive(Debug, Clone)]
pub struct ConvertResult {
    pub output_path: PathBuf,
    pub output_size_bytes: u64,
    pub elapsed_sec: f64,
    pub encoder_label: String,
    pub replaced: bool,
    pub target_w: u32,
    pub target_h: u32,
}

pub fn cmd_hidden(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Locates ffmpeg or ffprobe in local app dir, PATH, or WinGet Gyan.FFmpeg package dir
pub fn find_binary(name: &str) -> Option<String> {
    let exe_name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };

    // 1. Check alongside our own executable
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(&exe_name);
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
    }

    // 2. Check PATH by probing -version
    if let Ok(out) = cmd_hidden(name).arg("-version").output() {
        if out.status.success() {
            return Some(name.to_string());
        }
    }

    // 3. Check standard Windows WinGet Gyan.FFmpeg directory
    #[cfg(windows)]
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let winget_pkgs = PathBuf::from(local_app)
            .join("Microsoft")
            .join("WinGet")
            .join("Packages");
        if let Ok(entries) = std::fs::read_dir(&winget_pkgs) {
            for entry in entries.flatten() {
                let fname = entry.file_name().to_string_lossy().to_lowercase();
                if fname.contains("ffmpeg") {
                    if let Ok(subs) = std::fs::read_dir(entry.path()) {
                        for sub in subs.flatten() {
                            let bin_path = sub.path().join("bin").join(&exe_name);
                            if bin_path.is_file() {
                                return Some(bin_path.to_string_lossy().into_owned());
                            }
                        }
                    }
                    let direct_bin = entry.path().join("bin").join(&exe_name);
                    if direct_bin.is_file() {
                        return Some(direct_bin.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }

    None
}

fn query_gpu_name() -> Option<String> {
    // 1. Fastest: NVIDIA GPU via nvidia-smi
    if let Ok(out) = cmd_hidden("nvidia-smi")
        .args(["--query-gpu=name", "--format=csv,noheader"])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(line) = text.lines().next().map(str::trim).filter(|s| !s.is_empty()) {
                return Some(line.to_string());
            }
        }
    }

    // 2. Universal Windows fallback for AMD Radeon / Intel Arc / Intel UHD GPUs
    #[cfg(windows)]
    if let Ok(out) = cmd_hidden("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "(Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name) -join \"`n\"",
        ])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let names: Vec<&str> = text.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
            // Prefer discrete AMD/Intel Arc/NVIDIA over basic display adapter
            if let Some(best) = names
                .iter()
                .find(|n| {
                    let l = n.to_lowercase();
                    l.contains("nvidia") || l.contains("radeon") || l.contains("arc")
                })
                .or_else(|| names.first())
            {
                return Some((*best).to_string());
            }
        }
    }

    None
}

fn test_hw_encoder(ffmpeg: &str, encoder_name: &str) -> bool {
    let status = cmd_hidden(ffmpeg)
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=256x256:d=0.05",
            "-frames:v",
            "1",
            "-c:v",
            encoder_name,
            "-f",
            "null",
            "-",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    matches!(status, Ok(s) if s.success())
}

pub fn detect_system() -> SystemInfo {
    let ffmpeg_path = find_binary("ffmpeg");
    let ffprobe_path = find_binary("ffprobe");

    let (Some(ffmpeg), Some(ffprobe)) = (ffmpeg_path, ffprobe_path) else {
        return SystemInfo {
            has_ffmpeg: false,
            ffmpeg_path: String::new(),
            ffprobe_path: String::new(),
            gpu_name: None,
            encoders: vec!["cpu".to_string()],
            best_encoder: "cpu".to_string(),
        };
    };

    // Read ffmpeg compiled encoder list quickly
    let enc_list = cmd_hidden(&ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let has_nvenc_support = enc_list.contains("h264_nvenc");
    let has_qsv_support = enc_list.contains("h264_qsv");
    let has_amf_support = enc_list.contains("h264_amf");

    // Probe hardware encoders & GPU name in parallel threads for instant startup
    let gpu_handle = std::thread::spawn(query_gpu_name);

    let ff1 = ffmpeg.clone();
    let nvenc_handle = std::thread::spawn(move || has_nvenc_support && test_hw_encoder(&ff1, "h264_nvenc"));

    let ff2 = ffmpeg.clone();
    let qsv_handle = std::thread::spawn(move || has_qsv_support && test_hw_encoder(&ff2, "h264_qsv"));

    let ff3 = ffmpeg.clone();
    let amf_handle = std::thread::spawn(move || has_amf_support && test_hw_encoder(&ff3, "h264_amf"));

    let gpu_name = gpu_handle.join().ok().flatten();
    let nvenc_ok = nvenc_handle.join().unwrap_or(false);
    let qsv_ok = qsv_handle.join().unwrap_or(false);
    let amf_ok = amf_handle.join().unwrap_or(false);

    let mut encoders = Vec::new();
    if nvenc_ok {
        encoders.push("nvenc".to_string());
    }
    if qsv_ok {
        encoders.push("qsv".to_string());
    }
    if amf_ok {
        encoders.push("amf".to_string());
    }
    encoders.push("cpu".to_string());

    let best_encoder = encoders
        .first()
        .cloned()
        .unwrap_or_else(|| "cpu".to_string());

    SystemInfo {
        has_ffmpeg: true,
        ffmpeg_path: ffmpeg,
        ffprobe_path: ffprobe,
        gpu_name,
        encoders,
        best_encoder,
    }
}

pub fn resolution_label(w: u32, h: u32) -> String {
    let short = w.min(h);
    let long = w.max(h);
    if short >= 2160 || long >= 3840 {
        "4K UHD".to_string()
    } else if short >= 1440 || long >= 2560 {
        "2K QHD".to_string()
    } else if short >= 1080 || long >= 1920 {
        "1080p HD".to_string()
    } else if short >= 720 || long >= 1280 {
        "720p HD".to_string()
    } else if short >= 480 {
        "480p SD".to_string()
    } else {
        format!("{short}p")
    }
}

fn parse_fps(val: Option<&str>) -> f64 {
    let Some(s) = val else { return 0.0 };
    if let Some((a, b)) = s.split_once('/') {
        let num: f64 = a.parse().unwrap_or(0.0);
        let den: f64 = b.parse().unwrap_or(1.0);
        if den > 0.0 { num / den } else { 0.0 }
    } else {
        s.parse().unwrap_or(0.0)
    }
}

fn extract_thumbnail(ffmpeg: &str, path: &Path, duration_sec: f64) -> Option<String> {
    let seek = if duration_sec > 2.5 {
        (duration_sec * 0.12).min(15.0)
    } else {
        0.0
    };

    let run = |seek_val: f64| -> Option<Vec<u8>> {
        let mut cmd = cmd_hidden(ffmpeg);
        cmd.args(["-hide_banner", "-loglevel", "error"]);
        if seek_val > 0.05 {
            cmd.args(["-ss", &format!("{seek_val:.2}")]);
        }
        cmd.arg("-i")
            .arg(path)
            .args([
                "-frames:v",
                "1",
                "-vf",
                "scale=640:-2:flags=fast_bilinear",
                "-f",
                "image2pipe",
                "-vcodec",
                "mjpeg",
                "-q:v",
                "5",
                "pipe:1",
            ]);
        let out = cmd.output().ok()?;
        if out.status.success() && !out.stdout.is_empty() {
            Some(out.stdout)
        } else {
            None
        }
    };

    let bytes = run(seek).or_else(|| if seek > 0.05 { run(0.0) } else { None })?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(format!("data:image/jpeg;base64,{b64}"))
}

pub fn probe_video(sys: &SystemInfo, path: &Path, id: String) -> Result<VideoItem, String> {
    if !sys.has_ffmpeg {
        return Err("FFmpeg bulunamadı.".to_string());
    }
    if !path.is_file() {
        return Err("Dosya bulunamadı.".to_string());
    }

    let meta = std::fs::metadata(path).map_err(|e| format!("Dosya okunamadı: {e}"))?;
    let size_bytes = meta.len();
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "video".to_string());

    let output = cmd_hidden(&sys.ffprobe_path)
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("ffprobe başlatılamadı: {e}"))?;

    if !output.status.success() {
        return Err("Geçerli bir video dosyası değil.".to_string());
    }

    let json: Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "Video bilgisi ayrıştırılamadı.".to_string())?;

    let streams = json
        .get("streams")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Video akışı bulunamadı.".to_string())?;

    let video_stream = streams
        .iter()
        .find(|s| s.get("codec_type").and_then(|v| v.as_str()) == Some("video"))
        .ok_or_else(|| "Bu dosyada video akışı yok.".to_string())?;

    let audio_stream = streams
        .iter()
        .find(|s| s.get("codec_type").and_then(|v| v.as_str()) == Some("audio"));

    let mut width = video_stream
        .get("width")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;
    let mut height = video_stream
        .get("height")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;

    if width == 0 || height == 0 {
        return Err("Video çözünürlüğü okunamadı.".to_string());
    }

    // Account for 90 / 270 degree rotation metadata on smartphone videos
    let rotation = video_stream
        .get("side_data_list")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .find_map(|sd| sd.get("rotation").and_then(|r| r.as_i64()))
        })
        .or_else(|| {
            video_stream
                .get("tags")
                .and_then(|t| t.get("rotate"))
                .and_then(|r| r.as_str())
                .and_then(|s| s.parse::<i64>().ok())
        })
        .unwrap_or(0);

    if rotation.abs() == 90 || rotation.abs() == 270 {
        std::mem::swap(&mut width, &mut height);
    }

    let fps = parse_fps(video_stream.get("avg_frame_rate").and_then(|v| v.as_str()))
        .max(parse_fps(video_stream.get("r_frame_rate").and_then(|v| v.as_str())));
    let fps = if fps > 1.0 && fps <= 240.0 { fps } else { 0.0 };

    let video_codec = video_stream
        .get("codec_name")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();

    let audio_codec = audio_stream
        .and_then(|s| s.get("codec_name"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let duration_sec = json
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|d| d.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| {
            video_stream
                .get("duration")
                .and_then(|d| d.as_str())
                .and_then(|s| s.parse::<f64>().ok())
        })
        .unwrap_or(0.0);

    let bitrate = json
        .get("format")
        .and_then(|f| f.get("bit_rate"))
        .and_then(|b| b.as_str())
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);

    let res_label = resolution_label(width, height);
    let thumbnail_data_url = extract_thumbnail(&sys.ffmpeg_path, path, duration_sec);

    Ok(VideoItem {
        id,
        path: path.to_string_lossy().into_owned(),
        name,
        size_bytes,
        duration_sec,
        width,
        height,
        fps,
        video_codec,
        audio_codec,
        bitrate,
        res_label,
        thumbnail_data_url,
        media_url: String::new(),
    })
}

pub fn should_skip_item(item: &ConvertJobItem, settings: &ConvertSettings) -> bool {
    if !settings.skip_lower_or_equal || settings.resolution == "custom" {
        return false;
    }
    let Ok(target_short) = settings.resolution.parse::<u32>() else {
        return false;
    };
    let src_short = item.width.min(item.height);
    src_short > 0 && src_short <= target_short
}

pub fn even_dim(v: f64) -> u32 {
    let n = (v.round() as i64).max(16) as u32;
    if n % 2 == 0 { n } else { n - 1 }
}

pub fn compute_target_dimensions(
    src_w: u32,
    src_h: u32,
    settings: &ConvertSettings,
) -> (u32, u32, String) {
    if settings.resolution == "custom" {
        let w = even_dim(settings.custom_width.unwrap_or(1920) as f64);
        let h = even_dim(settings.custom_height.unwrap_or(1080) as f64);
        return (w, h, format!("{w}x{h}"));
    }

    let target_short: u32 = settings.resolution.parse().unwrap_or(1080);
    let ratio = if src_h > 0 {
        (src_w as f64) / (src_h as f64)
    } else {
        16.0 / 9.0
    };

    let (w, h) = if src_h > src_w {
        // Portrait video (e.g. 1440x2560 -> 1080x1920)
        let tw = even_dim(target_short as f64);
        let th = even_dim((target_short as f64) / ratio);
        (tw, th)
    } else {
        // Landscape / square video (e.g. 2560x1440 -> 1920x1080)
        let th = even_dim(target_short as f64);
        let tw = even_dim((target_short as f64) * ratio);
        (tw, th)
    };

    let tag = match target_short {
        2160 => "4K".to_string(),
        1440 => "2K".to_string(),
        other => format!("{other}p"),
    };
    (w, h, tag)
}

pub fn build_unique_output_path(
    input_path: &Path,
    output_dir: Option<&str>,
    res_tag: &str,
    format: &str,
) -> PathBuf {
    let ext = match format {
        "mkv" => "mkv",
        "mov" => "mov",
        _ => "mp4",
    };

    let dir = output_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            input_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        });

    let stem = input_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "video".to_string());

    let mut candidate = dir.join(format!("{stem}_{res_tag}.{ext}"));
    if !candidate.exists() && candidate != input_path {
        return candidate;
    }

    for n in 2..1000 {
        candidate = dir.join(format!("{stem}_{res_tag} ({n}).{ext}"));
        if !candidate.exists() && candidate != input_path {
            return candidate;
        }
    }
    dir.join(format!("{stem}_{res_tag}_out.{ext}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PipelineMode {
    NvencFullCuda,
    NvencHybrid,
    Qsv,
    Amf,
    Cpu,
}

impl PipelineMode {
    fn label(self) -> &'static str {
        match self {
            PipelineMode::NvencFullCuda => "NVENC CUDA GPU",
            PipelineMode::NvencHybrid => "NVENC GPU",
            PipelineMode::Qsv => "Intel QSV GPU",
            PipelineMode::Amf => "AMD AMF GPU",
            PipelineMode::Cpu => "CPU",
        }
    }
}

fn can_copy_audio(audio_codec: &str, container: &str) -> bool {
    if audio_codec.is_empty() {
        return false;
    }
    if container == "mkv" {
        return true;
    }
    matches!(
        audio_codec.to_lowercase().as_str(),
        "aac" | "mp3" | "ac3" | "eac3" | "alac"
    )
}

fn is_cuda_decodable(codec: &str) -> bool {
    matches!(
        codec.to_lowercase().as_str(),
        "h264" | "hevc" | "av1" | "vp9" | "vp8" | "mpeg2video" | "mpeg4" | "vc1"
    )
}

fn compute_trim_window(item: &ConvertJobItem) -> (Option<f64>, Option<f64>, f64) {
    let total = item.duration_sec.max(0.0);
    let start = item.trim_start.unwrap_or(0.0).max(0.0);
    let end = item
        .trim_end
        .filter(|&e| e > start + 0.15)
        .map(|e| if total > 0.0 { e.min(total) } else { e });

    let ss = if start > 0.05 { Some(start) } else { None };
    let clip_t = match end {
        Some(e) if total <= 0.0 || e < total - 0.1 || ss.is_some() => Some((e - start).max(0.2)),
        _ => None,
    };
    let effective_dur = match (ss, clip_t) {
        (_, Some(t)) => t,
        (Some(s), None) if total > s => total - s,
        _ => total,
    };
    (ss, clip_t, effective_dur)
}

/// Computes target (video_kbps, audio_kbps) when a target file size in MB is requested
pub fn compute_target_bitrates(
    target_size_mb: f64,
    effective_dur_sec: f64,
    has_audio: bool,
    mute_audio: bool,
) -> (u32, u32) {
    // 6% headroom for container muxing overhead and VBR peaks (guarantees fitting under Discord 10/25MB)
    let usable_kbits = target_size_mb.max(1.0) * 0.94 * 8192.0;
    let dur = effective_dur_sec.max(1.0);
    let total_kbps = usable_kbits / dur;

    let audio_kbps = if mute_audio || !has_audio {
        0.0
    } else if total_kbps < 450.0 {
        64.0
    } else if total_kbps < 900.0 {
        96.0
    } else {
        128.0
    };

    let video_kbps = (total_kbps - audio_kbps).clamp(150.0, 50_000.0);
    (video_kbps.round() as u32, audio_kbps.round() as u32)
}

fn build_ffmpeg_args(
    mode: PipelineMode,
    item: &ConvertJobItem,
    settings: &ConvertSettings,
    target_w: u32,
    target_h: u32,
    output_path: &Path,
) -> Vec<String> {
    let (trim_ss, trim_t, effective_dur) = compute_trim_window(item);
    let target_br = settings
        .target_size_mb
        .filter(|&mb| mb >= 1.0)
        .map(|mb| {
            compute_target_bitrates(
                mb,
                effective_dur,
                !item.audio_codec.is_empty(),
                settings.mute_audio,
            )
        });

    let mut args: Vec<String> = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-nostats".into(),
        "-loglevel".into(),
        "error".into(),
        "-progress".into(),
        "pipe:1".into(),
    ];

    if mode == PipelineMode::NvencFullCuda {
        args.extend([
            "-hwaccel".into(),
            "cuda".into(),
            "-hwaccel_output_format".into(),
            "cuda".into(),
        ]);
    }

    // Fast input seek for Quick Trim
    if let Some(ss) = trim_ss {
        args.extend(["-ss".into(), format!("{ss:.3}")]);
    }

    args.push("-i".into());
    args.push(item.path.clone());

    if let Some(t) = trim_t {
        args.extend(["-t".into(), format!("{t:.3}")]);
    }

    // Stream mapping
    if settings.mute_audio {
        args.extend(["-map".into(), "0:v:0".into(), "-an".into()]);
    } else {
        args.extend(["-map".into(), "0:v:0".into(), "-map".into(), "0:a:0?".into()]);
    }

    // Video filter (scaling)
    match mode {
        PipelineMode::NvencFullCuda => {
            args.extend([
                "-vf".into(),
                format!("scale_cuda={target_w}:{target_h}:interp_algo=lanczos:format=nv12"),
            ]);
        }
        _ => {
            args.extend([
                "-vf".into(),
                format!("scale={target_w}:{target_h}:flags=lanczos,format=yuv420p"),
            ]);
        }
    }

    // Optional FPS override
    if settings.fps != "original" {
        if let Ok(fps_num) = settings.fps.parse::<u32>() {
            if fps_num > 0 {
                args.extend(["-r".into(), fps_num.to_string()]);
            }
        }
    }

    // Video encoder & speed/quality or target-size bitrate control
    let codec = settings.codec.as_str();
    let speed = settings.speed.as_str();

    match mode {
        PipelineMode::NvencFullCuda | PipelineMode::NvencHybrid => {
            let vcodec = match codec {
                "hevc" => "hevc_nvenc",
                "av1" => "av1_nvenc",
                _ => "h264_nvenc",
            };
            let preset = match speed {
                "turbo" => "p1",
                "balanced" => "p4",
                _ => "p6",
            };
            args.extend([
                "-c:v".into(),
                vcodec.into(),
                "-preset".into(),
                preset.into(),
                "-rc".into(),
                "vbr".into(),
            ]);
            if let Some((v_kbps, _)) = target_br {
                let max_kbps = ((v_kbps as f64) * 1.15).round() as u32;
                let buf_kbps = v_kbps * 2;
                args.extend([
                    "-b:v".into(),
                    format!("{v_kbps}k"),
                    "-maxrate".into(),
                    format!("{max_kbps}k"),
                    "-bufsize".into(),
                    format!("{buf_kbps}k"),
                ]);
            } else {
                let cq = match (codec, speed) {
                    ("av1", "turbo") => "29",
                    ("av1", "balanced") => "26",
                    ("av1", _) => "23",
                    ("hevc", "turbo") => "26",
                    ("hevc", "balanced") => "23",
                    ("hevc", _) => "20",
                    (_, "turbo") => "24",
                    (_, "balanced") => "21",
                    (_, _) => "18",
                };
                args.extend(["-cq".into(), cq.into(), "-b:v".into(), "0".into()]);
            }
        }
        PipelineMode::Qsv => {
            let vcodec = match codec {
                "hevc" => "hevc_qsv",
                "av1" => "av1_qsv",
                _ => "h264_qsv",
            };
            let (preset, q) = match speed {
                "turbo" => ("veryfast", "24"),
                "balanced" => ("medium", "21"),
                _ => ("slow", "18"),
            };
            args.extend([
                "-c:v".into(),
                vcodec.into(),
                "-preset".into(),
                preset.into(),
            ]);
            if let Some((v_kbps, _)) = target_br {
                args.extend([
                    "-b:v".into(),
                    format!("{v_kbps}k"),
                    "-maxrate".into(),
                    format!("{}k", ((v_kbps as f64) * 1.15).round() as u32),
                ]);
            } else {
                args.extend(["-global_quality".into(), q.into()]);
            }
        }
        PipelineMode::Amf => {
            let vcodec = match codec {
                "hevc" => "hevc_amf",
                "av1" => "av1_amf",
                _ => "h264_amf",
            };
            let quality = match speed {
                "turbo" => "speed",
                "balanced" => "balanced",
                _ => "quality",
            };
            args.extend([
                "-c:v".into(),
                vcodec.into(),
                "-quality".into(),
                quality.into(),
            ]);
            if let Some((v_kbps, _)) = target_br {
                args.extend(["-b:v".into(), format!("{v_kbps}k")]);
            }
        }
        PipelineMode::Cpu => {
            match codec {
                "hevc" => {
                    let (preset, crf) = match speed {
                        "turbo" => ("ultrafast", "26"),
                        "balanced" => ("fast", "23"),
                        _ => ("medium", "20"),
                    };
                    args.extend(["-c:v".into(), "libx265".into(), "-preset".into(), preset.into()]);
                    if let Some((v_kbps, _)) = target_br {
                        args.extend([
                            "-b:v".into(),
                            format!("{v_kbps}k"),
                            "-maxrate".into(),
                            format!("{}k", ((v_kbps as f64) * 1.15).round() as u32),
                            "-bufsize".into(),
                            format!("{}k", v_kbps * 2),
                        ]);
                    } else {
                        args.extend(["-crf".into(), crf.into()]);
                    }
                }
                "av1" => {
                    let (preset, crf) = match speed {
                        "turbo" => ("10", "32"),
                        "balanced" => ("8", "28"),
                        _ => ("6", "25"),
                    };
                    args.extend(["-c:v".into(), "libsvtav1".into(), "-preset".into(), preset.into()]);
                    if let Some((v_kbps, _)) = target_br {
                        args.extend(["-b:v".into(), format!("{v_kbps}k")]);
                    } else {
                        args.extend(["-crf".into(), crf.into()]);
                    }
                }
                _ => {
                    let (preset, crf) = match speed {
                        "turbo" => ("ultrafast", "23"),
                        "balanced" => ("veryfast", "20"),
                        _ => ("medium", "18"),
                    };
                    args.extend(["-c:v".into(), "libx264".into(), "-preset".into(), preset.into()]);
                    if let Some((v_kbps, _)) = target_br {
                        args.extend([
                            "-b:v".into(),
                            format!("{v_kbps}k"),
                            "-maxrate".into(),
                            format!("{}k", ((v_kbps as f64) * 1.15).round() as u32),
                            "-bufsize".into(),
                            format!("{}k", v_kbps * 2),
                        ]);
                    } else {
                        args.extend(["-crf".into(), crf.into()]);
                    }
                }
            }
            args.extend(["-threads".into(), "0".into()]);
        }
    }

    // Ensure Apple QuickTime / iOS compatibility for HEVC in MP4/MOV
    if codec == "hevc" && (settings.format == "mp4" || settings.format == "mov") {
        args.extend(["-tag:v".into(), "hvc1".into()]);
    }

    // Audio handling
    if !settings.mute_audio {
        if let Some((_, a_kbps)) = target_br {
            if a_kbps > 0 {
                args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), format!("{a_kbps}k")]);
            }
        } else if trim_ss.is_none() && trim_t.is_none() && can_copy_audio(&item.audio_codec, &settings.format) {
            args.extend(["-c:a".into(), "copy".into()]);
        } else if !item.audio_codec.is_empty() {
            args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()]);
        }
    }

    if settings.format == "mp4" || settings.format == "mov" {
        args.extend(["-movflags".into(), "+faststart".into()]);
    }

    args.push(output_path.to_string_lossy().into_owned());
    args
}

fn select_pipeline_chain(sys: &SystemInfo, item: &ConvertJobItem, settings: &ConvertSettings) -> Vec<PipelineMode> {
    let chosen = if settings.encoder == "auto" {
        sys.best_encoder.as_str()
    } else {
        settings.encoder.as_str()
    };

    let mut chain = Vec::new();
    match chosen {
        "nvenc" => {
            if is_cuda_decodable(&item.video_codec) {
                chain.push(PipelineMode::NvencFullCuda);
            }
            chain.push(PipelineMode::NvencHybrid);
            chain.push(PipelineMode::Cpu);
        }
        "qsv" => {
            chain.push(PipelineMode::Qsv);
            chain.push(PipelineMode::Cpu);
        }
        "amf" => {
            chain.push(PipelineMode::Amf);
            chain.push(PipelineMode::Cpu);
        }
        _ => {
            chain.push(PipelineMode::Cpu);
        }
    }
    chain
}

fn run_single_attempt<F>(
    ffmpeg: &str,
    args: &[String],
    item_id: &str,
    duration_sec: f64,
    cancel_flag: &Arc<AtomicBool>,
    on_progress: &mut F,
) -> Result<(), String>
where
    F: FnMut(ProgressUpdate),
{
    let mut child = cmd_hidden(ffmpeg)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("FFmpeg başlatılamadı: {e}"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "FFmpeg stdout alınamadı.".to_string())?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| "FFmpeg stderr alınamadı.".to_string())?;

    // Drain stderr in background thread to prevent pipe buffer deadlocks
    let stderr_handle = std::thread::spawn(move || {
        let mut err_buf = String::new();
        let _ = stderr.read_to_string(&mut err_buf);
        err_buf
    });

    let child_arc = Arc::new(Mutex::new(child));
    let watchdog_done = Arc::new(AtomicBool::new(false));

    // Cancellation watchdog kills child within 40ms if user cancels
    let w_cancel = Arc::clone(cancel_flag);
    let w_done = Arc::clone(&watchdog_done);
    let w_child = Arc::clone(&child_arc);
    let watchdog = std::thread::spawn(move || {
        while !w_done.load(Ordering::Relaxed) {
            if w_cancel.load(Ordering::Relaxed) {
                if let Ok(mut guard) = w_child.lock() {
                    let _ = guard.kill();
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    });

    let reader = BufReader::new(stdout);
    let mut cur_fps = 0.0_f64;
    let mut cur_speed = 0.0_f64;
    let mut cur_size = 0_u64;
    let mut cur_time_sec = 0.0_f64;
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    for line_res in reader.lines() {
        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }
        let Ok(line) = line_res else { break };
        if let Some((k, v)) = line.split_once('=') {
            let val = v.trim();
            match k.trim() {
                "fps" => {
                    if let Ok(n) = val.parse::<f64>() {
                        cur_fps = n;
                    }
                }
                "speed" => {
                    let cleaned = val.trim_end_matches('x').trim();
                    if let Ok(n) = cleaned.parse::<f64>() {
                        cur_speed = n;
                    }
                }
                "total_size" => {
                    if let Ok(n) = val.parse::<u64>() {
                        cur_size = n;
                    }
                }
                "out_time_us" | "out_time_ms" => {
                    if let Ok(us) = val.parse::<f64>() {
                        if us >= 0.0 {
                            cur_time_sec = us / 1_000_000.0;
                        }
                    }
                }
                "progress" => {
                    let is_end = val == "end";
                    if is_end || last_emit.elapsed() >= Duration::from_millis(80) {
                        last_emit = Instant::now();
                        let percent = if is_end {
                            100.0
                        } else if duration_sec > 0.05 {
                            ((cur_time_sec / duration_sec) * 100.0).clamp(0.0, 99.5)
                        } else {
                            0.0
                        };
                        let eta_sec = if duration_sec > 0.05 && cur_speed > 0.05 && !is_end {
                            Some(((duration_sec - cur_time_sec).max(0.0)) / cur_speed)
                        } else {
                            None
                        };
                        on_progress(ProgressUpdate {
                            item_id: item_id.to_string(),
                            percent,
                            speed: cur_speed,
                            fps: cur_fps,
                            eta_sec,
                            out_size_bytes: cur_size,
                            out_time_sec: cur_time_sec,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    let status = {
        let mut guard = child_arc.lock().unwrap();
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = guard.kill();
        }
        guard.wait()
    };

    watchdog_done.store(true, Ordering::Relaxed);
    let _ = watchdog.join();
    let stderr_text = stderr_handle.join().unwrap_or_default();

    if cancel_flag.load(Ordering::Relaxed) {
        return Err("İptal edildi".to_string());
    }

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => {
            let first_err = stderr_text
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("Bilinmeyen FFmpeg hatası")
                .trim();
            Err(format!("FFmpeg çıkış kodu {:?}: {}", s.code(), first_err))
        }
        Err(e) => Err(format!("FFmpeg bekleme hatası: {e}")),
    }
}

fn build_replace_paths(input_path: &Path, format: &str) -> (PathBuf, PathBuf, PathBuf) {
    let ext = match format {
        "mkv" => "mkv",
        "mov" => "mov",
        _ => "mp4",
    };
    let dir = input_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let stem = input_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "video".to_string());
    let orig_ext = input_path
        .extension()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| ext.to_string());
    let pid = std::process::id();

    let temp_path = dir.join(format!(".{stem}.prism_tmp_{pid}.{ext}"));
    let backup_path = dir.join(format!(".{stem}.prism_bak_{pid}.{orig_ext}"));
    let final_path = dir.join(format!("{stem}.{ext}"));
    (temp_path, backup_path, final_path)
}

fn rename_with_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut last_err = None;
    for attempt in 0..6 {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt < 5 {
                    std::thread::sleep(Duration::from_millis(120));
                }
            }
        }
    }
    Err(last_err.unwrap())
}

fn finalize_atomic_replace(
    input_path: &Path,
    temp_path: &Path,
    backup_path: &Path,
    final_path: &Path,
) -> Result<PathBuf, String> {
    let temp_len = std::fs::metadata(temp_path)
        .map(|m| m.len())
        .unwrap_or(0);
    if temp_len == 0 {
        let _ = std::fs::remove_file(temp_path);
        return Err("Dönüştürülen geçici dosya boş olduğundan orijinal dosya korundu.".to_string());
    }

    let _ = std::fs::remove_file(backup_path);

    // Step 1: Move original file aside safely into backup_path
    if let Err(e) = rename_with_retry(input_path, backup_path) {
        let _ = std::fs::remove_file(temp_path);
        return Err(format!(
            "Orijinal dosya başka bir programda açık olabilir, değiştirilemedi: {e}"
        ));
    }

    // If format changed (e.g. .mkv -> .mp4) and target .mp4 already exists separately, pick unique or replace cleanly
    let actual_final = if final_path != input_path && final_path.exists() {
        let _ = std::fs::remove_file(final_path);
        final_path.to_path_buf()
    } else {
        final_path.to_path_buf()
    };

    // Step 2: Move newly converted file into place
    if let Err(e) = rename_with_retry(temp_path, &actual_final) {
        // Rollback original file so user NEVER loses data
        let _ = rename_with_retry(backup_path, input_path);
        let _ = std::fs::remove_file(temp_path);
        return Err(format!(
            "Dosya yerine taşınamadı, orijinal dosya korundu: {e}"
        ));
    }

    // Step 3: Remove backup only after the new file is safely in place
    let _ = std::fs::remove_file(backup_path);
    Ok(actual_final)
}

pub fn convert_video<FStart, FProg>(
    sys: &SystemInfo,
    item: &ConvertJobItem,
    settings: &ConvertSettings,
    cancel_flag: &Arc<AtomicBool>,
    mut on_start: FStart,
    mut on_progress: FProg,
) -> Result<ConvertResult, String>
where
    FStart: FnMut(&str, u32, u32, &Path),
    FProg: FnMut(ProgressUpdate),
{
    if !sys.has_ffmpeg {
        return Err("FFmpeg bulunamadı.".to_string());
    }

    let input_path = Path::new(&item.path);
    let (target_w, target_h, res_tag) =
        compute_target_dimensions(item.width, item.height, settings);

    let is_replace = settings.output_mode == "replace";
    let (work_output_path, backup_path_opt, final_output_path) = if is_replace {
        let (tmp, bak, fin) = build_replace_paths(input_path, &settings.format);
        (tmp, Some(bak), fin)
    } else {
        let out = build_unique_output_path(
            input_path,
            settings.output_dir.as_deref(),
            &res_tag,
            &settings.format,
        );
        (out.clone(), None, out)
    };

    if let Some(parent) = work_output_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let modes = select_pipeline_chain(sys, item, settings);
    let mut last_err = String::new();

    for mode in modes {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&work_output_path);
            return Err("İptal edildi".to_string());
        }

        on_start(mode.label(), target_w, target_h, &final_output_path);
        let args = build_ffmpeg_args(mode, item, settings, target_w, target_h, &work_output_path);
        let started = Instant::now();

        let (_, _, effective_dur) = compute_trim_window(item);
        match run_single_attempt(
            &sys.ffmpeg_path,
            &args,
            &item.id,
            effective_dur,
            cancel_flag,
            &mut on_progress,
        ) {
            Ok(()) => {
                let final_path = if is_replace {
                    finalize_atomic_replace(
                        input_path,
                        &work_output_path,
                        backup_path_opt.as_deref().unwrap(),
                        &final_output_path,
                    )?
                } else {
                    work_output_path
                };

                let elapsed_sec = started.elapsed().as_secs_f64();
                let output_size_bytes = std::fs::metadata(&final_path)
                    .map(|m| m.len())
                    .unwrap_or(0);
                return Ok(ConvertResult {
                    output_path: final_path,
                    output_size_bytes,
                    elapsed_sec,
                    encoder_label: mode.label().to_string(),
                    replaced: is_replace,
                    target_w,
                    target_h,
                });
            }
            Err(err) => {
                let _ = std::fs::remove_file(&work_output_path);
                if cancel_flag.load(Ordering::Relaxed) {
                    return Err("İptal edildi".to_string());
                }
                last_err = err;
            }
        }
    }

    Err(if last_err.is_empty() {
        "Video dönüştürülemedi.".to_string()
    } else {
        last_err
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_settings(res: &str) -> ConvertSettings {
        ConvertSettings {
            resolution: res.to_string(),
            custom_width: Some(1280),
            custom_height: Some(720),
            speed: "turbo".to_string(),
            format: "mp4".to_string(),
            codec: "h264".to_string(),
            fps: "original".to_string(),
            encoder: "auto".to_string(),
            output_dir: None,
            output_mode: "copy".to_string(),
            target_size_mb: None,
            mute_audio: false,
            skip_lower_or_equal: false,
            parallel_jobs: 1,
        }
    }

    #[test]
    fn test_2k_to_1080p_and_720p() {
        let (w1, h1, tag1) = compute_target_dimensions(2560, 1440, &sample_settings("1080"));
        assert_eq!((w1, h1, tag1.as_str()), (1920, 1080, "1080p"));

        let (w2, h2, tag2) = compute_target_dimensions(2560, 1440, &sample_settings("720"));
        assert_eq!((w2, h2, tag2.as_str()), (1280, 720, "720p"));
    }

    #[test]
    fn test_portrait_2k_to_1080p() {
        let (w, h, tag) = compute_target_dimensions(1440, 2560, &sample_settings("1080"));
        assert_eq!((w, h, tag.as_str()), (1080, 1920, "1080p"));
    }

    #[test]
    fn test_ultrawide_even_dims() {
        let (w, h, _) = compute_target_dimensions(3440, 1440, &sample_settings("1080"));
        assert_eq!(h, 1080);
        assert_eq!(w % 2, 0);
        assert_eq!(w, 2580);
    }

    #[test]
    fn test_live_2k_to_1080p_and_720p_gpu_pipeline() {
        let sys = detect_system();
        assert!(sys.has_ffmpeg, "FFmpeg should be available");

        let tmp = std::env::temp_dir().join("prism_e2e_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let src = tmp.join("source_2k.mp4");
        let gen = cmd_hidden(&sys.ffmpeg_path)
            .args([
                "-y", "-hide_banner", "-loglevel", "error",
                "-f", "lavfi", "-i", "testsrc2=size=2560x1440:rate=60:duration=3",
                "-f", "lavfi", "-i", "sine=frequency=440:duration=3",
                "-c:v", "libx264", "-preset", "ultrafast", "-crf", "23",
                "-c:a", "aac", "-b:a", "128k",
            ])
            .arg(&src)
            .status()
            .unwrap();
        assert!(gen.success(), "Failed to generate 2K test video");

        // 1. Verify probe + thumbnail extraction
        let probed = probe_video(&sys, &src, "t1".into()).expect("probe_video failed");
        assert_eq!((probed.width, probed.height), (2560, 1440));
        assert_eq!(probed.res_label, "2K QHD");
        assert!(probed.thumbnail_data_url.as_deref().unwrap_or("").starts_with("data:image/jpeg;base64,"));

        let job = ConvertJobItem {
            id: probed.id.clone(),
            path: probed.path.clone(),
            width: probed.width,
            height: probed.height,
            duration_sec: probed.duration_sec,
            audio_codec: probed.audio_codec.clone(),
            video_codec: probed.video_codec.clone(),
            trim_start: None,
            trim_end: None,
        };

        // 2. Convert 2K -> 1080p (H.264 Turbo)
        let cancel = Arc::new(AtomicBool::new(false));
        let mut s1080 = sample_settings("1080");
        s1080.output_dir = Some(tmp.to_string_lossy().into_owned());
        let mut prog_hits = 0usize;
        let res1080 = convert_video(&sys, &job, &s1080, &cancel, |_, _, _, _| {}, |_| {
            prog_hits += 1;
        })
        .expect("2K -> 1080p conversion failed");
        assert!(res1080.output_path.is_file());
        assert!(prog_hits > 0, "Expected progress updates");
        let p1080 = probe_video(&sys, &res1080.output_path, "o1".into()).unwrap();
        assert_eq!((p1080.width, p1080.height), (1920, 1080));
        assert_eq!(p1080.video_codec, "h264");
        assert_eq!(p1080.audio_codec, "aac");
        println!(
            "2K -> 1080p H.264 ({}): {:.2}s ({} bytes)",
            res1080.encoder_label, res1080.elapsed_sec, res1080.output_size_bytes
        );

        // 3. Convert 2K -> 720p (HEVC Balanced)
        let mut s720 = sample_settings("720");
        s720.codec = "hevc".to_string();
        s720.speed = "balanced".to_string();
        s720.output_dir = Some(tmp.to_string_lossy().into_owned());
        let res720 = convert_video(&sys, &job, &s720, &cancel, |_, _, _, _| {}, |_| {})
            .expect("2K -> 720p conversion failed");
        let p720 = probe_video(&sys, &res720.output_path, "o2".into()).unwrap();
        assert_eq!((p720.width, p720.height), (1280, 720));
        assert_eq!(p720.video_codec, "hevc");
        assert_eq!(p720.audio_codec, "aac");
        println!(
            "2K -> 720p HEVC ({}): {:.2}s ({} bytes)",
            res720.encoder_label, res720.elapsed_sec, res720.output_size_bytes
        );

        // 4. Replace mode: atomically replace source_2k.mp4 in-place with 1080p
        let mut s_rep = sample_settings("1080");
        s_rep.output_mode = "replace".to_string();
        let res_rep = convert_video(&sys, &job, &s_rep, &cancel, |_, _, _, _| {}, |_| {})
            .expect("Replace mode failed");
        assert!(res_rep.replaced);
        assert_eq!(res_rep.output_path, src);
        let p_rep = probe_video(&sys, &src, "o3".into()).unwrap();
        assert_eq!((p_rep.width, p_rep.height), (1920, 1080));
        // Confirm zero leftover .prism_tmp or .prism_bak files in tmp dir
        let leftovers: Vec<_> = std::fs::read_dir(&tmp)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".prism_"))
            .collect();
        assert!(leftovers.is_empty(), "Leftover temp files found: {:?}", leftovers);

        // 5. Trim + Mute test (1.0s slice out of 3.0s video, muted)
        let mut trimmed_job = job.clone();
        trimmed_job.trim_start = Some(0.5);
        trimmed_job.trim_end = Some(1.7);
        let mut s_trim = sample_settings("720");
        s_trim.mute_audio = true;
        s_trim.output_dir = Some(tmp.to_string_lossy().into_owned());
        let res_trim = convert_video(&sys, &trimmed_job, &s_trim, &cancel, |_, _, _, _| {}, |_| {})
            .expect("Trim + Mute failed");
        let p_trim = probe_video(&sys, &res_trim.output_path, "o4".into()).unwrap();
        assert_eq!((p_trim.width, p_trim.height), (1280, 720));
        assert!(p_trim.audio_codec.is_empty(), "Muted output should have no audio");
        assert!(p_trim.duration_sec > 0.8 && p_trim.duration_sec < 1.8, "Trimmed dur: {}", p_trim.duration_sec);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_discord_target_bitrate_math() {
        // 60s video targeting Discord 10 MB -> total ~1283 kbps -> ~1155 kbps video + 128 kbps audio
        let (v, a) = compute_target_bitrates(10.0, 60.0, true, false);
        assert_eq!(a, 128);
        assert!(v >= 1050 && v <= 1250, "got v={v}");

        // Muted 25 MB for 30s -> 0 audio kbps
        let (v2, a2) = compute_target_bitrates(25.0, 30.0, true, true);
        assert_eq!(a2, 0);
        assert!(v2 > 5000);
    }

    #[test]
    fn test_smart_skip_filter() {
        let mk = |w, h| ConvertJobItem {
            id: "x".into(),
            path: "a.mp4".into(),
            width: w,
            height: h,
            duration_sec: 10.0,
            audio_codec: "aac".into(),
            video_codec: "h264".into(),
            trim_start: None,
            trim_end: None,
        };
        let mut s = sample_settings("1080");
        s.skip_lower_or_equal = true;
        assert!(!should_skip_item(&mk(2560, 1440), &s)); // 2K -> convert!
        assert!(!should_skip_item(&mk(3840, 2160), &s)); // 4K -> convert!
        assert!(should_skip_item(&mk(1920, 1080), &s));  // already 1080p -> skip!
        assert!(should_skip_item(&mk(1280, 720), &s));   // already 720p -> skip!
        assert!(should_skip_item(&mk(1080, 1920), &s));  // portrait 1080p -> skip!
        assert!(!should_skip_item(&mk(1440, 2560), &s)); // portrait 2K -> convert!
    }
}
