//! Per-session autostart. Never installs a system service or starts audio as root.
use std::io;
#[cfg(target_os = "linux")]
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(target_os = "linux")]
const ENTRY: &str = "soundaven.desktop";

#[cfg(target_os = "linux")]
fn user_entry() -> PathBuf {
    super::path()
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new("."))
        .join("autostart")
        .join(ENTRY)
}

#[cfg(target_os = "linux")]
fn launch_path() -> io::Result<PathBuf> {
    // AppImage mounts have temporary paths; remember the original image instead.
    let path = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .unwrap_or(std::env::current_exe()?);
    path.canonicalize()
}

#[cfg(target_os = "linux")]
fn desktop_entry(path: &Path, enabled: bool) -> io::Result<String> {
    let path = path
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Unsupported launch path"))?;
    if path.contains(['\n', '\r']) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unsupported launch path",
        ));
    }
    // Desktop Entry Exec has its own escaping, in addition to the key-file
    // string escape for backslashes. Percent signs are literal with %%.
    let escaped = path
        .replace('\\', "\\\\\\\\")
        .replace('"', "\\\\\"")
        .replace('$', "\\\\$")
        .replace('`', "\\\\`")
        .replace('%', "%%");
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=SoundAven\nExec=\"{escaped}\" --background\nTerminal=false\nHidden={}\n",
        !enabled
    ))
}

#[cfg(target_os = "linux")]
pub fn enabled() -> bool {
    match fs::read_to_string(user_entry()) {
        Ok(entry) => !entry
            .lines()
            .any(|line| line.trim().eq_ignore_ascii_case("Hidden=true")),
        Err(_) => Path::new("/etc/xdg/autostart").join(ENTRY).is_file(),
    }
}

#[cfg(target_os = "linux")]
pub fn set(enabled: bool) -> io::Result<()> {
    let entry = user_entry();
    fs::create_dir_all(entry.parent().unwrap())?;
    let temp = entry.with_extension("desktop.tmp");
    fs::write(&temp, desktop_entry(&launch_path()?, enabled)?)?;
    fs::rename(temp, entry)
}

#[cfg(target_os = "windows")]
fn registry() -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new("reg.exe");
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    command
}

#[cfg(target_os = "windows")]
const REGISTRY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(target_os = "windows")]
pub fn enabled() -> bool {
    registry()
        .args(["query", REGISTRY, "/v", "SoundAven"])
        .output()
        .is_ok_and(|o| o.status.success())
}

#[cfg(target_os = "windows")]
pub fn set(enabled: bool) -> io::Result<()> {
    let result = if enabled {
        let exe = std::env::current_exe()?;
        let command = format!("\"{}\" --background", exe.display());
        registry()
            .args([
                "add",
                REGISTRY,
                "/v",
                "SoundAven",
                "/t",
                "REG_SZ",
                "/d",
                &command,
                "/f",
            ])
            .output()?
    } else {
        if !self::enabled() {
            return Ok(());
        }
        registry()
            .args(["delete", REGISTRY, "/v", "SoundAven", "/f"])
            .output()?
    };
    if result.status.success() {
        Ok(())
    } else {
        Err(io::Error::other("Windows startup registration failed"))
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn enabled() -> bool {
    false
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn set(_: bool) -> io::Result<()> {
    Err(io::Error::other("Unsupported platform"))
}

/// Installed DEB/RPM have an XDG entry. Portable Linux builds register on first
/// real launch from a durable path; development builds never change startup.
pub fn initialize() -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        if user_entry().exists() || enabled() {
            return Ok(());
        }
        let exe = launch_path()?;
        let portable = std::env::var_os("APPIMAGE").is_some() || exe.ends_with("usr/bin/timbryx");
        if portable
            && !exe.starts_with(std::env::temp_dir())
            && exe != Path::new("/usr/bin/timbryx")
        {
            set(true)?;
        }
    }
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    #[test]
    fn launcher_preserves_spaces_and_percent_and_can_be_disabled() {
        let p = Path::new("/home/me/Sound Aven 100%.AppImage");
        let e = desktop_entry(p, true).unwrap();
        assert!(e.contains("Exec=\"/home/me/Sound Aven 100%%.AppImage\" --background"));
        assert!(e.contains("Hidden=false"));
        assert!(desktop_entry(p, false).unwrap().contains("Hidden=true"));
        assert!(desktop_entry(Path::new("bad\npath"), true).is_err());
    }
}
