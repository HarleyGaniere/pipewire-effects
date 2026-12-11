//! Generates PipeWire filter-chain configuration (SPA JSON) for a chain.

use crate::model::{Chain, Effect};
use std::fmt::Write;

fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn num(v: f64) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "0".into()
    }
}

#[derive(Clone, Debug, Default)]
struct Node {
    kind: &'static str,
    name: String,
    label: String,
    plugin: String,
    control: Vec<(String, f64)>,
    config: Vec<(String, String)>,
}

impl Node {
    fn builtin(label: &str) -> Self {
        Node { kind: "builtin", label: label.into(), ..Default::default() }
    }
}

#[derive(Default)]
struct Stage {
    nodes: Vec<Node>,
    links: Vec<(String, String)>,
    /// One port reference per channel.
    ins: Vec<String>,
    outs: Vec<String>,
}

fn port(node: &str, port: &str) -> String {
    format!("{node}:{port}")
}

/// A chain of single-in/single-out builtin nodes, duplicated per channel.
fn serial(prefix: &str, channels: usize, template: &[Node]) -> Stage {
    let mut st = Stage::default();
    if template.is_empty() {
        return st;
    }
    for c in 0..channels {
        let mut prev: Option<String> = None;
        for (i, t) in template.iter().enumerate() {
            let mut n = t.clone();
            n.name = format!("{prefix}_c{c}_{i}");
            match &prev {
                None => st.ins.push(port(&n.name, "In")),
                Some(p) => st.links.push((port(p, "Out"), port(&n.name, "In"))),
            }
            prev = Some(n.name.clone());
            st.nodes.push(n);
        }
        st.outs.push(port(prev.as_deref().unwrap_or_default(), "Out"));
    }
    st
}

/// A high shelf at 0 Hz is a flat gain in the PipeWire biquad implementation.
fn gain_node(db: f64) -> Node {
    let mut n = Node::builtin("bq_highshelf");
    n.control = vec![("Freq".into(), 0.0), ("Q".into(), 1.0), ("Gain".into(), db)];
    n
}

fn build_eq(e: &Effect, prefix: &str, ch: usize) -> Stage {
    let mut nodes = Vec::new();
    if e.preamp != 0.0 {
        nodes.push(gain_node(e.preamp));
    }
    for b in e.bands.iter().filter(|b| b.enabled) {
        let mut n = Node::builtin(&format!("bq_{}", b.kind));
        n.control = vec![("Freq".into(), b.freq), ("Q".into(), b.q), ("Gain".into(), b.gain)];
        nodes.push(n);
    }
    serial(prefix, ch, &nodes)
}

fn build_convolver(e: &Effect, prefix: &str, ch: usize) -> Stage {
    let mut st = Stage::default();
    if e.file.is_empty() {
        return st;
    }
    for c in 0..ch {
        let mut n = Node::builtin("convolver");
        n.name = format!("{prefix}_c{c}");
        let file_ch = if !e.per_channel {
            0
        } else if e.file_channels > 0 {
            c as i64 % e.file_channels
        } else {
            c as i64
        };
        n.config.push(("filename".into(), q(&e.file)));
        n.config.push(("channel".into(), file_ch.to_string()));
        n.config.push(("gain".into(), num(10f64.powf(e.ir_gain_db / 20.0))));
        if e.ir_delay > 0 {
            n.config.push(("delay".into(), e.ir_delay.to_string()));
        }
        if e.ir_offset > 0 {
            n.config.push(("offset".into(), e.ir_offset.to_string()));
        }
        if e.ir_length > 0 {
            n.config.push(("length".into(), e.ir_length.to_string()));
        }
        st.ins.push(port(&n.name, "In"));
        st.outs.push(port(&n.name, "Out"));
        st.nodes.push(n);
    }
    st
}

fn build_delay(e: &Effect, prefix: &str, ch: usize) -> Stage {
    if e.delay_ms <= 0.0 {
        return Stage::default();
    }
    let secs = e.delay_ms / 1000.0;
    let mut n = Node::builtin("delay");
    n.config.push(("max-delay".into(), num((secs * 2.0).ceil().max(1.0))));
    n.control.push(("Delay (s)".into(), secs));
    serial(prefix, ch, &[n])
}

fn build_gain(e: &Effect, prefix: &str, ch: usize) -> Stage {
    if e.gain_db == 0.0 {
        return Stage::default();
    }
    serial(prefix, ch, &[gain_node(e.gain_db)])
}

