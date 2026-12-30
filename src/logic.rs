use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const NEUTRAL: Values = Values {
    temperature: Some(6500.0), brightness: Some(0.0), hue: Some(0.0),
    contrast: Some(100.0), saturation: Some(100.0), gamma: Some(1.0), rgb: None,
};
pub const GAMMA_MIN: f64 = 0.3;
pub const GAMMA_MAX: f64 = 2.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuVendor { Amd, Nvidia, Other }

pub fn vendor_from_id(device_id: &str, name: &str) -> GpuVendor {
    let id = device_id.to_ascii_uppercase();
    let n = name.to_ascii_lowercase();
    if id.contains("VEN_10DE") || n.contains("nvidia") || n.contains("geforce") {
        GpuVendor::Nvidia
    } else if id.contains("VEN_1002") || n.contains("amd") || n.contains("radeon") {
        GpuVendor::Amd
    } else {
        GpuVendor::Other
    }
}

pub fn nv_brightness_to_ui(internal: f64) -> f64 { (internal / 2.0 + 50.0).clamp(0.0, 100.0) }
pub fn nv_brightness_from_ui(ui: f64) -> f64 { ((ui - 50.0) * 2.0).clamp(-100.0, 100.0) }
pub fn nv_half(internal: f64) -> f64 { (internal / 2.0).clamp(0.0, 100.0) }
pub fn nv_double(ui: f64) -> f64 { (ui * 2.0).clamp(0.0, 200.0) }

fn yes() -> bool { true }
fn contains() -> String { "contains".into() }

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Debug)]
#[serde(default)]
pub struct ChannelValues {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brightness: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contrast: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamma: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Values {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    pub brightness: Option<f64>,
    pub hue: Option<f64>,
    pub contrast: Option<f64>,
    pub saturation: Option<f64>,
    pub gamma: Option<f64>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub rgb: Option<[ChannelValues; 3]>,
}

impl Values {

    pub fn channel(self, ch: usize) -> (Option<f64>, Option<f64>, Option<f64>) {
        let Some(c) = self.rgb.and_then(|r| r.get(ch).copied()) else {
            return (self.brightness, self.contrast, self.gamma);
        };
        (c.brightness.or(self.brightness), c.contrast.or(self.contrast), c.gamma.or(self.gamma))
    }

