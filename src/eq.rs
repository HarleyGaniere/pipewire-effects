//! Equalizer math (frequency response for the graph) and EqualizerAPO / AutoEq file support.

use crate::model::EqBand;
use std::f64::consts::PI;

const RATE: f64 = 48000.0;
pub const F_MIN: f64 = 20.0;
pub const F_MAX: f64 = 20000.0;

/// Magnitude response of one band in dB at `f` Hz, using the RBJ biquad formulas
/// that PipeWire's builtin filters are based on.
pub fn band_response(b: &EqBand, f: f64) -> f64 {
    let nyq = RATE / 2.0;
    let a = 10f64.powf(b.gain / 40.0);
    if b.freq <= 0.0 || b.freq >= nyq {
        let low = b.freq <= 0.0;
        return match b.kind.as_str() {
            "highshelf" if low => b.gain,
            "lowshelf" if !low => b.gain,
            _ => 0.0,
        };
    }
    let w0 = 2.0 * PI * b.freq / RATE;
    let cw = w0.cos();
    let alpha = w0.sin() / (2.0 * b.q.max(1e-3));
    let sa = 2.0 * a.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = match b.kind.as_str() {
        "peaking" => (1.0 + alpha * a, -2.0 * cw, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cw, 1.0 - alpha / a),
        "lowshelf" => (
            a * ((a + 1.0) - (a - 1.0) * cw + sa),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cw),
            a * ((a + 1.0) - (a - 1.0) * cw - sa),
            (a + 1.0) + (a - 1.0) * cw + sa,
            -2.0 * ((a - 1.0) + (a + 1.0) * cw),
            (a + 1.0) + (a - 1.0) * cw - sa,
        ),
        "highshelf" => (
            a * ((a + 1.0) + (a - 1.0) * cw + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cw),
            a * ((a + 1.0) + (a - 1.0) * cw - sa),
            (a + 1.0) - (a - 1.0) * cw + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * cw),
            (a + 1.0) - (a - 1.0) * cw - sa,
        ),
        "lowpass" => ((1.0 - cw) / 2.0, 1.0 - cw, (1.0 - cw) / 2.0, 1.0 + alpha, -2.0 * cw, 1.0 - alpha),
        "highpass" => ((1.0 + cw) / 2.0, -(1.0 + cw), (1.0 + cw) / 2.0, 1.0 + alpha, -2.0 * cw, 1.0 - alpha),
        "bandpass" => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cw, 1.0 - alpha),
        "notch" => (1.0, -2.0 * cw, 1.0, 1.0 + alpha, -2.0 * cw, 1.0 - alpha),
        _ => return 0.0, // allpass: flat magnitude
    };
    // |H(e^jw)| with z^-1 = cos(w) - j sin(w)
    let w = 2.0 * PI * f / RATE;
    let (c1, s1, c2, s2) = (w.cos(), -w.sin(), (2.0 * w).cos(), -(2.0 * w).sin());
    let nr = b0 + b1 * c1 + b2 * c2;
    let ni = b1 * s1 + b2 * s2;
    let dr = a0 + a1 * c1 + a2 * c2;
    let di = a1 * s1 + a2 * s2;
    let mag = ((nr * nr + ni * ni) / (dr * dr + di * di)).sqrt();
    20.0 * mag.max(1e-9).log10()
}

/// Frequency of graph sample `i` of `n`, log-spaced between 20 Hz and 20 kHz.
pub fn freq_at(i: usize, n: usize) -> f64 {
    F_MIN * (F_MAX / F_MIN).powf(i as f64 / (n.max(2) - 1) as f64)
}

pub struct Response {
    pub total: Vec<f64>,
    pub selected: Vec<f64>,
    /// (frequency, total dB at that frequency) for each band; NaN dB if disabled or off-graph.
    pub handles: Vec<(f64, f64)>,
}

pub fn response(bands: &[EqBand], preamp: f64, selected: i32, samples: usize) -> Response {
    let n = samples.clamp(16, 4096);
    let total_at = |f: f64| preamp + bands.iter().filter(|b| b.enabled).map(|b| band_response(b, f)).sum::<f64>();
    let total = (0..n).map(|i| total_at(freq_at(i, n))).collect();
    let selected = match usize::try_from(selected).ok().and_then(|i| bands.get(i)) {
        Some(b) if b.enabled => (0..n).map(|i| band_response(b, freq_at(i, n))).collect(),
        _ => Vec::new(),
    };
    let handles = bands
        .iter()
        .map(|b| {
            let visible = b.enabled && (F_MIN..=F_MAX).contains(&b.freq);
            (b.freq, if visible { total_at(b.freq) } else { f64::NAN })
        })
        .collect();
    Response { total, selected, handles }
}