/// Plugins with N audio ports are instanced once per group of N channels.
fn build_plugin(e: &Effect, prefix: &str, ch: usize) -> Stage {
    let mut st = Stage::default();
    let width = e.audio_in.len().min(e.audio_out.len());
    if e.plugin.is_empty() || width == 0 {
        return st;
    }
    let lv2 = e.kind == "lv2";
    for i in 0..ch.div_ceil(width) {
        st.nodes.push(Node {
            kind: if lv2 { "lv2" } else { "ladspa" },
            name: format!("{prefix}_i{i}"),
            label: if lv2 { String::new() } else { e.label.clone() },
            plugin: e.plugin.clone(),
            control: e.controls.iter().map(|c| (c.name.clone(), c.value)).collect(),
            config: Vec::new(),
        });
    }
    for c in 0..ch {
        let node = format!("{prefix}_i{}", c / width);
        st.ins.push(port(&node, &e.audio_in[c % width]));
        st.outs.push(port(&node, &e.audio_out[c % width]));
    }
    st
}

fn build_effect(e: &Effect, prefix: &str, ch: usize) -> Stage {
    match e.kind.as_str() {
        "eq" => build_eq(e, prefix, ch),
        "convolver" => build_convolver(e, prefix, ch),
        "delay" => build_delay(e, prefix, ch),
        "gain" => build_gain(e, prefix, ch),
        "ladspa" | "lv2" => build_plugin(e, prefix, ch),
        _ => Stage::default(),
    }
}

fn graph(chain: &Chain) -> Stage {
    let ch = chain.positions().len();
    let mut all: Option<Stage> = None;
    for (i, e) in chain.effects.iter().enumerate().filter(|(_, e)| e.enabled) {
        let st = build_effect(e, &format!("fx{i}"), ch);
        if st.nodes.is_empty() {
            continue;
        }
        all = Some(match all {
            None => st,
            Some(mut a) => {
                for c in 0..ch {
                    a.links.push((a.outs[c].clone(), st.ins[c].clone()));
                }
                a.nodes.extend(st.nodes);
                a.links.extend(st.links);
                a.outs = st.outs;
                a
            }
        });
    }
    all.unwrap_or_else(|| serial("passthrough", ch, &[Node::builtin("copy")]))
}

fn module_args(chain: &Chain, i1: &str) -> String {
    let pos = chain.positions();
    let g = graph(chain);
    let i2 = format!("{i1}    ");
    let i3 = format!("{i2}    ");
    let i4 = format!("{i3}    ");
    let mut s = String::new();

    let _ = writeln!(s, "{i1}node.description = {}", q(&chain.name));
    let _ = writeln!(s, "{i1}media.name = {}", q(&chain.name));
    let _ = writeln!(s, "{i1}audio.channels = {}", pos.len());
    let _ = writeln!(s, "{i1}audio.position = [ {} ]", pos.join(" "));
    let _ = writeln!(s, "{i1}filter.graph = {{");
    let _ = writeln!(s, "{i2}nodes = [");
    for n in &g.nodes {
        let _ = writeln!(s, "{i3}{{");
        let _ = writeln!(s, "{i4}type = {}", n.kind);
        let _ = writeln!(s, "{i4}name = {}", q(&n.name));
        if !n.plugin.is_empty() {
            let _ = writeln!(s, "{i4}plugin = {}", q(&n.plugin));
        }
        if !n.label.is_empty() {
            let _ = writeln!(s, "{i4}label = {}", q(&n.label));
        }
        if !n.config.is_empty() {
            let kv: Vec<String> = n.config.iter().map(|(k, v)| format!("{} = {v}", q(k))).collect();
            let _ = writeln!(s, "{i4}config = {{ {} }}", kv.join(" "));
        }
        if !n.control.is_empty() {
            let kv: Vec<String> = n.control.iter().map(|(k, v)| format!("{} = {}", q(k), num(*v))).collect();
            let _ = writeln!(s, "{i4}control = {{ {} }}", kv.join(" "));
        }
        let _ = writeln!(s, "{i3}}}");
    }
    let _ = writeln!(s, "{i2}]");
    let _ = writeln!(s, "{i2}links = [");
    for (o, i) in &g.links {
        let _ = writeln!(s, "{i3}{{ output = {} input = {} }}", q(o), q(i));
    }
    let _ = writeln!(s, "{i2}]");
    let list = |v: &[String]| v.iter().map(|x| q(x)).collect::<Vec<_>>().join(" ");
    let _ = writeln!(s, "{i2}inputs = [ {} ]", list(&g.ins));
    let _ = writeln!(s, "{i2}outputs = [ {} ]", list(&g.outs));
    let _ = writeln!(s, "{i1}}}");

    let name = chain.node_name();
    let target = if chain.target.is_empty() {
        String::new()
    } else {
        format!("{i2}target.object = {}\n", q(&chain.target))
    };
    let stream = |suffix: &str, what: &str| {
        format!(
            "{i2}node.name = {}\n{i2}node.description = {}\n{i2}node.passive = true\n{i2}stream.dont-remix = true\n{target}",
            q(&format!("{name}.{suffix}")),
            q(&format!("{} ({what})", chain.name))
        )
    };
    let device = |class: &str| {
        format!(
            "{i2}node.name = {}\n{i2}node.description = {}\n{i2}media.class = {class}\n",
            q(&name),
            q(&chain.name)
        )
    };
    let (capture, playback) = if chain.is_output() {
        (device("Audio/Sink"), stream("output", "output"))
    } else {
        (stream("input", "input"), device("Audio/Source"))
    };
    let _ = write!(s, "{i1}capture.props = {{\n{capture}{i1}}}\n");
    let _ = write!(s, "{i1}playback.props = {{\n{playback}{i1}}}\n");
    s
}

