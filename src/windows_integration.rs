use serde::Serialize;
use std::path::PathBuf;

#[cfg(windows)]
use crate::ffmpeg::cmd_hidden;

const VIDEO_EXTS: &[&str] = &[
    ".mp4", ".mkv", ".mov", ".avi", ".webm", ".m4v", ".ts", ".mts", ".m2ts", ".flv", ".wmv",
    ".mpg", ".mpeg",
];

#[derive(Debug, Clone, Serialize)]
pub struct IntegrationStatus {
    pub has_desktop_shortcut: bool,
    pub has_context_menu: bool,
    pub exe_path: String,
}

fn desktop_shortcut_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            return Some(PathBuf::from(profile).join("Desktop").join("Prism.lnk"));
        }
    }
    None
}

pub fn check_status() -> IntegrationStatus {
    let exe_path = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    let has_desktop_shortcut = desktop_shortcut_path()
        .map(|p| p.is_file())
        .unwrap_or(false);

    #[cfg(windows)]
    let has_context_menu = cmd_hidden("reg")
        .args([
            "query",
            r"HKCU\Software\Classes\SystemFileAssociations\.mp4\shell\PrismConvert",
        ])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    #[cfg(not(windows))]
    let has_context_menu = false;

    IntegrationStatus {
        has_desktop_shortcut,
        has_context_menu,
        exe_path,
    }
}

#[cfg(windows)]
pub fn create_desktop_shortcut() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Exe yolu alınamadı: {e}"))?;
    let exe_str = exe.to_string_lossy().replace('\'', "''");
    let work_dir = exe
        .parent()
        .map(|p| p.to_string_lossy().replace('\'', "''"))
        .unwrap_or_default();

    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $desk = [Environment]::GetFolderPath('Desktop'); \
         $lnk = Join-Path $desk 'Prism.lnk'; \
         $s = $ws.CreateShortcut($lnk); \
         $s.TargetPath = '{exe_str}'; \
         $s.WorkingDirectory = '{work_dir}'; \
         $s.IconLocation = '{exe_str},0'; \
         $s.Description = 'Prism — Fast GPU Video Converter'; \
         $s.Save(); \
         Write-Output $lnk"
    );

    let out = cmd_hidden("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|e| format!("PowerShell başlatılamadı: {e}"))?;

    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(windows)]
pub fn remove_desktop_shortcut() -> Result<(), String> {
    let script = "$desk = [Environment]::GetFolderPath('Desktop'); \
                  $lnk = Join-Path $desk 'Prism.lnk'; \
                  if (Test-Path $lnk) { Remove-Item $lnk -Force }";
    let out = cmd_hidden("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|e| format!("Kısayol kaldırılamadı: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(windows)]
fn reg_add_key(key: &str, label: &str, exe_str: &str, arg_placeholder: &str) -> Result<(), String> {
    let icon_val = format!("\"{exe_str}\",0");
    let cmd_val = format!("\"{exe_str}\" \"{arg_placeholder}\"");

    let s1 = cmd_hidden("reg")
        .args(["add", key, "/ve", "/d", label, "/f"])
        .output()
        .map_err(|e| format!("reg.exe hatası: {e}"))?;
    if !s1.status.success() {
        return Err(String::from_utf8_lossy(&s1.stderr).trim().to_string());
    }

    let _ = cmd_hidden("reg")
        .args(["add", key, "/v", "Icon", "/d", &icon_val, "/f"])
        .output();

    let cmd_key = format!(r"{key}\command");
    let s2 = cmd_hidden("reg")
        .args(["add", &cmd_key, "/ve", "/d", &cmd_val, "/f"])
        .output()
        .map_err(|e| format!("reg.exe command hatası: {e}"))?;
    if !s2.status.success() {
        return Err(String::from_utf8_lossy(&s2.stderr).trim().to_string());
    }
    Ok(())
}

/// Installs user-level (HKCU — no Admin UAC required!) Explorer right-click menu
/// for all video file extensions and folders ("Prism ile Dönüştür").
#[cfg(windows)]
pub fn install_context_menu(label: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Exe yolu alınamadı: {e}"))?;
    let exe_str = exe.to_string_lossy().into_owned();

    for ext in VIDEO_EXTS {
        let key = format!(r"HKCU\Software\Classes\SystemFileAssociations\{ext}\shell\PrismConvert");
        reg_add_key(&key, label, &exe_str, "%1")?;
    }

    // Folder right-click & folder background right-click
    reg_add_key(
        r"HKCU\Software\Classes\Directory\shell\PrismConvert",
        label,
        &exe_str,
        "%1",
    )?;
    reg_add_key(
        r"HKCU\Software\Classes\Directory\Background\shell\PrismConvert",
        label,
        &exe_str,
        "%V",
    )?;

    Ok(())
}

#[cfg(windows)]
pub fn remove_context_menu() -> Result<(), String> {
    for ext in VIDEO_EXTS {
        let key = format!(r"HKCU\Software\Classes\SystemFileAssociations\{ext}\shell\PrismConvert");
        let _ = cmd_hidden("reg").args(["delete", &key, "/f"]).output();
    }
    let _ = cmd_hidden("reg")
        .args([
            "delete",
            r"HKCU\Software\Classes\Directory\shell\PrismConvert",
            "/f",
        ])
        .output();
    let _ = cmd_hidden("reg")
        .args([
            "delete",
            r"HKCU\Software\Classes\Directory\Background\shell\PrismConvert",
            "/f",
        ])
        .output();
    Ok(())
}

#[cfg(windows)]
pub fn install_ffmpeg_via_winget() -> Result<(), String> {
    let out = cmd_hidden("winget")
        .args([
            "install",
            "--id",
            "Gyan.FFmpeg",
            "-e",
            "--accept-package-agreements",
            "--accept-source-agreements",
        ])
        .output()
        .map_err(|e| format!("WinGet başlatılamadı: {e}"))?;

    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let std = String::from_utf8_lossy(&out.stdout);
        let msg = if !err.trim().is_empty() {
            err.trim().to_string()
        } else {
            std.lines().last().unwrap_or("FFmpeg kurulamadı").trim().to_string()
        };
        Err(msg)
    }
}