    pub fn collapse_rgb(&mut self) {
        if self.rgb.is_none() { return; }
        let eff = |ch| {
            let (b, c, g) = self.channel(ch);
            (b.unwrap_or(0.0), c.unwrap_or(100.0), g.unwrap_or(1.0))
        };
        let (r, g, b) = (eff(0), eff(1), eff(2));
        if r == g && g == b {
            (self.brightness, self.contrast, self.gamma) = (Some(r.0), Some(r.1), Some(r.2));
            self.rgb = None;
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Hotkey {
    pub vk: u32,
    pub name: String,

    pub code: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub mods: u8,
}
fn is_zero(n: &u8) -> bool { *n == 0 }

pub const CTRL: u8 = 1;
pub const ALT: u8 = 2;
pub const SHIFT: u8 = 4;
pub const WIN: u8 = 8;

pub fn drop_altgr(down: &mut [bool; 256]) {
    const CONTROL: usize = 0x11;
    const LCONTROL: usize = 0xA2;
    const RCONTROL: usize = 0xA3;
    const RMENU: usize = 0xA5;
    if down[RMENU] && down[LCONTROL] {
        down[LCONTROL] = false;
        down[CONTROL] = down[RCONTROL];
    }
}

pub fn bindable(vk: usize, mods: u8) -> bool {
    match vk {
        1 => mods != 0,
        0 | 3 | 7 | 0x10..=0x12 | 255.. => false,
        _ => true,
    }
}

pub fn hotkey_hit(key: &Hotkey, all: &[&Hotkey], held: u8, pressed: impl Fn(u32) -> bool) -> bool {
    let fits = |h: &Hotkey| h.vk == key.vk && held & h.mods == h.mods;
    key.vk != 0 && pressed(key.vk) && fits(key)
        && !all.iter().any(|o| fits(o) && o.mods.count_ones() > key.mods.count_ones())
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    #[serde(default)] pub id: String,
    #[serde(default)] pub pattern: String,
    #[serde(default = "contains")] pub match_mode: String,

    #[serde(default)] pub label: String,
    #[serde(default = "yes")] pub enabled: bool,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub use_driver_default: bool,
    pub values: Values,
    pub direct_hotkey: Option<Hotkey>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include_in_cycle: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<Rule>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub auto_switch: bool,
    pub cycle_hotkey: Option<Hotkey>,
    pub reset_hotkey: Option<Hotkey>,
    pub default_preset_id: Option<String>,
    pub apps: Vec<Rule>,
    pub presets: Vec<Preset>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Profile {
    pub fn default_preset(&self) -> Option<&Preset> {
        self.presets.iter().find(|p| Some(&p.id) == self.default_preset_id.as_ref()).or(self.presets.first())
    }

    pub fn next_preset(&self, current: Option<&str>) -> Option<&Preset> {
        let mut queue: Vec<&Preset> = self.presets.iter().filter(|p| p.include_in_cycle.unwrap_or(true)).collect();
        if queue.is_empty() { queue = self.presets.iter().collect(); }
        next_in(&queue, current)
    }
}

pub fn next_in<'a>(queue: &[&'a Preset], current: Option<&str>) -> Option<&'a Preset> {
    let next = queue.iter().position(|p| Some(p.id.as_str()) == current).map_or(0, |i| i + 1);
    queue.get(next % queue.len().max(1)).copied()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(default = "yes")] pub reset_on_exit: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compare_hotkey: Option<Hotkey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_to_tray: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skip_displays: Vec<String>,
    pub profiles: Vec<Profile>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub fn default_config() -> Config {
    serde_json::from_str(include_str!("default_config.json")).expect("default_config.json")
}

pub fn parse_config(text: &str) -> Result<Config, String> {
    let mut cfg: Config = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    fix_ids(&mut cfg);
    Ok(cfg)
}

fn fix_ids(cfg: &mut Config) {
    let mut seen = HashSet::new();
    let mut fix = |id: &mut String, prefix: &str| {
        while id.is_empty() || !seen.insert(id.clone()) { *id = gen_id(prefix); }
    };
    for p in &mut cfg.profiles {
        fix(&mut p.id, "profile");
        for rule in &mut p.apps { fix(&mut rule.id, "app"); }
        for pre in &mut p.presets {
            fix(&mut pre.id, "preset");
            for rule in &mut pre.apps { fix(&mut rule.id, "app"); }
        }
    }
}

pub fn fresh_ids(p: &mut Profile) {
    p.id = gen_id("profile");
    for pre in &mut p.presets {
        let old = std::mem::replace(&mut pre.id, gen_id("preset"));
        if p.default_preset_id.as_ref() == Some(&old) { p.default_preset_id = Some(pre.id.clone()); }
    }
}

pub fn read_config(path: &Path) -> Result<Config, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    parse_config(&String::from_utf8(bytes).map_err(|_| crate::i18n::t().err_not_utf8)?)
}

pub fn load_config(path: &Path) -> (Config, Option<String>, bool) {
    let mut warning = None;
    if !matches!(path.try_exists(), Ok(false)) {
        match read_config(path) {
            Ok(cfg) => return (cfg, None, true),
            Err(e) => match std::fs::copy(path, path.with_extension("json.bak")) {
                Ok(_) => warning = Some(crate::i18n::fmt1(crate::i18n::t().err_config_corrupt_fmt, e)),

                Err(c) => return (default_config(), Some(crate::i18n::fmt2(crate::i18n::t().err_config_unreadable_fmt, e, c)), false),
            },
        }
    }
    let cfg = default_config();
    if let Err(e) = write_json(path, &cfg) { warning = Some(e); }
    (cfg, warning, true)
}

pub fn write_json<T: Serialize>(path: &Path, data: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("tmp");

    std::fs::File::create(&tmp)
        .and_then(|mut f| { f.write_all(text.as_bytes())?; f.sync_all() })
        .and_then(|_| std::fs::rename(&tmp, path))
        .map_err(|e| crate::i18n::fmt2(crate::i18n::t().err_save_fmt, path.display(), e))
}

pub fn envelope<T: Serialize>(kind: &str, payload: &T) -> Value {
    serde_json::json!({"format": "chromagate", "schemaVersion": 2, "kind": kind, "payload": payload})
}

pub fn share_code(value: &Value) -> String {
    format!("CG2:{}", STANDARD.encode(value.to_string()))
}

pub fn decode_import(raw: &str) -> Result<Value, String> {
    let text = raw.trim().trim_start_matches('\u{feff}');
    if text.is_empty() { return Err(crate::i18n::t().err_import_empty.into()); }
    let text = match text.strip_prefix("CG2:") {
        Some(code) => String::from_utf8(STANDARD.decode(code.split_whitespace().collect::<String>()).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?,
        None => text.to_string(),
    };
    let data: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if !data.is_object() { return Err(crate::i18n::t().err_import_not_object.into()); }
    Ok(data)
}

pub enum Import { Preset(Preset), Profile(Profile), Config(Config) }

pub fn parse_import(raw: &str) -> Result<Import, String> {
    let mut data = decode_import(raw)?;
    let kind = data["kind"].as_str().unwrap_or_default().to_string();
    let has_payload = data["payload"].is_object();
    match kind.as_str() {
        "preset" if has_payload => serde_json::from_value(data["payload"].take()).map(Import::Preset).map_err(|e| e.to_string()),
        "profile" if has_payload => serde_json::from_value(data["payload"].take()).map(Import::Profile).map_err(|e| e.to_string()),
        _ => {
            let body = if kind == "config" { data["payload"].take() } else { data };
            if !body["profiles"].is_array() { return Err(crate::i18n::t().err_import_unknown_format.into()); }
            let cfg = parse_config(&body.to_string())?;
            if cfg.profiles.is_empty() { return Err(crate::i18n::t().err_import_empty_profiles.into()); }
            Ok(Import::Config(cfg))
        }
    }
}

pub fn backup_config(path: &Path, cfg: &Config) -> Result<String, String> {
    let mut time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let name = |time| format!("config.before-import-{time}.json");
    while path.with_file_name(name(time)).exists() { time += 1; }
    write_json(&path.with_file_name(name(time)), cfg)?;
    Ok(name(time))
}

pub fn gen_id(prefix: &str) -> String {
    use std::hash::{BuildHasher, Hasher};
    let random = std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{prefix}_{:08x}", random as u32)
}

pub fn exe_rule(exe: &str) -> Rule {
    Rule { id: gen_id("app"), pattern: exe.into(), match_mode: "exe".into(), label: exe.into(), enabled: true }
}

pub fn regex_of(pattern: &str) -> Result<regex::Regex, regex::Error> {
    regex::RegexBuilder::new(pattern).case_insensitive(true).build()
}

fn regex_hit(pattern: &str, text: &str) -> bool {
    thread_local!(static CACHE: RefCell<HashMap<String, Option<regex::Regex>>> = Default::default());
    CACHE.with_borrow_mut(|cache| {
        if !cache.contains_key(pattern) { cache.insert(pattern.into(), regex_of(pattern).ok()); }
        cache[pattern].as_ref().is_some_and(|r| r.is_match(text))
    })
}

pub fn matches_rule(title: &str, rule: &Rule, exe: &str) -> bool {
    let pattern = rule.pattern.trim();
    if !rule.enabled || pattern.is_empty() { return false; }
    if rule.match_mode == "exe" { return exe.to_lowercase() == pattern.to_lowercase(); }
    if title.is_empty() { return false; }
    match rule.match_mode.as_str() {
        "exact" => title.trim().to_lowercase() == pattern.to_lowercase(),
        "contains" => title.to_lowercase().contains(&pattern.to_lowercase()),
        "regex" => regex_hit(pattern, title),
        _ => false,
    }
}

pub fn profile_with_exe(profiles: &[Profile], exe: &str) -> Option<usize> {
    profiles.iter().position(|p| {
        p.apps.iter().chain(p.presets.iter().flat_map(|x| &x.apps)).any(|r| r.match_mode == "exe" && matches_rule("", r, exe))
    })
}

pub fn find_match<'a>(profiles: &'a [Profile], title: &str, exe: &str) -> Option<(&'a Profile, &'a Preset)> {
    let auto = || profiles.iter().filter(|p| p.auto_switch && !p.presets.is_empty());
    let hit = |rules: &[Rule]| rules.iter().any(|r| matches_rule(title, r, exe));
    auto()
        .find_map(|p| p.presets.iter().find(|pre| hit(&pre.apps)).map(|pre| (p, pre)))
        .or_else(|| auto().find(|p| hit(&p.apps)).and_then(|p| Some((p, p.default_preset()?))))
}

pub fn bound_to_app(profiles: &[Profile], preset_id: &str) -> bool {
    profiles.iter().filter(|p| p.auto_switch).any(|p| p.presets.iter().any(|pre| {
        pre.id == preset_id && p.apps.iter().chain(&pre.apps).any(|r| r.enabled && !r.pattern.trim().is_empty())
    }))
}

pub fn target_rules(profiles: &[Profile], preset_id: &str) -> Vec<Rule> {
    let usable = |rules: &[Rule]| -> Vec<Rule> {
        rules.iter().filter(|r| r.enabled && !r.pattern.trim().is_empty()).cloned().collect()
    };
    profiles.iter()
        .find_map(|p| p.presets.iter().find(|x| x.id == preset_id).map(|pre| (p, pre)))
        .map_or_else(Vec::new, |(p, pre)| {
            let own = usable(&pre.apps);
            if own.is_empty() { usable(&p.apps) } else { own }
        })
}

fn temperature_gains(kelvin: f64) -> [f64; 3] {
    let t = (kelvin.clamp(4000.0, 10000.0) - 6500.0) / 3500.0;
    [1.0 - 0.2 * t.max(0.0), 1.0 - 0.1 * (-t).max(0.0), 1.0 - 0.4 * (-t).max(0.0)]
}

fn tone_ch(x: f64, brightness: Option<f64>, contrast: Option<f64>, gamma: Option<f64>) -> f64 {
    let gamma = gamma.unwrap_or(1.0).clamp(GAMMA_MIN, GAMMA_MAX);
    let contrast = (contrast.unwrap_or(100.0).clamp(0.0, 200.0) / 100.0).max(0.02);
    let brightness = brightness.unwrap_or(0.0).clamp(-100.0, 100.0) / 400.0;
    ((x.powf(1.0 / gamma) - 0.5) * contrast + 0.5 + brightness).clamp(0.0, 1.0)
}

pub fn gamma_ramp(v: Values, temperature_enabled: bool) -> [[u16; 256]; 3] {
    let kelvin = if temperature_enabled { v.temperature.unwrap_or(6500.0) } else { 6500.0 };
    let gains = temperature_gains(kelvin);
    std::array::from_fn(|ch| {
        let (b, c, g) = v.channel(ch);
        let gain = gains[ch];
        std::array::from_fn(|i| (65535.0 * tone_ch(i as f64 / 255.0, b, c, g) * gain).round() as u16)
    })
}

pub fn safe_ramp(ramp: &[u16]) -> Vec<u16> {
    let mut out = ramp.to_vec();
    for ch in 0..3 {
        let slice = &mut out[ch * 256..(ch + 1) * 256];
        for (i, val) in slice.iter_mut().enumerate() {
            let id = i as i32 * 257;
            *val = (*val as i32).clamp((id - 32000).max(0), (id + 32000).min(65535)) as u16;
        }
    }
    out
}

pub fn needs_driver(preset: Option<&Preset>) -> bool {
    preset.filter(|p| !p.use_driver_default).is_some_and(|p| {
        p.values.saturation.is_some_and(|s| s != 100.0) || p.values.hue.is_some_and(|h| h != 0.0)
    })
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Original {

    pub ramp: Option<Vec<u16>>,
    pub vibrance: Option<i32>,
    pub hue: Option<i32>,

    pub amd: BTreeMap<i32, i32>,
    pub temp_source: Option<i32>,
}

#[derive(Default)]
pub struct Originals {
    path: PathBuf,
    pub monitors: BTreeMap<String, Original>,

    unwritten: bool,
}

impl Originals {

    pub fn load(path: PathBuf) -> (Self, Option<String>) {
        let mut all = Originals { path, ..Default::default() };
        if matches!(all.path.try_exists(), Ok(false)) { return (all, None); }
        let read = std::fs::read(&all.path).map_err(|e| e.to_string())
            .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|e| e.to_string()));
        let warning = match read {
            Ok(monitors) => { all.monitors = monitors; None }
            Err(e) => {
                let _ = std::fs::copy(&all.path, all.path.with_extension("json.bak"));
                Some(crate::i18n::fmt1(crate::i18n::t().err_originals_corrupt_fmt, e))
            }
        };
        (all, warning)
    }

