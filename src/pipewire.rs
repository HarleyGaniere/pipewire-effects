//! Talks to PipeWire (pw-dump, wpctl) and systemd (one user service per chain).

use crate::confgen;
use crate::model::{config_dir, write_atomic, xdg_config_home, Chain};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub name: String,
    pub description: String,
    pub is_sink: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Inactive,
    Activating,
    Active,
    Failed,
    Unknown,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Inactive => "inactive",
            State::Activating => "activating",
            State::Active => "active",
            State::Failed => "failed",
            State::Unknown => "unknown",
        }
    }
}

pub fn find_executable(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file())
}

struct Output {
    ok: bool,
    stdout: String,
    stderr: String,
}

fn run(program: &str, args: &[&str]) -> Output {
    match Command::new(program).args(args).output() {
        Ok(o) => {
            let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
            Output {
                ok: o.status.success(),
                stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
                stderr: if stderr.is_empty() && !o.status.success() {
                    format!("{program} {} failed ({})", args.join(" "), o.status)
                } else {
                    stderr
                },
            }
        }
        Err(e) => Output { ok: false, stdout: String::new(), stderr: format!("Could not run {program}: {e}") },
    }
}

fn systemctl(args: &[&str]) -> Result<String, String> {
    let mut full = vec!["--user"];
    full.extend_from_slice(args);
    let o = run("systemctl", &full);
    if o.ok {
        Ok(o.stdout)
    } else {
        Err(o.stderr)
    }
}

fn pw_dump() -> Result<Vec<Value>, String> {
    let o = run("pw-dump", &[]);
    if !o.ok {
        return Err(o.stderr);
    }
    serde_json::from_str::<Vec<Value>>(&o.stdout).map_err(|e| format!("Could not read pw-dump output: {e}"))
}

fn node_props(o: &Value) -> Option<&serde_json::Map<String, Value>> {
    if o.get("type")?.as_str()? != "PipeWire:Interface:Node" {
        return None;
    }
    o.get("info")?.get("props")?.as_object()
}

fn prop<'a>(p: &'a serde_json::Map<String, Value>, key: &str) -> &'a str {
    p.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Audio sinks and sources, excluding the ones created by this program.
pub fn devices() -> Result<Vec<Device>, String> {
    let mut list = Vec::new();
    for o in pw_dump()? {
        let Some(p) = node_props(&o) else { continue };
        let class = prop(p, "media.class");
        let is_sink = class == "Audio/Sink";
        if !is_sink && class != "Audio/Source" && class != "Audio/Source/Virtual" {
            continue;
        }
        let name = prop(p, "node.name").to_string();
        if name.starts_with("pwfx.") {
            continue;
        }
        let mut description = prop(p, "node.description").to_string();
        if description.is_empty() {
            description = prop(p, "node.nick").to_string();
        }
        if description.is_empty() {
            description = name.clone();
        }
        list.push(Device { name, description, is_sink });
    }
    list.sort_by_key(|d| d.description.to_lowercase());
    Ok(list)
}

/// Makes the node with this node.name the default sink or source.
pub fn set_default(node_name: &str) -> Result<(), String> {
    for o in pw_dump()? {
        let Some(p) = node_props(&o) else { continue };
        if prop(p, "node.name") != node_name {
            continue;
        }
        let mut err = String::new();
        if find_executable("wpctl").is_some() {
            let id = o.get("id").and_then(Value::as_i64).unwrap_or(-1).to_string();
            let r = run("wpctl", &["set-default", &id]);
            if r.ok {
                return Ok(());
            }
            err = r.stderr;
        }
        if find_executable("pactl").is_some() {
            let cmd = if prop(p, "media.class") == "Audio/Sink" { "set-default-sink" } else { "set-default-source" };
            let r = run("pactl", &[cmd, node_name]);
            if r.ok {
                return Ok(());
            }
            err = r.stderr;
        }
        return Err(if err.is_empty() { "Neither wpctl nor pactl is installed.".into() } else { err });
    }
    Err(format!("{node_name} is not running. Activate the chain first."))
}

pub fn chain_conf_path(id: &str) -> PathBuf {
    config_dir().join("chains").join(format!("{id}.conf"))
}

