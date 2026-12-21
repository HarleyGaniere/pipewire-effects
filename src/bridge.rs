//! The `Backend` QObject used by the QML user interface.
//!
//! Data crosses into QML as JSON strings: QML parses them with `JSON.parse`
//! and sends edits back through the invokables below.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(QString, chains_json, READ, NOTIFY)]
        #[qproperty(QString, devices_json, READ, NOTIFY)]
        #[qproperty(bool, auto_apply, READ, WRITE = set_auto_apply_saved, NOTIFY)]
        type Backend = super::BackendRust;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        fn set_auto_apply_saved(self: Pin<&mut Backend>, value: bool);

        #[qsignal]
        fn show_message(self: Pin<&mut Backend>, title: QString, text: QString, details: QString);
        #[qsignal]
        fn status(self: Pin<&mut Backend>, text: QString);

        #[qinvokable]
        fn refresh_all(self: Pin<&mut Backend>);
        #[qinvokable]
        fn refresh_devices(self: Pin<&mut Backend>);
        #[qinvokable]
        fn poll_states(self: Pin<&mut Backend>);

        #[qinvokable]
        fn add_chain(self: Pin<&mut Backend>, direction: &QString, name: &QString) -> i32;
        #[qinvokable]
        fn remove_chain(self: Pin<&mut Backend>, index: i32);
        #[qinvokable]
        fn duplicate_chain(self: Pin<&mut Backend>, index: i32) -> i32;
        #[qinvokable]
        fn set_chain_field(self: Pin<&mut Backend>, index: i32, key: &QString, value: &QString);

        #[qinvokable]
        fn add_effect(self: Pin<&mut Backend>, chain: i32, kind: &QString) -> i32;
        #[qinvokable]
        fn remove_effect(self: Pin<&mut Backend>, chain: i32, effect: i32);
        #[qinvokable]
        fn move_effect(self: Pin<&mut Backend>, chain: i32, from: i32, to: i32);
        #[qinvokable]
        fn set_effect_enabled(self: Pin<&mut Backend>, chain: i32, effect: i32, enabled: bool);
        #[qinvokable]
        fn set_effect_title(self: Pin<&mut Backend>, chain: i32, effect: i32, title: &QString);
        #[qinvokable]
        fn effect_json(self: &Backend, chain: i32, effect: i32) -> QString;
        #[qinvokable]
        fn update_effect(self: Pin<&mut Backend>, chain: i32, effect: i32, json: &QString);

        #[qinvokable]
        fn apply(self: Pin<&mut Backend>, chain: i32) -> bool;
        #[qinvokable]
        fn set_active(self: Pin<&mut Backend>, chain: i32, active: bool);
        #[qinvokable]
        fn make_default(self: Pin<&mut Backend>, chain: i32);
        #[qinvokable]
        fn config_text(self: &Backend, chain: i32) -> QString;
        #[qinvokable]
        fn save_drop_in(self: Pin<&mut Backend>, chain: i32, url: &QString);
        #[qinvokable]
        fn service_log(self: &Backend, chain: i32) -> QString;
        #[qinvokable]
        fn config_path(self: &Backend, chain: i32) -> QString;

        #[qinvokable]
        fn scan_plugins(self: &Backend, lv2: bool) -> QString;
        #[qinvokable]
        fn lv2_details(self: &Backend, uri: &QString) -> QString;
        #[qinvokable]
        fn plugin_defaults(self: &Backend, kind: &QString, plugin: &QString, label: &QString) -> QString;
        #[qinvokable]
        fn plugin_help(self: &Backend, lv2: bool) -> QString;

        #[qinvokable]
        fn import_eq(self: &Backend, url: &QString) -> QString;
        #[qinvokable]
        fn export_eq(self: Pin<&mut Backend>, url: &QString, json: &QString);
        #[qinvokable]
        fn eq_response(self: &Backend, json: &QString, selected: i32, samples: i32) -> QString;

        #[qinvokable]
        fn audio_file_channels(self: &Backend, path: &QString) -> i32;
        #[qinvokable]
        fn url_to_path(self: &Backend, url: &QString) -> QString;
        #[qinvokable]
        fn file_exists(self: &Backend, path: &QString) -> bool;
        #[qinvokable]
        fn open_config_dir(self: &Backend);
        #[qinvokable]
        fn config_dir(self: &Backend) -> QString;
    }
}