    pub fn remember(&mut self, device: &str, original: Original) {
        self.monitors.entry(device.into()).or_insert_with(|| { self.unwritten = true; original });
    }

    pub fn save(&mut self) -> Result<(), String> {
        if !self.unwritten { return Ok(()); }
        write_json(&self.path, &self.monitors)?;
        self.unwritten = false;
        Ok(())
    }

    pub fn forget(&mut self, device: &str) -> Result<(), String> {
        if self.monitors.remove(device).is_some() { self.unwritten = true; }
        self.save()
    }
}

pub fn skip_list(connected: &[String], excluded: &[String], window: Option<&str>) -> Vec<String> {
    let mut skip = excluded.to_vec();
    if connected.iter().all(|d| excluded.contains(d)) { skip.clear(); }

    if let Some(screen) = window.filter(|w| connected.iter().any(|d| d == w)) {
        skip.extend(connected.iter().filter(|d| *d != screen).cloned());
    }
    skip
}

pub struct Settled { known: Vec<String>, pending: Vec<String> }

impl Settled {
    pub fn new(known: Vec<String>) -> Self { Settled { known, pending: Vec::new() } }

    pub fn changed(&mut self, now: Vec<String>) -> bool {
        if now.is_empty() || now == self.known {
            self.pending.clear();
            return false;
        }
        if now != self.pending {
            self.pending = now;
            return false;
        }
        self.known = std::mem::take(&mut self.pending);
        true
    }
}

