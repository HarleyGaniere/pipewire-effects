//! Data model: effect chains and their effects, stored as JSON.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct EqBand {
    /// peaking, lowshelf, highshelf, lowpass, highpass, notch, bandpass, allpass
    #[serde(rename = "type")]
    pub kind: String,
    pub freq: f64,
    pub gain: f64,
    pub q: f64,
    pub enabled: bool,
}

impl Default for EqBand {
    fn default() -> Self {
        Self { kind: "peaking".into(), freq: 1000.0, gain: 0.0, q: 1.0, enabled: true }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ControlPort {
    pub name: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub has_range: bool,
    pub toggled: bool,
    pub integer: bool,
}

impl Default for ControlPort {
    fn default() -> Self {
        Self { name: String::new(), value: 0.0, min: 0.0, max: 1.0, has_range: false, toggled: false, integer: false }
    }
}

/// One effect. A flat struct keeps the JSON exchanged with QML simple; only the
/// fields that belong to `kind` are used.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Effect {
    /// eq, convolver, delay, gain, ladspa, lv2
    #[serde(rename = "type")]
    pub kind: String,
    pub enabled: bool,
    pub title: String,

    // Equalizer
    pub preamp: f64,
    pub bands: Vec<EqBand>,

    // Convolver
    pub file: String,
    pub ir_gain_db: f64,
    pub ir_delay: i64,
    pub ir_offset: i64,
    pub ir_length: i64,
    /// Map file channel N to speaker channel N (otherwise channel 0 everywhere).
    pub per_channel: bool,
    /// Channels in the file, 0 if unknown.
    pub file_channels: i64,

    // Delay
    pub delay_ms: f64,

    // Gain
    pub gain_db: f64,

    // LADSPA (library path + label) / LV2 (URI)
    pub plugin: String,
    pub label: String,
    pub plugin_name: String,
    pub audio_in: Vec<String>,
    pub audio_out: Vec<String>,
    pub controls: Vec<ControlPort>,
}

impl Default for Effect {
    fn default() -> Self {
        Self {
            kind: "eq".into(),
            enabled: true,
            title: String::new(),
            preamp: 0.0,
            bands: Vec::new(),
            file: String::new(),
            ir_gain_db: 0.0,
            ir_delay: 0,
            ir_offset: 0,
            ir_length: 0,
            per_channel: true,
            file_channels: 0,
            delay_ms: 0.0,
            gain_db: 0.0,
            plugin: String::new(),
            label: String::new(),
            plugin_name: String::new(),
            audio_in: Vec::new(),
            audio_out: Vec::new(),
            controls: Vec::new(),
        }
    }
}

pub const EFFECT_KINDS: [&str; 6] = ["eq", "convolver", "gain", "delay", "ladspa", "lv2"];

impl Effect {
    pub fn new(kind: &str) -> Self {
        let mut e = Effect { kind: kind.to_string(), ..Default::default() };
        if kind == "eq" {
            e.bands.push(EqBand::default());
        }
        e
    }

    pub fn type_name(kind: &str) -> &'static str {
        match kind {
            "eq" => "Equalizer",
            "convolver" => "Impulse response",
            "delay" => "Delay",
            "gain" => "Gain",
            "ladspa" => "LADSPA plugin",
            "lv2" => "LV2 plugin",
            _ => "Effect",
        }
    }

    pub fn display_name(&self) -> String {
        if !self.title.is_empty() {
            return self.title.clone();
        }
        if matches!(self.kind.as_str(), "ladspa" | "lv2") && !self.plugin_name.is_empty() {
            return self.plugin_name.clone();
        }
        Self::type_name(&self.kind).to_string()
    }

    pub fn summary(&self) -> String {
        match self.kind.as_str() {
            "eq" => {
                let n = self.bands.iter().filter(|b| b.enabled).count();
                let mut s = if n == 1 { "1 band".to_string() } else { format!("{n} bands") };
                if self.preamp != 0.0 {
                    s += &format!(", preamp {:.1} dB", self.preamp);
                }
                s
            }
            "convolver" => {
                if self.file.is_empty() {
                    "No file selected".into()
                } else {
                    file_name(&self.file)
                }
            }
            "delay" => format!("{:.2} ms", self.delay_ms),
            "gain" => format!("{:.1} dB", self.gain_db),
            "ladspa" if !self.plugin.is_empty() => format!("{} / {}", file_name(&self.plugin), self.label),
            "lv2" if !self.plugin.is_empty() => self.plugin.clone(),
            _ => "No plugin selected".into(),
        }
    }
}