fn module_entry(chain: &Chain) -> String {
    format!(
        "    {{ name = libpipewire-module-filter-chain\n        flags = [ nofail ]\n        args = {{\n{}        }}\n    }}\n",
        module_args(chain, "            ")
    )
}

fn header(chain: &Chain) -> String {
    format!(
        "# Generated by pwfx for \"{}\". Changes made here are overwritten.\n\n",
        chain.name.replace('\n', " ")
    )
}

/// A complete config, run with `pipewire -c <file>`.
pub fn standalone(chain: &Chain) -> String {
    let mut s = header(chain);
    s += "context.properties = {\n    log.level = 0\n}\n\n";
    s += "context.spa-libs = {\n    audio.convert.* = audioconvert/libspa-audioconvert\n    support.*       = support/libspa-support\n}\n\n";
    s += "context.modules = [\n";
    s += "    { name = libpipewire-module-rt\n        args = { nice.level = -11 }\n        flags = [ ifexists nofail ]\n    }\n";
    s += "    { name = libpipewire-module-protocol-native }\n";
    s += "    { name = libpipewire-module-client-node }\n";
    s += "    { name = libpipewire-module-adapter }\n";
    s += &module_entry(chain);
    s += "]\n";
    s
}

/// Only the filter-chain module, for `~/.config/pipewire/pipewire.conf.d/`.
pub fn drop_in(chain: &Chain) -> String {
    format!("{}context.modules = [\n{}]\n", header(chain), module_entry(chain))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EqBand, Effect};

    fn chain() -> Chain {
        Chain { id: "t".into(), name: "T \"q\"".into(), ..Default::default() }
    }

    #[test]
    fn empty_chain_is_passthrough() {
        let mut c = chain();
        c.channels = "5.1".into();
        let g = graph(&c);
        assert_eq!(g.nodes.len(), 6);
        assert_eq!(g.ins.len(), 6);
        assert!(g.nodes.iter().all(|n| n.label == "copy"));
    }

    #[test]
    fn effects_are_linked_per_channel() {
        let mut c = chain();
        let mut eq = Effect::new("eq");
        eq.preamp = -3.0;
        eq.bands.push(EqBand { kind: "lowshelf".into(), freq: 100.0, gain: 4.0, q: 0.7, enabled: true });
        eq.bands.push(EqBand { enabled: false, ..Default::default() });
        c.effects.push(eq);
        let mut cv = Effect::new("convolver");
        cv.file = "/ir.wav".into();
        cv.file_channels = 2;
        c.effects.push(cv);
        let mut off = Effect::new("gain");
        off.gain_db = 3.0;
        off.enabled = false;
        c.effects.push(off);

        let g = graph(&c);
        // preamp + 2 enabled bands per channel + one convolver per channel
        assert_eq!(g.nodes.len(), 2 * 3 + 2);
        assert_eq!(g.ins, vec!["fx0_c0_0:In", "fx0_c1_0:In"]);
        assert_eq!(g.outs, vec!["fx1_c0:Out", "fx1_c1:Out"]);
        assert!(g.links.contains(&("fx0_c1_2:Out".into(), "fx1_c1:In".into())));
        let conv: Vec<_> = g.nodes.iter().filter(|n| n.label == "convolver").collect();
        assert_eq!(conv[1].config[1], ("channel".into(), "1".into()));
    }

    #[test]
    fn stereo_plugin_instances() {
        let mut c = chain();
        c.channels = "5.1".into();
        let mut p = Effect::new("ladspa");
        p.plugin = "/usr/lib/ladspa/sc4_1882.so".into();
        p.label = "sc4".into();
        p.audio_in = vec!["L in".into(), "R in".into()];
        p.audio_out = vec!["L out".into(), "R out".into()];
        c.effects.push(p);
        let g = graph(&c);
        assert_eq!(g.nodes.len(), 3);
        assert_eq!(g.ins[5], "fx0_i2:R in");
    }

    #[test]
    fn input_chain_props_and_quoting() {
        let mut c = chain();
        c.direction = "input".into();
        c.target = "alsa_input.mic".into();
        let s = standalone(&c);
        assert!(s.contains("node.description = \"T \\\"q\\\"\""));
        assert!(s.contains("node.name = \"pwfx.t.input\""));
        assert!(s.contains("target.object = \"alsa_input.mic\""));
        assert!(s.contains("media.class = Audio/Source"));
    }
}