pub fn targets(connected: &HashSet<String>, skip: &[String], touched: &HashSet<String>, auto_reset: bool) -> HashSet<String> {
    connected.iter().filter(|d| if auto_reset { touched.contains(*d) } else { !skip.contains(d) }).cloned().collect()
}

pub fn vibrance_level(saturation: f64, min: i32, default: i32, max: i32) -> i32 {
    let t = (saturation.clamp(0.0, 200.0) - 100.0) / 100.0;
    let span = if t < 0.0 { default - min } else { max - default };
    default + (t * span as f64).round() as i32
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> [f64; 3] {
    let a = s * l.min(1.0 - l);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + h * 12.0) % 12.0;
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

pub fn preview_color(rgb: [u8; 3], preset: &Preset) -> [u8; 3] {
    if preset.use_driver_default { return rgb; }
    let v = preset.values;
    let [r, g, b] = rgb.map(|c| c as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) / 2.0, max - min);
    let (mut h, mut s) = (0.0, 0.0);
    if d > 0.0 {
        s = d / (1.0 - (2.0 * l - 1.0).abs());
        h = if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } / 6.0;
    }
    h = (h + v.hue.unwrap_or(0.0) / 360.0).rem_euclid(1.0);
    s = (s * v.saturation.unwrap_or(100.0) / 100.0).min(1.0);
    let base = hsl_to_rgb(h, s, l);
    let mut out = std::array::from_fn(|ch| {
        let (b, c, g) = v.channel(ch);
        tone_ch(base[ch], b, c, g)
    });
    if preset.temperature_enabled.unwrap_or(true) {
        let gains = temperature_gains(v.temperature.unwrap_or(6500.0));
        for (c, gain) in out.iter_mut().zip(gains) { *c *= gain; }
    }
    out.map(|c| (c * 255.0).round() as u8)
}

#[derive(Clone, PartialEq)]
pub struct Shot { pub size: [usize; 2], pub rgb: Vec<u8> }