use crate::model::{config_dir, make_slug, Chain, Effect, EqBand, Store};
use crate::pipewire::{self, Device, State};
use crate::{confgen, eq, host, plugins};
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;

pub struct BackendRust {
    chains_json: QString,
    devices_json: QString,
    auto_apply: bool,
    store: Store,
    devices: Vec<Device>,
    states: HashMap<String, State>,
}

impl Default for BackendRust {
    fn default() -> Self {
        let store = Store::load();
        Self {
            chains_json: QString::from("[]"),
            devices_json: QString::from("[]"),
            auto_apply: store.auto_apply,
            store,
            devices: Vec::new(),
            states: HashMap::new(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EffectView {
    kind: String,
    name: String,
    summary: String,
    type_name: &'static str,
    title: String,
    enabled: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChainView<'a> {
    id: &'a str,
    name: &'a str,
    direction: &'a str,
    target: &'a str,
    channels: &'a str,
    enabled: bool,
    node_name: String,
    state: &'static str,
    dirty: bool,
    target_name: String,
    effects: Vec<EffectView>,
}

fn idx(i: i32) -> Option<usize> {
    usize::try_from(i).ok()
}

fn qs(s: impl AsRef<str>) -> QString {
    QString::from(s.as_ref())
}

/// Turns a `file://` URL from a QML file dialog into a local path.
pub fn url_to_path(url: &str) -> String {
    let rest = match url.strip_prefix("file://") {
        Some(r) => r,
        None => return url.to_string(),
    };
    // file://host/path: keep only the path
    let rest = if rest.starts_with('/') { rest } else { rest.find('/').map(|i| &rest[i..]).unwrap_or(rest) };
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(b) = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl BackendRust {
    fn chain(&self, i: i32) -> Option<&Chain> {
        idx(i).and_then(|i| self.store.chains.get(i))
    }

    fn chain_mut(&mut self, i: i32) -> Option<&mut Chain> {
        idx(i).and_then(|i| self.store.chains.get_mut(i))
    }

    fn effect_mut(&mut self, c: i32, e: i32) -> Option<&mut Effect> {
        let e = idx(e)?;
        self.chain_mut(c)?.effects.get_mut(e)
    }

    fn view_json(&self) -> String {
        let views: Vec<ChainView> = self
            .store
            .chains
            .iter()
            .map(|c| {
                let target_name = if c.target.is_empty() {
                    String::new()
                } else {
                    self.devices
                        .iter()
                        .find(|d| d.name == c.target)
                        .map(|d| d.description.clone())
                        .unwrap_or_else(|| c.target.clone())
                };
                ChainView {
                    id: &c.id,
                    name: &c.name,
                    direction: &c.direction,
                    target: &c.target,
                    channels: &c.channels,
                    enabled: c.enabled,
                    node_name: c.node_name(),
                    state: self.states.get(&c.id).copied().unwrap_or(State::Unknown).as_str(),
                    dirty: pipewire::is_dirty(c),
                    target_name,
                    effects: c
                        .effects
                        .iter()
                        .map(|e| EffectView {
                            kind: e.kind.clone(),
                            name: e.display_name(),
                            summary: e.summary(),
                            type_name: Effect::type_name(&e.kind),
                            title: e.title.clone(),
                            enabled: e.enabled,
                        })
                        .collect(),
                }
            })
            .collect();
        serde_json::to_string(&views).unwrap_or_else(|_| "[]".into())
    }
}

impl qobject::Backend {
    /// Saves the store and republishes the chain list to QML.
    fn changed(mut self: Pin<&mut Self>) {
        if let Err(e) = self.rust().store.save() {
            self.as_mut().status(qs(format!("Could not save {}: {e}", Store::path().display())));
        }
        self.publish();
    }

    fn publish(mut self: Pin<&mut Self>) {
        let json = qs(self.rust().view_json());
        if json != self.rust().chains_json {
            self.as_mut().rust_mut().get_mut().chains_json = json;
            self.as_mut().chains_json_changed();
        }
    }

    fn message(self: Pin<&mut Self>, title: &str, text: &str, details: &str) {
        self.show_message(qs(title), qs(text), qs(details));
    }

    fn set_auto_apply_saved(mut self: Pin<&mut Self>, value: bool) {
        if self.rust().auto_apply == value {
            return;
        }
        {
            let r = self.as_mut().rust_mut().get_mut();
            r.auto_apply = value;
            r.store.auto_apply = value;
            let _ = r.store.save();
        }
        self.as_mut().auto_apply_changed();
    }

    fn refresh_all(mut self: Pin<&mut Self>) {
        self.as_mut().refresh_devices();
        self.as_mut().poll_states();
        if !host::has("pipewire") {
            self.as_mut().status(qs("The pipewire executable was not found."));
        } else if !pipewire::systemd_available() {
            self.as_mut().status(qs("systemctl was not found; chains cannot be started automatically."));
        }
    }

    fn refresh_devices(mut self: Pin<&mut Self>) {
        match pipewire::devices() {
            Ok(d) => self.as_mut().rust_mut().get_mut().devices = d,
            Err(e) => self.as_mut().status(qs(format!("Could not list devices: {e}"))),
        }
        let json = qs(serde_json::to_string(&self.rust().devices).unwrap_or_else(|_| "[]".into()));
        self.as_mut().rust_mut().get_mut().devices_json = json;
        self.as_mut().devices_json_changed();
        self.publish();
    }

    fn poll_states(mut self: Pin<&mut Self>) {
        let ids: Vec<String> = self.rust().store.chains.iter().map(|c| c.id.clone()).collect();
        self.as_mut().rust_mut().get_mut().states = pipewire::states(&ids);
        self.publish();
    }

    fn add_chain(mut self: Pin<&mut Self>, direction: &QString, name: &QString) -> i32 {
        let name = name.to_string().trim().to_string();
        let index = {
            let r = self.as_mut().rust_mut().get_mut();
            let taken: Vec<String> = r.store.chains.iter().map(|c| c.id.clone()).collect();
            let mut c = Chain {
                id: make_slug(&name, &taken),
                name: if name.is_empty() { "Effects".into() } else { name },
                direction: if direction.to_string() == "input" { "input".into() } else { "output".into() },
                ..Default::default()
            };
            c.effects.push(Effect::new("eq"));
            r.store.chains.push(c);
            r.store.chains.len() as i32 - 1
        };
        self.changed();
        index
    }

    fn remove_chain(mut self: Pin<&mut Self>, index: i32) {
        let Some(chain) = self.rust().chain(index).cloned() else { return };
        if let Err(e) = pipewire::remove(&chain) {
            self.as_mut().status(qs(e));
        }
        self.as_mut().rust_mut().get_mut().store.chains.remove(index as usize);
        self.changed();
    }

    fn duplicate_chain(mut self: Pin<&mut Self>, index: i32) -> i32 {
        let Some(src) = self.rust().chain(index).cloned() else { return -1 };
        let new_index = {
            let r = self.as_mut().rust_mut().get_mut();
            let taken: Vec<String> = r.store.chains.iter().map(|c| c.id.clone()).collect();
            let mut c = src;
            c.name = format!("{} (copy)", c.name);
            c.id = make_slug(&c.name, &taken);
            c.enabled = false;
            r.store.chains.push(c);
            r.store.chains.len() as i32 - 1
        };
        self.changed();
        new_index
    }

    fn set_chain_field(mut self: Pin<&mut Self>, index: i32, key: &QString, value: &QString) {
        let (key, value) = (key.to_string(), value.to_string());
        {
            let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(index) else { return };
            match key.as_str() {
                "name" if !value.trim().is_empty() => c.name = value.trim().to_string(),
                "direction" => {
                    let dir = if value == "input" { "input" } else { "output" };
                    if c.direction != dir {
                        c.direction = dir.into();
                        c.target.clear();
                    }
                }
                "target" => c.target = value,
                "channels" => c.channels = value,
                _ => return,
            }
        }
        self.changed();
    }

    fn add_effect(mut self: Pin<&mut Self>, chain: i32, kind: &QString) -> i32 {
        let kind = kind.to_string();
        if !crate::model::EFFECT_KINDS.contains(&kind.as_str()) {
            return -1;
        }
        let index = {
            let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(chain) else { return -1 };
            c.effects.push(Effect::new(&kind));
            c.effects.len() as i32 - 1
        };
        self.changed();
        index
    }

    fn remove_effect(mut self: Pin<&mut Self>, chain: i32, effect: i32) {
        {
            let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(chain) else { return };
            match idx(effect) {
                Some(e) if e < c.effects.len() => {
                    c.effects.remove(e);
                }
                _ => return,
            }
        }
        self.changed();
    }

    fn move_effect(mut self: Pin<&mut Self>, chain: i32, from: i32, to: i32) {
        {
            let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(chain) else { return };
            let (Some(f), Some(t)) = (idx(from), idx(to)) else { return };
            if f >= c.effects.len() || t >= c.effects.len() || f == t {
                return;
            }
            let e = c.effects.remove(f);
            c.effects.insert(t, e);
        }
        self.changed();
    }

    fn set_effect_enabled(mut self: Pin<&mut Self>, chain: i32, effect: i32, enabled: bool) {
        {
            let Some(e) = self.as_mut().rust_mut().get_mut().effect_mut(chain, effect) else { return };
            e.enabled = enabled;
        }
        self.changed();
    }

    fn set_effect_title(mut self: Pin<&mut Self>, chain: i32, effect: i32, title: &QString) {
        {
            let Some(e) = self.as_mut().rust_mut().get_mut().effect_mut(chain, effect) else { return };
            e.title = title.to_string().trim().to_string();
        }
        self.changed();
    }

    fn effect_json(&self, chain: i32, effect: i32) -> QString {
        let e = self.rust().chain(chain).and_then(|c| idx(effect).and_then(|i| c.effects.get(i)));
        qs(e.map(|e| serde_json::to_string(e).unwrap_or_default()).unwrap_or_else(|| "null".into()))
    }

    /// Replaces an effect's settings. The title and enabled flag are kept: they are
    /// edited separately from the chain page.
    fn update_effect(mut self: Pin<&mut Self>, chain: i32, effect: i32, json: &QString) {
        let Ok(mut new) = serde_json::from_str::<Effect>(&json.to_string()) else {
            self.status(qs("Invalid effect data"));
            return;
        };
        {
            let Some(e) = self.as_mut().rust_mut().get_mut().effect_mut(chain, effect) else { return };
            new.kind = e.kind.clone();
            new.title = e.title.clone();
            new.enabled = e.enabled;
            *e = new;
        }
        self.changed();
    }

    fn apply(mut self: Pin<&mut Self>, chain: i32) -> bool {
        let Some(c) = self.rust().chain(chain).cloned() else { return false };
        let _ = self.rust().store.save();
        let ok = match pipewire::apply(&c) {
            Ok(()) => {
                let msg = if c.enabled { format!("“{}” restarted.", c.name) } else { format!("“{}” stopped.", c.name) };
                self.as_mut().status(qs(msg));
                true
            }
            Err(e) => {
                let log = pipewire::journal(&c.id, 30);
                self.as_mut().message("Could not apply", &format!("“{}” could not be applied.\n\n{e}", c.name), &log);
                false
            }
        };
        self.poll_states();
        ok
    }

    fn set_active(mut self: Pin<&mut Self>, chain: i32, active: bool) {
        {
            let Some(c) = self.as_mut().rust_mut().get_mut().chain_mut(chain) else { return };
            if c.enabled == active {
                return;
            }
            c.enabled = active;
        }
        self.as_mut().changed();
        self.apply(chain);
    }

    fn make_default(mut self: Pin<&mut Self>, chain: i32) {
        let Some(c) = self.rust().chain(chain).cloned() else { return };
        match pipewire::set_default(&c.node_name()) {
            Ok(()) => self.as_mut().status(qs(format!("“{}” is now the default device.", c.name))),
            Err(e) => self.as_mut().message("Make Default", &e, ""),
        }
    }

    fn config_text(&self, chain: i32) -> QString {
        qs(self.rust().chain(chain).map(confgen::standalone).unwrap_or_default())
    }

    fn config_path(&self, chain: i32) -> QString {
        qs(self
            .rust()
            .chain(chain)
            .map(|c| pipewire::chain_conf_path(&c.id).display().to_string())
            .unwrap_or_default())
    }

    fn save_drop_in(self: Pin<&mut Self>, chain: i32, url: &QString) {
        let Some(c) = self.rust().chain(chain).cloned() else { return };
        let path = url_to_path(&url.to_string());
        match crate::model::write_atomic(Path::new(&path), confgen::drop_in(&c).as_bytes()) {
            Ok(()) => self.status(qs(format!("Saved {path}"))),
            Err(e) => self.message("Save failed", &format!("Could not write {path}: {e}"), ""),
        }
    }

    fn service_log(&self, chain: i32) -> QString {
        qs(self.rust().chain(chain).map(|c| pipewire::journal(&c.id, 200)).unwrap_or_default())
    }

    fn scan_plugins(&self, lv2: bool) -> QString {
        let list = if lv2 { plugins::scan_lv2() } else { plugins::scan_ladspa() };
        qs(serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()))
    }

    fn lv2_details(&self, uri: &QString) -> QString {
        let v = match plugins::lv2_details(&uri.to_string()) {
            Ok(info) => json!({ "ok": true, "info": info }),
            Err(e) => json!({ "ok": false, "error": e }),
        };
        qs(v.to_string())
    }

    fn plugin_defaults(&self, kind: &QString, plugin: &QString, label: &QString) -> QString {
        let (plugin, label) = (plugin.to_string(), label.to_string());
        let controls = if kind.to_string() == "lv2" {
            plugins::lv2_details(&plugin).map(|i| i.controls).unwrap_or_default()
        } else {
            plugins::ladspa_file(Path::new(&plugin))
                .unwrap_or_default()
                .into_iter()
                .find(|i| i.label == label)
                .map(|i| i.controls)
                .unwrap_or_default()
        };
        qs(serde_json::to_string(&controls).unwrap_or_else(|_| "[]".into()))
    }

    fn plugin_help(&self, lv2: bool) -> QString {
        let s = if lv2 && !plugins::lv2_available() {
            "The lv2ls and lv2info tools were not found. Install the lilv utilities (package lilv-utils or lilv) \
             to browse LV2 plugins, or enter the plugin URI and ports by hand."
                .to_string()
        } else if lv2 {
            "No LV2 plugins were found.".to_string()
        } else {
            let dirs: Vec<String> = plugins::ladspa_dirs().iter().map(|d| d.display().to_string()).collect();
            format!(
                "No LADSPA plugins were found in:\n{}\n\nSet LADSPA_PATH to add more folders.",
                if dirs.is_empty() { "(no plugin folders exist)".into() } else { dirs.join("\n") }
            )
        };
        qs(s)
    }

    fn import_eq(&self, url: &QString) -> QString {
        let path = url_to_path(&url.to_string());
        let v = match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| eq::parse_apo(&t)) {
            Ok((bands, preamp, skipped)) => json!({
                "ok": true,
                "bands": bands,
                "preamp": preamp,
                "message": if skipped > 0 { format!("Skipped filter lines with an unsupported type: {skipped}") } else { String::new() },
            }),
            Err(e) => json!({ "ok": false, "message": e }),
        };
        qs(v.to_string())
    }

    fn export_eq(mut self: Pin<&mut Self>, url: &QString, json: &QString) {
        let path = url_to_path(&url.to_string());
        let Ok(e) = serde_json::from_str::<Effect>(&json.to_string()) else { return };
        match crate::model::write_atomic(Path::new(&path), eq::to_apo(&e.bands, e.preamp).as_bytes()) {
            Ok(()) => self.status(qs(format!("Saved {path}"))),
            Err(err) => self.as_mut().message("Export failed", &format!("Could not write {path}: {err}"), ""),
        }
    }

    fn eq_response(&self, json: &QString, selected: i32, samples: i32) -> QString {
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        struct Input {
            preamp: f64,
            bands: Vec<EqBand>,
        }
        let input: Input = serde_json::from_str(&json.to_string()).unwrap_or_default();
        let r = eq::response(&input.bands, input.preamp, selected, samples.max(16) as usize);
        let handles: Vec<serde_json::Value> = r
            .handles
            .iter()
            .map(|(f, db)| if db.is_finite() { json!({ "freq": f, "db": db }) } else { serde_json::Value::Null })
            .collect();
        qs(json!({ "total": r.total, "selected": r.selected, "handles": handles }).to_string())
    }

    fn audio_file_channels(&self, path: &QString) -> i32 {
        plugins::audio_file_channels(&host::to_sandbox(Path::new(&path.to_string()))) as i32
    }

    fn url_to_path(&self, url: &QString) -> QString {
        qs(url_to_path(&url.to_string()))
    }

    fn file_exists(&self, path: &QString) -> bool {
        host::to_sandbox(Path::new(&path.to_string())).exists()
    }

    fn open_config_dir(&self) {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = host::command("xdg-open").arg(&dir).spawn();
    }

    fn config_dir(&self) -> QString {
        qs(config_dir().display().to_string())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn urls() {
        assert_eq!(super::url_to_path("file:///home/me/My%20IR.wav"), "/home/me/My IR.wav");
        assert_eq!(super::url_to_path("/plain/path"), "/plain/path");
        assert_eq!(super::url_to_path("file:///a%2"), "/a%2");
    }
}
