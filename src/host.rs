//! Reaching the host system, both when installed normally and inside a
//! Flatpak sandbox. In the sandbox, host programs (systemctl, pw-dump, wpctl,
//! lv2ls, ...) run through `flatpak-spawn --host`, and the host's /usr is
//! visible at /run/host/usr (the `host-os` filesystem permission).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

const HOST_ROOT: &str = "/run/host";

pub fn in_flatpak() -> bool {
    static FLATPAK: OnceLock<bool> = OnceLock::new();
    *FLATPAK.get_or_init(|| Path::new("/.flatpak-info").exists())
}

/// A command that runs `program` on the host.
pub fn command(program: &str) -> Command {
    if in_flatpak() {
        let mut c = Command::new("flatpak-spawn");
        c.arg("--host").arg(program);
        c
    } else {
        Command::new(program)
    }
}

/// The host path of an executable found in the host's PATH.
/// Found programs are remembered; missing ones are looked up again next time,
/// so installing a tool while the app runs is noticed.
pub fn which(name: &str) -> Option<PathBuf> {
    static FOUND: OnceLock<Mutex<HashMap<String, PathBuf>>> = OnceLock::new();
    let found = FOUND.get_or_init(Default::default);
    if let Some(p) = found.lock().ok()?.get(name) {
        return Some(p.clone());
    }
    let path = if in_flatpak() {
        command("sh")
            .args(["-c", "command -v \"$1\"", "sh", name])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| s.starts_with('/'))
            .map(PathBuf::from)
    } else {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file())
    }?;
    found.lock().ok()?.insert(name.to_string(), path.clone());
    Some(path)
}

pub fn has(name: &str) -> bool {
    which(name).is_some()
}

fn is_system_path(p: &Path) -> bool {
    p.starts_with("/usr") || p.starts_with("/opt")
}

fn sandbox_path(p: &Path, flatpak: bool) -> PathBuf {
    if flatpak && is_system_path(p) {
        Path::new(HOST_ROOT).join(p.strip_prefix("/").unwrap_or(p))
    } else {
        p.to_path_buf()
    }
}

fn host_path(p: &Path, flatpak: bool) -> PathBuf {
    match p.strip_prefix(HOST_ROOT) {
        Ok(rest) if flatpak => Path::new("/").join(rest),
        _ => p.to_path_buf(),
    }
}

/// Where a host system file (such as /usr/lib64/ladspa/x.so) can be read from here.
pub fn to_sandbox(p: &Path) -> PathBuf {
    sandbox_path(p, in_flatpak())
}

/// The path the host (and so PipeWire) knows a file by.
pub fn to_host(p: &Path) -> PathBuf {
    host_path(p, in_flatpak())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_mapping() {
        let lib = Path::new("/usr/lib64/ladspa/sc4_1882.so");
        let home = Path::new("/home/me/IRs/hall.wav");
        assert_eq!(sandbox_path(lib, false), lib);
        assert_eq!(sandbox_path(lib, true), Path::new("/run/host/usr/lib64/ladspa/sc4_1882.so"));
        assert_eq!(sandbox_path(home, true), home);
        assert_eq!(host_path(&sandbox_path(lib, true), true), lib);
        assert_eq!(host_path(home, true), home);
        assert_eq!(host_path(Path::new("/run/host/usr/x"), false), Path::new("/run/host/usr/x"));
    }

    #[test]
    fn finds_sh() {
        if !in_flatpak() {
            assert!(has("sh"));
            assert!(!has("surely-not-a-real-program-pwfx"));
        }
    }
}