pub fn shrink(src: &[u8], [w, h]: [usize; 2], step: usize, bgr: bool, max: [usize; 2]) -> Shot {
    let scale = (max[0] as f64 / w as f64).min(max[1] as f64 / h as f64).min(1.0);
    let size = [((w as f64 * scale).round() as usize).max(1), ((h as f64 * scale).round() as usize).max(1)];
    let (red, blue) = if bgr { (2, 0) } else { (0, 2) };
    let mut rgb = Vec::with_capacity(size[0] * size[1] * 3);
    if size == [w, h] {
        for p in src.chunks_exact(step).take(w * h) { rgb.extend([p[red], p[1], p[blue]]); }
    } else {

        let xs: Vec<usize> = (0..=size[0]).map(|x| x * w / size[0]).collect();
        for y in 0..size[1] {
            let (top, bottom) = (y * h / size[1], (y + 1) * h / size[1]);
            for x in xs.windows(2) {
                let mut sum = [0u32; 3];
                for row in top..bottom {
                    for p in src[(row * w + x[0]) * step..(row * w + x[1]) * step].chunks_exact(step) {
                        sum[0] += u32::from(p[red]);
                        sum[1] += u32::from(p[1]);
                        sum[2] += u32::from(p[blue]);
                    }
                }
                let n = ((x[1] - x[0]) * (bottom - top)) as u32;
                rgb.extend(sum.map(|s| ((s + n / 2) / n) as u8));
            }
        }
    }
    Shot { size, rgb }
}

pub fn preview_pixels(rgb: &mut [u8], preset: &Preset) {
    if preset.use_driver_default { return; }
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let threads = if rgb.len() < 600_000 { 1 } else { (cores / 4).clamp(1, 4) };
    if threads == 1 { return paint(rgb, preset); }
    let chunk = (rgb.len() / 3 / threads + 1) * 3;
    std::thread::scope(|scope| {
        for part in rgb.chunks_mut(chunk) {
            scope.spawn(move || paint(part, preset));
        }
    });
}