fn unit_path() -> PathBuf {
    xdg_config_home().join("systemd/user/pwfx@.service")
}

fn unit_name(id: &str) -> String {
    format!("pwfx@{id}.service")
}

pub fn systemd_available() -> bool {
    find_executable("systemctl").is_some()
}

fn unit_text() -> String {
    let pw = find_executable("pipewire").unwrap_or_else(|| PathBuf::from("/usr/bin/pipewire"));
    // systemd treats % as a specifier, so escape it in paths.
    let esc = |p: &Path| p.to_string_lossy().replace('%', "%%");
    format!(
        "# Installed by pwfx\n\
         [Unit]\n\
         Description=PipeWire effect chain %i\n\
         After=pipewire.service pipewire-session-manager.service\n\
         BindsTo=pipewire.service\n\
         \n\
         [Service]\n\
         Type=simple\n\
         ExecStart=\"{}\" -c \"{}/%i.conf\"\n\
         Restart=on-failure\n\
         RestartSec=2\n\
         Slice=session.slice\n\
         \n\
         [Install]\n\
         WantedBy=pipewire.service\n",
        esc(&pw),
        esc(&config_dir().join("chains"))
    )
}

fn ensure_unit() -> Result<(), String> {
    let text = unit_text();
    if std::fs::read_to_string(unit_path()).ok().as_deref() == Some(text.as_str()) {
        return Ok(());
    }
    write_atomic(&unit_path(), text.as_bytes()).map_err(|e| format!("Could not write {}: {e}", unit_path().display()))?;
    if let Err(e) = systemctl(&["daemon-reload"]) {
        // Remove it so the next attempt writes it again and retries the reload.
        let _ = std::fs::remove_file(unit_path());
        return Err(e);
    }
    Ok(())
}

/// Writes the chain's config, then starts or stops its service.
pub fn apply(chain: &Chain) -> Result<(), String> {
    let path = chain_conf_path(&chain.id);
    write_atomic(&path, confgen::standalone(chain).as_bytes())
        .map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    if !systemd_available() {
        return Err(format!(
            "systemctl was not found. The configuration was written to {} but could not be started.",
            path.display()
        ));
    }
    ensure_unit()?;
    if !chain.enabled {
        return stop(chain);
    }
    let unit = unit_name(&chain.id);
    systemctl(&["enable", &unit])?;
    systemctl(&["restart", &unit])?;
    Ok(())
}

pub fn stop(chain: &Chain) -> Result<(), String> {
    if !systemd_available() {
        return Ok(());
    }
    systemctl(&["disable", "--now", &unit_name(&chain.id)]).map(|_| ())
}

pub fn remove(chain: &Chain) -> Result<(), String> {
    let r = stop(chain);
    let _ = std::fs::remove_file(chain_conf_path(&chain.id));
    r
}

/// True when the config on disk differs from what the chain would generate.
pub fn is_dirty(chain: &Chain) -> bool {
    std::fs::read_to_string(chain_conf_path(&chain.id)).ok() != Some(confgen::standalone(chain))
}

pub fn states(ids: &[String]) -> HashMap<String, State> {
    let mut out = HashMap::new();
    if ids.is_empty() || !systemd_available() {
        return out;
    }
    let mut args = vec!["--user".to_string(), "is-active".to_string()];
    args.extend(ids.iter().map(|i| unit_name(i)));
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    // is-active exits non-zero when any unit is inactive, so read stdout regardless.
    let o = run("systemctl", &refs);
    let lines: Vec<&str> = o.stdout.lines().collect();
    for (i, id) in ids.iter().enumerate() {
        let st = match lines.get(i).map(|s| s.trim()) {
            Some("active") => State::Active,
            Some("activating") | Some("reloading") => State::Activating,
            Some("failed") => State::Failed,
            Some("inactive") | Some("deactivating") => State::Inactive,
            _ => State::Unknown,
        };
        out.insert(id.clone(), st);
    }
    out
}

pub fn journal(id: &str, lines: usize) -> String {
    let n = lines.to_string();
    let unit = unit_name(id);
    let o = run("journalctl", &["--user", "-u", &unit, "-n", &n, "--no-pager", "-o", "short"]);
    if o.stdout.trim().is_empty() {
        o.stderr
    } else {
        o.stdout
    }
}