fn file_name(p: &str) -> String {
    Path::new(p).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string())
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Chain {
    /// Immutable slug used for node and service names.
    pub id: String,
    /// Name shown in the volume applet.
    pub name: String,
    /// "output" (virtual sink) or "input" (virtual source).
    pub direction: String,
    /// node.name of the device; empty means the system default.
    pub target: String,
    /// mono, stereo, 5.1 or 7.1
    pub channels: String,
    pub enabled: bool,
    pub effects: Vec<Effect>,
}

impl Default for Chain {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            direction: "output".into(),
            target: String::new(),
            channels: "stereo".into(),
            enabled: false,
            effects: Vec::new(),
        }
    }
}

impl Chain {
    pub fn is_output(&self) -> bool {
        self.direction != "input"
    }

    pub fn positions(&self) -> &'static [&'static str] {
        match self.channels.as_str() {
            "mono" => &["MONO"],
            "5.1" => &["FL", "FR", "FC", "LFE", "RL", "RR"],
            "7.1" => &["FL", "FR", "FC", "LFE", "RL", "RR", "SL", "SR"],
            _ => &["FL", "FR"],
        }
    }

    pub fn node_name(&self) -> String {
        format!("pwfx.{}", self.id)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Store {
    pub version: u32,
    pub auto_apply: bool,
    pub chains: Vec<Chain>,
}

/// `$XDG_CONFIG_HOME` or `~/.config`. Inside Flatpak this is the host's
/// directory, not the sandbox's own: the chain configs and the systemd unit
/// are read by host processes.
pub fn xdg_config_home() -> PathBuf {
    let var = if crate::host::in_flatpak() { "HOST_XDG_CONFIG_HOME" } else { "XDG_CONFIG_HOME" };
    match std::env::var_os(var) {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"),
    }
}

pub fn config_dir() -> PathBuf {
    xdg_config_home().join("pwfx")
}

impl Store {
    pub fn path() -> PathBuf {
        config_dir().join("pwfx.json")
    }

    pub fn load() -> Store {
        std::fs::read(Self::path())
            .ok()
            .and_then(|d| serde_json::from_slice::<Store>(&d).ok())
            .map(|mut s| {
                s.chains.retain(|c| !c.id.is_empty());
                s
            })
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let mut s = self.clone();
        s.version = 1;
        let data = serde_json::to_vec_pretty(&s).map_err(std::io::Error::other)?;
        write_atomic(&Self::path(), &data)
    }
}

/// Writes a file through a temporary file and rename, creating parent folders.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp~");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

/// Turns a name into a unique, lowercase slug of `[a-z0-9-]`.
pub fn make_slug(name: &str, taken: &[String]) -> String {
    let mut s = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    let mut s = s.trim_matches('-').to_string();
    if s.is_empty() {
        s = "chain".into();
    }
    s.truncate(40);
    let s = s.trim_end_matches('-').to_string();
    let mut out = s.clone();
    let mut i = 2;
    while taken.contains(&out) {
        out = format!("{s}-{i}");
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(make_slug("My Headphones (HD 600)!", &[]), "my-headphones-hd-600");
        assert_eq!(make_slug("  ", &[]), "chain");
        assert_eq!(make_slug("a", &["a".into(), "a-2".into()]), "a-3");
    }

    #[test]
    fn json_roundtrip_and_defaults() {
        let c: Chain = serde_json::from_str(r#"{"id":"x","effects":[{"type":"gain","gainDb":-3}]}"#).unwrap();
        assert_eq!(c.channels, "stereo");
        assert!(c.is_output());
        assert!(c.effects[0].enabled);
        assert_eq!(c.effects[0].gain_db, -3.0);
        let back: Chain = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }
}