/// Parses an EqualizerAPO / AutoEq parametric EQ file.
/// Returns the bands, the preamp and the number of skipped filter lines.
pub fn parse_apo(text: &str) -> Result<(Vec<EqBand>, f64, usize), String> {
    let mut bands = Vec::new();
    let mut preamp = 0.0;
    let mut skipped = 0;
    let lower = |s: &str| s.to_ascii_lowercase();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let ll = lower(line);
        if let Some(rest) = ll.strip_prefix("preamp") {
            let rest = rest.trim_start().trim_start_matches(':');
            if let Some(v) = rest.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()) {
                preamp = v;
            }
            continue;
        }
        if !ll.starts_with("filter") {
            continue;
        }
        let Some((_, rest)) = line.split_once(':') else { continue };
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        let enabled = match lower(tokens[0]).as_str() {
            "on" => true,
            "off" => false,
            _ => continue,
        };
        let t = tokens[1].to_ascii_uppercase();
        let kind = match t.as_str() {
            "PK" | "PEQ" | "MODAL" => "peaking",
            _ if t.starts_with("LS") => "lowshelf",
            _ if t.starts_with("HS") => "highshelf",
            _ if t.starts_with("LP") => "lowpass",
            _ if t.starts_with("HP") => "highpass",
            "NO" => "notch",
            "BP" => "bandpass",
            "AP" => "allpass",
            _ => {
                skipped += 1;
                continue;
            }
        };
        let after = |key: &str| -> Option<(f64, Option<&str>)> {
            let i = tokens.iter().position(|x| x.eq_ignore_ascii_case(key))?;
            let v = tokens.get(i + 1)?.replace(',', ".").parse::<f64>().ok()?;
            Some((v, tokens.get(i + 2).copied()))
        };
        let Some((mut freq, unit)) = after("Fc") else {
            skipped += 1;
            continue;
        };
        if unit.is_some_and(|u| u.eq_ignore_ascii_case("khz")) {
            freq *= 1000.0;
        }
        let gain = after("Gain").map(|g| g.0).unwrap_or(0.0);
        let mut q = if matches!(kind, "peaking" | "notch" | "bandpass") { 1.0 } else { 0.707 };
        if let Some((v, _)) = after("Q") {
            q = v;
        } else if let Some(i) = tokens.iter().position(|x| x.eq_ignore_ascii_case("BW")) {
            // "BW Oct 1.0": convert bandwidth in octaves to Q.
            if let Some(bw) = tokens.get(i + 2).and_then(|v| v.parse::<f64>().ok()) {
                let p = 2f64.powf(bw);
                q = p.sqrt() / (p - 1.0);
            }
        }
        bands.push(EqBand { kind: kind.into(), freq, gain, q, enabled });
    }
    if bands.is_empty() {
        return Err("No filters were found. Expected lines like\nFilter 1: ON PK Fc 100 Hz Gain -3.0 dB Q 1.41".into());
    }
    Ok((bands, preamp, skipped))
}

pub fn to_apo(bands: &[EqBand], preamp: f64) -> String {
    let mut s = format!("Preamp: {preamp:.1} dB\n");
    for (i, b) in bands.iter().enumerate() {
        let t = match b.kind.as_str() {
            "lowshelf" => "LSC",
            "highshelf" => "HSC",
            "lowpass" => "LPQ",
            "highpass" => "HPQ",
            "notch" => "NO",
            "bandpass" => "BP",
            "allpass" => "AP",
            _ => "PK",
        };
        s += &format!(
            "Filter {}: {} {t} Fc {:.1} Hz Gain {:.1} dB Q {:.3}\n",
            i + 1,
            if b.enabled { "ON" } else { "OFF" },
            b.freq,
            b.gain,
            b.q
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(kind: &str, freq: f64, gain: f64, q: f64) -> EqBand {
        EqBand { kind: kind.into(), freq, gain, q, enabled: true }
    }

    #[test]
    fn peaking_hits_gain_at_center() {
        assert!((band_response(&band("peaking", 1000.0, 6.0, 1.0), 1000.0) - 6.0).abs() < 0.01);
        assert!(band_response(&band("peaking", 1000.0, 6.0, 1.0), 20.0).abs() < 0.1);
    }

    #[test]
    fn shelf_at_zero_is_flat_gain() {
        let b = band("highshelf", 0.0, -4.5, 1.0);
        assert_eq!(band_response(&b, 50.0), -4.5);
        assert_eq!(band_response(&b, 15000.0), -4.5);
    }

    #[test]
    fn lowpass_is_minus_3db_at_cutoff() {
        assert!((band_response(&band("lowpass", 1000.0, 0.0, 0.7071), 1000.0) + 3.01).abs() < 0.05);
    }

    #[test]
    fn apo_roundtrip() {
        let txt = "Preamp: -6.4 dB\nFilter 1: ON LSC Fc 105 Hz Gain 6.5 dB Q 0.70\n\
                   Filter 2: OFF PK Fc 1.5 kHz Gain 1.9 dB Q 1.8\nFilter: ON HP Fc 20 Hz\n\
                   Filter 4: ON PK Fc 3000 Hz Gain -3 dB BW Oct 1.0\nFilter 5: ON XX Fc 1 Hz\n";
        let (b, pre, skipped) = parse_apo(txt).unwrap();
        assert_eq!(pre, -6.4);
        assert_eq!(skipped, 1);
        assert_eq!(b.len(), 4);
        assert_eq!(b[0].kind, "lowshelf");
        assert_eq!(b[1].freq, 1500.0);
        assert!(!b[1].enabled);
        assert_eq!(b[2].kind, "highpass");
        assert!((b[3].q - 1.41421).abs() < 1e-4);
        let (b2, pre2, _) = parse_apo(&to_apo(&b, pre)).unwrap();
        assert_eq!(pre2, pre);
        assert_eq!(b2.len(), b.len());
        assert_eq!(b2[0].kind, "lowshelf");
        assert!(parse_apo("nothing here").is_err());
    }
}