fn paint(rgb: &mut [u8], preset: &Preset) {

    let mut cache = vec![(u32::MAX, [0u8; 3]); 1 << 14];
    for p in rgb.chunks_exact_mut(3) {
        let key = u32::from_le_bytes([p[0], p[1], p[2], 0]);
        let slot = &mut cache[(key.wrapping_mul(0x9E37_79B1) >> 18) as usize];
        if slot.0 != key { *slot = (key, preview_color([p[0], p[1], p[2]], preset)); }
        p.copy_from_slice(&slot.1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_and_cycle() {
        let pre = |id: &str, apps| Preset { id: id.into(), apps, ..Default::default() };
        let mut p = Profile {
            auto_switch: true,
            default_preset_id: Some("1".into()),
            apps: vec![exe_rule("Game.exe")],
            presets: vec![pre("1", vec![]), pre("2", vec![exe_rule("other.exe")])],
            ..Default::default()
        };
        let id = |p: &Profile, exe| find_match(std::slice::from_ref(p), "", exe).map(|m| m.1.id.clone());
        assert_eq!(id(&p, "game.exe").as_deref(), Some("1"));
        assert_eq!(id(&p, "OTHER.EXE").as_deref(), Some("2"));
        assert_eq!(id(&p, "nope.exe"), None);
        assert_eq!(p.next_preset(Some("2")).unwrap().id, "1");
        assert_eq!(p.next_preset(None).unwrap().id, "1");
        p.auto_switch = false;
        assert_eq!(id(&p, "game.exe"), None);
    }

    #[test]
    fn user_config_round_trips() {
        let cfg = parse_config(include_str!("test_config.json")).unwrap();
        let again = parse_config(&serde_json::to_string(&cfg).unwrap()).unwrap();
        assert_eq!(serde_json::to_value(&cfg).unwrap(), serde_json::to_value(&again).unwrap());
        assert_eq!(cfg.profiles.len(), 4);
        assert_eq!(cfg.profiles[0].presets[2].values.brightness, None);
        assert_eq!(cfg.profiles[0].extra["switchMode"], "hybrid");
        let env = envelope("profile", &cfg.profiles[0]);
        assert_eq!(decode_import(&share_code(&env)).unwrap(), env);
        default_config();
    }

    #[test]
    fn combos() {
        let key = |mods| Hotkey { vk: 119, mods, ..Default::default() };
        let (plain, ctrl) = (key(0), key(CTRL));
        let all = [&plain, &ctrl];
        let down = |vk| vk == 119;
        assert!(hotkey_hit(&plain, &all, SHIFT, down));
        assert!(!hotkey_hit(&plain, &all, CTRL, down));
        assert!(hotkey_hit(&ctrl, &all, CTRL | SHIFT, down));
        assert!(!hotkey_hit(&ctrl, &all, 0, down));
    }

    #[test]
    fn nvidia_ramp_and_vibrance() {
        let identity: [u16; 256] = std::array::from_fn(|i| i as u16 * 257);
        assert_eq!(gamma_ramp(NEUTRAL, true), [identity; 3]);
        assert_eq!(gamma_ramp(Values::default(), false), [identity; 3]);
        let warm = Values { temperature: Some(4000.0), ..NEUTRAL };
        let [r, g, b] = gamma_ramp(warm, true);
        assert!(r[255] > g[255] && g[255] > b[255]);
        assert_eq!(gamma_ramp(warm, false), [identity; 3]);
        assert!(gamma_ramp(Values { brightness: Some(100.0), ..NEUTRAL }, true)[0][0] > 0);
        assert_eq!([0.0, 100.0, 150.0, 200.0, 999.0].map(|s| vibrance_level(s, 0, 50, 100)), [0, 50, 75, 100, 100]);
        assert_eq!([0.0, 100.0, 200.0].map(|s| vibrance_level(s, -63, 0, 63)), [-63, 0, 63]);

        let flat = gamma_ramp(Values { contrast: Some(0.0), ..NEUTRAL }, false);
        assert!(flat[0][255] > flat[0][0]);
        assert!(flat[0][0] < 32768 && 65535 - flat[0][255] < 32768);

        let safe = safe_ramp(&[16384u16; 3 * 256]);
        assert!(safe[255] > safe[0]);
        for i in 0..256 { assert!((safe[i] as i32 - i as i32 * 257).abs() <= 32000); }
    }

    #[test]
    fn vendor_detection_and_nvidia_scales() {
        assert_eq!(vendor_from_id("PCI\\VEN_10DE&DEV_2782", ""), GpuVendor::Nvidia);
        assert_eq!(vendor_from_id("", "NVIDIA GeForce RTX 4070"), GpuVendor::Nvidia);
        assert_eq!(vendor_from_id("PCI\\VEN_1002&DEV_73FF", ""), GpuVendor::Amd);
        assert_eq!(vendor_from_id("", "AMD Radeon RX 6600"), GpuVendor::Amd);
        assert_eq!(vendor_from_id("PCI\\VEN_8086&DEV_4680", "Intel UHD Graphics"), GpuVendor::Other);
        assert_eq!([0.0, 50.0, 100.0].map(nv_brightness_from_ui), [-100.0, 0.0, 100.0]);
        assert_eq!([-100.0, 0.0, 100.0].map(nv_brightness_to_ui), [0.0, 50.0, 100.0]);
        assert_eq!([0.0, 50.0, 100.0].map(nv_double), [0.0, 100.0, 200.0]);
        assert_eq!([0.0, 100.0, 200.0].map(nv_half), [0.0, 50.0, 100.0]);
        let mut v = Values {
            rgb: Some([
                ChannelValues { brightness: Some(20.0), contrast: None, gamma: Some(1.4) },
                ChannelValues { brightness: Some(-20.0), contrast: None, gamma: Some(1.0) },
                ChannelValues { brightness: Some(0.0), contrast: None, gamma: Some(0.8) },
            ]),
            ..NEUTRAL
        };
        let [r, g, b] = gamma_ramp(v, false);
        assert!(r[128] > b[128] && b[128] > g[128] || r[128] > g[128]);
        let p = Preset { values: v, ..Default::default() };
        let seen = preview_color([128, 128, 128], &p);
        assert!((seen[0] as i32 - (r[128] / 257) as i32).abs() <= 1);
        assert!((seen[1] as i32 - (g[128] / 257) as i32).abs() <= 1);
        assert!((seen[2] as i32 - (b[128] / 257) as i32).abs() <= 1);
        v.rgb = Some([ChannelValues { brightness: Some(10.0), ..Default::default() }; 3]);
        v.collapse_rgb();
        assert!(v.rgb.is_none() && v.brightness == Some(10.0));

        let mut back = Values {
            rgb: Some([ChannelValues { brightness: Some(0.0), ..Default::default() }, ChannelValues::default(), ChannelValues::default()]),
            ..Default::default()
        };
        back.collapse_rgb();
        assert!(back.rgb.is_none() && back.brightness == Some(0.0));
    }

    #[test]
    fn mouse_buttons_are_bindable() {
        assert!([2, 4, 5, 6, 0x41, 0x77].iter().all(|&vk| bindable(vk, 0)));
        assert!(!bindable(1, 0) && bindable(1, CTRL));
        assert!([0xA0, 0xA3, 0xA5].iter().all(|&vk| bindable(vk, 0)));
        assert!([0, 3, 7, 0x10, 0x11, 0x12, 255].iter().all(|&vk| !bindable(vk, CTRL)));
    }

    #[test]
    fn altgr_is_only_right_alt() {
        let down = |keys: &[usize]| {
            let mut d = [false; 256];
            keys.iter().for_each(|&k| d[k] = true);
            drop_altgr(&mut d);
            (0..256).filter(|&k| d[k]).collect::<Vec<_>>()
        };
        assert_eq!(down(&[0x11, 0x12, 0xA2, 0xA5]), [0x12, 0xA5]);

        assert_eq!(down(&[0x11, 0x12, 0xA2, 0xA3, 0xA5]), [0x11, 0x12, 0xA3, 0xA5]);

        assert_eq!(down(&[0x11, 0xA2]), [0x11, 0xA2]);
    }

    #[test]
    fn one_monitor_left_is_still_colored() {
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();

        assert!(skip_list(&names(&["one"]), &names(&["one"]), None).is_empty());
        assert!(skip_list(&names(&["one"]), &names(&["one"]), Some("one")).is_empty());

        assert_eq!(skip_list(&names(&["one", "two"]), &names(&["two"]), None), names(&["two"]));

        assert_eq!(skip_list(&names(&["one", "two"]), &names(&["two"]), Some("two")), names(&["two", "one"]));
    }

    #[test]
    fn monitor_change_waits_until_it_settles() {
        let list = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut seen = Settled::new(list(&["one", "two"]));
        assert!(!seen.changed(list(&["one", "two"])));
        assert!(!seen.changed(list(&[])));
        assert!(!seen.changed(list(&["one"])));
        assert!(seen.changed(list(&["one"])));
        assert!(!seen.changed(list(&["one"])));
    }

    #[test]
    fn neutral_preview_is_identity() {
        let p = Preset { values: NEUTRAL, ..Default::default() };
        for c in [[24, 24, 24], [196, 64, 56], [80, 158, 72], [60, 100, 190]] {
            assert_eq!(preview_color(c, &p), c);
        }
    }

    #[test]
    fn broken_config_is_backed_up() {
        let dir = std::env::temp_dir().join(gen_id("cg"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, "{oops").unwrap();
        let (_, warning, writable) = load_config(&path);
        assert!(warning.is_some() && writable);
        assert_eq!(std::fs::read_to_string(dir.join("config.json.bak")).unwrap(), "{oops");

        std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        assert!(load_config(&path).1.is_some());
        assert_eq!(std::fs::read(dir.join("config.json.bak")).unwrap(), [0xff, 0xfe, 0x00]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn new_user_starts_empty() {
        let path = std::env::temp_dir().join(gen_id("cg"));
        for _ in 0..2 {
            let (cfg, warning, writable) = load_config(&path);
            assert!(cfg.profiles.is_empty() && warning.is_none() && writable);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn fresh_ids_keep_default_preset() {
        let pre = |id: &str| Preset { id: id.into(), ..Default::default() };
        let mut p = Profile { default_preset_id: Some("b".into()), presets: vec![pre("a"), pre("b")], ..Default::default() };
        fresh_ids(&mut p);
        assert_eq!(p.default_preset_id.as_ref(), Some(&p.presets[1].id));
        assert_ne!(p.presets[1].id, "b");
    }

    #[test]
    fn duplicate_ids_are_fixed() {
        let cfg = parse_config(r#"{"profiles":[{"id":"a","presets":[{"id":"x"},{"id":"x"},{}]}]}"#).unwrap();
        let ids: HashSet<_> = cfg.profiles[0].presets.iter().map(|p| p.id.clone()).collect();
        assert!(ids.len() == 3 && !ids.contains(""));
    }

    #[test]
    fn parallel_preview_matches_single() {
        let values = Values { gamma: Some(2.8), brightness: Some(-40.0), saturation: Some(130.0), ..NEUTRAL };
        let preset = Preset { values, ..Default::default() };
        let source: Vec<u8> = (0..3 * 200_001).map(|i| (i * 7) as u8).collect();
        let mut fast = source.clone();
        preview_pixels(&mut fast, &preset);
        let slow: Vec<u8> = source.chunks(3).flat_map(|p| preview_color([p[0], p[1], p[2]], &preset)).collect();
        assert_eq!(fast, slow);
        preview_pixels(&mut [], &preset);
    }

    #[test]
    fn frame_is_averaged_and_converted_from_bgr() {
        let pixel = |v: u8| [v, 20, 30, 255];
        let bgra: Vec<u8> = [10, 20, 100, 200, 30, 40, 100, 200].into_iter().flat_map(pixel).collect();
        let small = shrink(&bgra, [4, 2], 4, true, [2, 2]);
        assert_eq!((small.size, small.rgb), ([2, 1], vec![30, 20, 25, 30, 20, 150]));
        let same = shrink(&bgra, [4, 2], 4, true, [100, 100]);
        assert_eq!((same.size, &same.rgb[..3]), ([4, 2], &[30u8, 20, 10][..]));
    }

    #[test]
    fn preview_prefers_preset_program() {
        let own = Preset { id: "own".into(), apps: vec![exe_rule("other.exe")], ..Default::default() };
        let common = Preset { id: "common".into(), ..Default::default() };
        let profiles = [Profile { apps: vec![exe_rule("game.exe")], presets: vec![own, common], ..Default::default() }];
        let names = |id| target_rules(&profiles, id).into_iter().map(|r| r.pattern).collect::<Vec<_>>();
        assert_eq!(names("own"), ["other.exe"]);
        assert_eq!(names("common"), ["game.exe"]);
        assert!(names("missing").is_empty());
    }

    #[test]
    fn wrapped_share_code_is_accepted() {
        let value = envelope("preset", &Preset::default());
        let mut code = share_code(&value);
        code.insert_str(12, "\r\n ");
        assert_eq!(decode_import(&code).unwrap(), value);
    }

    #[test]
    fn preview_follows_ramp() {
        let values = Values { gamma: Some(2.0), contrast: Some(150.0), brightness: Some(20.0), ..NEUTRAL };
        let preset = Preset { values, ..Default::default() };
        let ramp = gamma_ramp(values, true);
        for i in 0..=255u8 {
            let seen = preview_color([i; 3], &preset);
            for c in 0..3 {
                let screen = i32::from(ramp[c][usize::from(i)] / 257);
                assert!((i32::from(seen[c]) - screen).abs() <= 1, "вход {i}: предпросмотр {}, экран {screen}", seen[c]);
            }
        }
    }

    #[test]
    fn only_saturation_and_hue_need_driver() {
        let preset = |values| Preset { values, ..Default::default() };
        assert!(!needs_driver(None));
        assert!(!needs_driver(Some(&preset(Values { gamma: Some(2.0), ..NEUTRAL }))));
        assert!(!needs_driver(Some(&preset(Values::default()))));
        assert!(needs_driver(Some(&preset(Values { saturation: Some(120.0), ..NEUTRAL }))));
        assert!(needs_driver(Some(&preset(Values { hue: Some(-5.0), ..NEUTRAL }))));
        let off = Preset { use_driver_default: true, values: Values { hue: Some(5.0), ..NEUTRAL }, ..Default::default() };
        assert!(!needs_driver(Some(&off)));
    }

    #[test]
    fn auto_reset_only_touches_painted_monitors() {
        let set = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<HashSet<_>>();
        let connected = set(&["DISPLAY1", "DISPLAY2", "DISPLAY3"]);
        let skip = ["DISPLAY3".to_string()];
        assert!(targets(&connected, &skip, &set(&[]), true).is_empty());
        assert_eq!(targets(&connected, &skip, &set(&["DISPLAY1"]), true), set(&["DISPLAY1"]));
        assert_eq!(targets(&connected, &skip, &set(&["DISPLAY1"]), false), set(&["DISPLAY1", "DISPLAY2"]));
    }

    #[test]
    fn originals_survive_restart() {
        let path = std::env::temp_dir().join(gen_id("cg"));
        let with = |v| Original { vibrance: Some(v), ..Default::default() };
        let (mut o, warning) = Originals::load(path.clone());
        assert!(warning.is_none() && o.monitors.is_empty());
        o.remember("D1", with(50));
        o.save().unwrap();

        let (mut o, _) = Originals::load(path.clone());
        o.remember("D1", with(80));
        assert_eq!(o.monitors["D1"].vibrance, Some(50));
        o.forget("D1").unwrap();
        assert!(Originals::load(path.clone()).0.monitors.is_empty());
        std::fs::write(&path, "{oops").unwrap();
        let (o, warning) = Originals::load(path.clone());
        assert!(o.monitors.is_empty() && warning.is_some());
        assert_eq!(std::fs::read_to_string(path.with_extension("json.bak")).unwrap(), "{oops");
        std::fs::remove_file(path.with_extension("json.bak")).unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn import_is_recognized() {
        let code = |kind, payload: Value| share_code(&envelope(kind, &payload));
        let preset = code("preset", serde_json::json!({"id": "x", "name": "П"}));
        assert!(matches!(parse_import(&preset), Ok(Import::Preset(p)) if p.name == "П"));
        let profile = code("profile", serde_json::json!({"id": "y", "name": "Игра"}));
        assert!(matches!(parse_import(&profile), Ok(Import::Profile(p)) if p.name == "Игра"));
        let full = include_str!("test_config.json");
        assert!(matches!(parse_import(full), Ok(Import::Config(c)) if c.profiles.len() == 4));
        let wrapped = code("config", serde_json::from_str(full).unwrap());
        assert!(matches!(parse_import(&wrapped), Ok(Import::Config(c)) if c.profiles.len() == 4));
        for bad in ["", "мусор", "[1]", "{}", r#"{"kind":"preset"}"#, r#"{"profiles":[]}"#] {
            assert!(parse_import(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn config_is_copied_before_import() {
        let dir = std::env::temp_dir().join(gen_id("cg"));
        std::fs::create_dir_all(&dir).unwrap();
        let old = parse_config(include_str!("test_config.json")).unwrap();
        let first = backup_config(&dir.join("config.json"), &old).unwrap();

        let second = backup_config(&dir.join("config.json"), &default_config()).unwrap();
        assert!(first != second && first.starts_with("config.before-import-"));
        assert_eq!(read_config(&dir.join(first)).unwrap().profiles.len(), 4);
        assert!(backup_config(&dir.join("нет").join("config.json"), &old).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn added_game_is_found() {
        let off = Rule { enabled: false, ..exe_rule("off.exe") };
        let preset = Preset { apps: vec![exe_rule("tool.exe")], ..Default::default() };
        let profiles = [
            Profile { apps: vec![off], ..Default::default() },
            Profile { apps: vec![exe_rule("Game.exe")], presets: vec![preset], ..Default::default() },
        ];
        assert_eq!(["game.EXE", "tool.exe", "off.exe", "new.exe"].map(|e| profile_with_exe(&profiles, e)), [Some(1), Some(1), None, None]);
    }

    #[test]
    fn old_poll_keys_are_kept() {
        let cfg = parse_config(r#"{"pollWindowMs":500,"pollHotkeyMs":80,"profiles":[]}"#).unwrap();
        let saved = serde_json::to_value(&cfg).unwrap();
        assert_eq!((&saved["pollWindowMs"], &saved["pollHotkeyMs"]), (&500.into(), &80.into()));
        assert!(serde_json::to_value(default_config()).unwrap().get("pollWindowMs").is_none());
    }

    #[test]
    fn failed_originals_write_is_retried() {
        let dir = std::env::temp_dir().join(gen_id("cg"));
        let (mut o, _) = Originals::load(dir.join("originals.json"));
        o.remember("D1", Original::default());
        assert!(o.save().is_err());
        std::fs::create_dir_all(&dir).unwrap();
        o.save().unwrap();
        assert_eq!(Originals::load(dir.join("originals.json")).0.monitors.len(), 1);

        std::fs::remove_dir_all(&dir).unwrap();
        o.save().unwrap();
    }
}
