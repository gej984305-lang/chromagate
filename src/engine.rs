use crate::i18n;
use crate::logic::*;
use crate::{sys, win};
use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub enum Job {

    Apply(Option<Box<Preset>>, Vec<String>, String),

    Reset(Vec<String>, String),

    Quit(bool),
}

#[derive(Clone, PartialEq)]
pub enum Bind { Cycle(String), Reset(String), Direct(String), Compare }

pub struct State {
    pub cfg: Config,
    pub path: PathBuf,
    pub profile: usize,

    pub preset: Option<String>,

    pub applied: Option<String>,

    pub writable: bool,
    pub auto: bool,

    pub foreign: bool,
    pub capture: Option<Bind>,

    pub typing: bool,

    pub comparing: Option<u32>,
    pub status: String,
    pub error: bool,

    pub unsaved: Option<String>,
    pub window: String,

    pub screen: Option<String>,

    pub skipped: Vec<String>,
    pub last_match: Option<(String, String)>,
    pub jobs: Sender<Job>,
}

pub type Shared = Arc<Mutex<State>>;

pub fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

impl State {
    pub fn say(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.error = false;
    }

    pub fn fail(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.error = true;
    }

    pub fn save(&mut self) {
        self.unsaved = if self.writable {
            write_json(&self.path, &self.cfg).err()
        } else {
            Some(i18n::t().config_unwritable.into())
        };
    }

    pub fn current(&self) -> Option<&Profile> { self.cfg.profiles.get(self.profile) }

    pub fn preset_mut(&mut self, id: &str) -> Option<&mut Preset> {
        self.cfg.profiles.iter_mut().flat_map(|p| &mut p.presets).find(|p| p.id == id)
    }

    pub fn profile_mut(&mut self, id: &str) -> Option<&mut Profile> {
        self.cfg.profiles.iter_mut().find(|p| p.id == id)
    }

    pub fn select_profile(&mut self, index: usize) {
        self.profile = index.min(self.cfg.profiles.len().saturating_sub(1));
        self.preset = self.current().and_then(|p| p.default_preset()).map(|p| p.id.clone());
    }

    fn send(&mut self, preset: Option<Preset>, mut ok: String) {
        self.applied = preset.as_ref().map(|p| p.id.clone());
        let connected = connected_monitors();

        let window = self.screen.as_deref().filter(|_| preset.is_some());
        let skip = skip_list(&connected, &self.cfg.skip_displays, window);
        if window.is_some() && !connected.is_empty() && connected.iter().all(|d| skip.contains(d)) {
            ok = i18n::t().monitor_off_msg.into();
        }
        self.skipped = skip.clone();
        let _ = self.jobs.send(Job::Apply(preset.map(Box::new), skip, ok));
    }

    pub fn activate(&mut self, id: &str) {
        let Some(pre) = self.preset_mut(id).map(|p| p.clone()) else { return };
        self.preset = Some(pre.id.clone());

        let own_program = pre.apps.iter().any(|r| r.enabled && !r.pattern.trim().is_empty());
        if let Some(p) = self.cfg.profiles.iter_mut()
            .find(|p| !own_program && p.default_preset_id.as_deref() != Some(id) && p.presets.iter().any(|x| x.id == id))
        {
            p.default_preset_id = Some(pre.id.clone());
            self.save();
        }
        let msg = i18n::fmt1(i18n::t().applied_fmt, &pre.name);
        self.send(Some(pre), msg);
    }

    pub fn reset(&mut self) {
        (self.preset, self.applied) = (None, None);
        self.skipped = skip_list(&connected_monitors(), &self.cfg.skip_displays, None);
        let _ = self.jobs.send(Job::Reset(self.skipped.clone(), i18n::t().reset_message.into()));
    }

    pub fn auto_reset(&mut self) {
        self.preset = None;
        self.send(None, i18n::t().reset_message.into());
    }

    pub fn colors_screen(&self, id: &str, monitor: &str) -> bool {
        self.applied.as_deref() == Some(id) && !self.skipped.iter().any(|d| d == monitor)
    }

    pub fn compare(&mut self, vk: u32) {
        self.comparing = Some(vk);
        let keep = self.applied.clone();
        self.send(None, i18n::t().comparing_msg.into());
        self.applied = keep;
    }

    pub fn quit_job(&self) -> Job {
        Job::Quit(self.cfg.reset_on_exit)
    }

    pub fn reapply(&mut self) { self.reapply_saying(None) }

    pub fn reapply_saying(&mut self, note: Option<String>) {
        let pre = self.applied.clone().and_then(|id| self.preset_mut(&id).map(|p| p.clone()));
        match pre {
            Some(pre) => {
                let msg = note.unwrap_or_else(|| i18n::fmt1(i18n::t().applied_fmt, &pre.name));
                self.send(Some(pre), msg);
            }

            None => self.send(None, note.unwrap_or_else(|| i18n::t().reset_message.into())),
        }
    }

    pub fn monitors_changed(&mut self) {

        if self.comparing.is_none() { self.reapply(); }
    }

    pub fn hotkey_mut(&mut self, bind: &Bind) -> Option<&mut Option<Hotkey>> {
        match bind {
            Bind::Cycle(id) => self.profile_mut(id).map(|p| &mut p.cycle_hotkey),
            Bind::Reset(id) => self.profile_mut(id).map(|p| &mut p.reset_hotkey),
            Bind::Direct(id) => self.preset_mut(id).map(|p| &mut p.direct_hotkey),
            Bind::Compare => Some(&mut self.cfg.compare_hotkey),
        }
    }

    fn capture_key(&mut self, now: &[bool; 256], previous: &[bool; 256]) {
        let held = held_mods(now);
        let keys = || (1..255usize).filter(move |&vk| bindable(vk, held));
        let is_mod = |vk: usize| mod_bit(vk) != 0;

        let found = keys().find(|&vk| !is_mod(vk) && now[vk] && !previous[vk])

            .or_else(|| keys().find(|&vk| is_mod(vk) && !now[vk] && previous[vk] && !(vk == 0xA2 && now[0xA5])));
        let Some(vk) = found else { return };
        let Some(bind) = self.capture.take() else { return };
        let mods = held_mods(now) & !mod_bit(vk);
        if mods == 0 && vk == 0x1B { return self.say(i18n::t().key_unchanged); }
        let clear = mods == 0 && vk == 0x08;
        let mut name = String::new();
        for (bit, text) in [(CTRL, "Ctrl+"), (ALT, "Alt+"), (SHIFT, "Shift+"), (WIN, "Win+")] {
            if mods & bit != 0 { name += text; }
        }
        name += &sys::key_name(vk as u32);
        let value = (!clear).then(|| Hotkey { vk: vk as u32, name: name.clone(), code: name.clone(), mods });
        if let Some(slot) = self.hotkey_mut(&bind) { *slot = value; }
        self.say(if clear { i18n::t().key_cleared.into() } else { i18n::fmt1(i18n::t().key_assigned_fmt, name) });
        self.save();
    }

    fn hotkeys(&mut self, held: u8, pressed: &impl Fn(u32) -> bool) {
        let Some(prof) = self.current().cloned() else { return };
        let compare = self.cfg.compare_hotkey.clone();
        let all: Vec<&Hotkey> = [&prof.reset_hotkey, &prof.cycle_hotkey, &compare].into_iter()
            .chain(prof.presets.iter().map(|p| &p.direct_hotkey))
            .flatten()
            .collect();
        let hit = |h: &Option<Hotkey>| h.as_ref().is_some_and(|h| hotkey_hit(h, &all, held, pressed));

        let allowed = |p: &&Preset| !(self.foreign && bound_to_app(&self.cfg.profiles, &p.id));

        let same_key: Vec<&Preset> = prof.presets.iter().filter(|p| hit(&p.direct_hotkey)).filter(allowed).collect();
        let cycled = prof.next_preset(self.applied.as_deref()).filter(|p| hit(&prof.cycle_hotkey) && allowed(p));

        if hit(&prof.reset_hotkey) {
            self.reset();
        } else if let Some(next) = next_in(&same_key, self.applied.as_deref()) {
            self.activate(&next.id);
        } else if let Some(next) = cycled {
            self.activate(&next.id);
        } else if let Some(key) = compare.as_ref().filter(|_| hit(&compare) && self.applied.is_some()) {
            self.compare(key.vk);
        }
    }

    fn end_compare(&mut self, now: &[bool; 256]) -> bool {
        let Some(vk) = self.comparing else { return false };
        if now.get(vk as usize) == Some(&true) { return false; }
        self.comparing = None;
        if self.applied.is_some() { self.reapply(); }
        true
    }

    fn watch_window(&mut self, title: &str, exe: &str, device: &str) -> bool {
        let short: String = title.chars().take(36).collect();
        let window = if !exe.is_empty() { exe.to_string() } else if !short.is_empty() { short } else { "—".into() };
        let changed = window != self.window;
        self.window = window;
        if !self.auto {
            self.foreign = false;

            self.last_match = None;
            self.screen = None;
            return changed;
        }
        let found = find_match(&self.cfg.profiles, title, exe).map(|(p, pre)| (p.id.clone(), pre.id.clone()));
        self.foreign = found.is_none();

        let same_profile = found.as_ref().is_none_or(|(p, _)| self.current().is_some_and(|c| c.id == *p));
        let screen = found.is_some().then(|| device.to_string());
        let moved = screen != self.screen;
        self.screen = screen;

        let leaked = found.is_none() && self.applied.as_ref().is_some_and(|id| bound_to_app(&self.cfg.profiles, id));

        let on_screen = found.as_ref().zip(self.last_match.as_ref())
            .is_some_and(|(new, old)| new.0 == old.0 && self.applied.as_ref() == Some(&new.1));
        if (found == self.last_match || on_screen) && same_profile && !leaked {
            self.last_match = found;

            if moved && self.last_match.is_some() && self.applied.is_some() {
                self.reapply();
                return true;
            }
            return changed;
        }
        let next = found.as_ref().and_then(|(profile, preset)| {
            let index = self.cfg.profiles.iter().position(|p| p.id == *profile)?;
            let pre = self.cfg.profiles[index].presets.iter().find(|p| p.id == *preset)?;
            Some((index, pre.clone()))
        });
        self.last_match = found;
        match next {
            Some((index, pre)) => {

                self.profile = index;
                self.preset = Some(pre.id.clone());
                let msg = i18n::fmt2(i18n::t().auto_applied_fmt, &self.cfg.profiles[index].name, &pre.name);
                self.send(Some(pre), msg);
            }
            None => {
                self.preset = None;
                self.send(None, i18n::t().unmatched_reset.into());
            }
        }
        true
    }
}

const MODS: [(usize, u8); 5] = [(0x11, CTRL), (0x12, ALT), (0x10, SHIFT), (0x5B, WIN), (0x5C, WIN)];

fn held_mods(down: &[bool; 256]) -> u8 {
    MODS.iter().filter(|m| down[m.0]).fold(0, |bits, m| bits | m.1)
}

fn mod_bit(vk: usize) -> u8 {
    match vk {
        0x10 | 0xA0 | 0xA1 => SHIFT,
        0x11 | 0xA2 | 0xA3 => CTRL,
        0x12 | 0xA4 | 0xA5 => ALT,
        0x5B | 0x5C => WIN,
        _ => 0,
    }
}

fn connected_monitors() -> Vec<String> {
    sys::monitors().into_iter().map(|m| m.device).collect()
}

fn monitor_signature() -> Vec<String> {
    sys::monitors().into_iter().map(|m| format!("{}|{}", m.label, m.gpu)).collect()
}

fn repaint_if_visible(ctx: &egui::Context) {
    if win::window_visible() { ctx.request_repaint(); }
}

pub fn spawn_driver(shared: Shared, rx: Receiver<Job>, ctx: egui::Context) -> JoinHandle<()> {
    thread::spawn(move || {
        let path = lock(&shared).path.with_file_name("originals.json");
        let (mut hw, warning) = sys::Hardware::new(path);
        if let Some(w) = warning { lock(&shared).fail(w); }
        while let Ok(mut job) = rx.recv() {

            while matches!(job, Job::Apply(..)) {
                match rx.try_recv() {
                    Ok(next) => job = next,
                    Err(_) => break,
                }
            }
            let (result, ok) = match job {
                Job::Apply(preset, skip, ok) => (hw.apply(preset.as_deref(), &skip, false), ok),
                Job::Reset(skip, ok) => (hw.apply(None, &skip, true), ok),
                Job::Quit(reset) => {
                    if reset { let _ = hw.apply(None, &[], false); }
                    break;
                }
            };
            let mut s = lock(&shared);
            match result {
                Ok(()) => s.say(ok),
                Err(e) => s.fail(i18n::fmt1(i18n::t().driver_error_fmt, e)),
            }
            drop(s);
            repaint_if_visible(&ctx);
            thread::sleep(Duration::from_millis(100));
        }
        win::DRIVER_DONE.store(true, Ordering::SeqCst);
    })
}

const KEY_POLL: Duration = Duration::from_millis(30);
const WINDOW_POLL: Duration = Duration::from_millis(100);
const MONITOR_POLL: Duration = Duration::from_secs(1);

pub fn spawn_watcher(shared: Shared, ctx: egui::Context) {
    thread::spawn(move || {
        let mut previous = sys::keys_down();
        let mut last_window = Instant::now();
        let mut last_monitors = Instant::now();
        let mut screens = Settled::new(monitor_signature());
        loop {
            thread::sleep(KEY_POLL);
            let now = sys::keys_down();
            let pressed = |vk: u32| now.get(vk as usize) == Some(&true) && previous.get(vk as usize) == Some(&false);
            let any = (0..256).any(pressed);

            let front = (last_window.elapsed() >= WINDOW_POLL).then(|| {
                last_window = Instant::now();
                sys::foreground()
            }).flatten();
            let monitors = (last_monitors.elapsed() >= MONITOR_POLL).then(|| {
                last_monitors = Instant::now();
                monitor_signature()
            });
            let own_window = win::in_front();
            let mut s = lock(&shared);

            if own_window { s.foreign = false; }

            let cancelled = !own_window && s.capture.take().is_some();
            if cancelled { s.say(i18n::t().key_unchanged); }
            let capturing = s.capture.is_some();
            let released = capturing && (0..256).any(|vk| previous[vk] && !now[vk]);
            let typing = own_window && s.typing;
            if capturing { s.capture_key(&now, &previous) } else if any && !typing { s.hotkeys(held_mods(&now), &pressed) }

            let mut repaint = cancelled || (capturing && (any || released));
            if monitors.is_some_and(|list| screens.changed(list)) {
                s.monitors_changed();
                repaint = true;
            }
            repaint |= s.end_compare(&now);
            if let Some((title, exe, device)) = front { repaint |= s.watch_window(&title, &exe, &device); }
            drop(s);
            if repaint { repaint_if_visible(&ctx); }
            previous = now;
        }
    });
}

pub fn new_shared(path: PathBuf) -> (Shared, Receiver<Job>) {
    let (cfg, warning, writable) = load_config(&path);
    let (jobs, rx) = channel();
    let mut state = State {
        cfg, path, writable, profile: 0, preset: None, applied: None, auto: true, foreign: false, typing: false, capture: None, comparing: None,
        status: i18n::t().ready.into(), error: false, unsaved: None, window: "—".into(), screen: None, skipped: Vec::new(), last_match: None, jobs,
    };
    state.select_profile(0);
    if let Some(w) = warning { state.fail(w); }
    (Arc::new(Mutex::new(state)), rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_key_cycles_presets() {
        let path = std::env::temp_dir().join(gen_id("cg"));
        let (shared, _rx) = new_shared(path.clone());
        let mut s = lock(&shared);
        let key = Hotkey { vk: 0x78, ..Default::default() };
        let presets = ["a", "b", "c"].map(|id| Preset { id: id.into(), direct_hotkey: Some(key.clone()), ..Default::default() });
        s.cfg.profiles = vec![Profile { presets: presets.to_vec(), ..Default::default() }];
        s.profile = 0;
        for expected in ["a", "b", "c", "a"] {
            s.hotkeys(0, &|vk| vk == 0x78);
            assert_eq!(s.applied.as_deref(), Some(expected));
        }
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn preview_does_not_repeat_screen_color() {
        let path = std::env::temp_dir().join(gen_id("cg"));
        let (shared, _rx) = new_shared(path.clone());
        let mut s = lock(&shared);
        s.cfg.profiles = vec![Profile { presets: vec![Preset { id: "a".into(), ..Default::default() }], ..Default::default() }];
        assert!(!s.colors_screen("a", "one"));
        s.activate("a");
        assert!(s.colors_screen("a", "one"));
        assert!(!s.colors_screen("b", "one"));
        s.skipped = vec!["two".into()];
        assert!(!s.colors_screen("a", "two"));
        s.reset();
        assert!(!s.colors_screen("a", "one"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn color_stays_in_its_window() {
        let path = std::env::temp_dir().join(gen_id("cg"));
        std::fs::write(&path, include_str!("test_config.json")).unwrap();
        let (shared, rx) = new_shared(path.clone());
        let mut s = lock(&shared);
        s.cfg.profiles[3].apps.clear();
        let (one, two) = (r"\\.\DISPLAY1", r"\\.\DISPLAY2");
        let on = |s: &State| s.applied.clone().unwrap_or_default();

        s.activate("pre_beta_day");
        s.watch_window("Чужое окно", "other.exe", one);
        assert_eq!(on(&s), "");

        s.watch_window("Beta", "beta.exe", one);
        assert_eq!(on(&s), "pre_beta_day");

        s.activate("pre_beta_night");
        s.watch_window("Beta", "beta.exe", two);
        assert_eq!((on(&s).as_str(), s.screen.as_deref()), ("pre_beta_night", Some(two)));
        let Some(Job::Apply(Some(_), skip, _)) = rx.try_iter().last() else { panic!("нет задания драйверу") };
        assert!(!skip.iter().any(|d| d == two));
        s.watch_window("Чужое окно", "other.exe", one);
        assert_eq!((on(&s).as_str(), s.screen.as_deref()), ("", None));

        s.watch_window("Beta", "beta.exe", one);
        assert_eq!(on(&s), "pre_beta_night");
        assert!(read_config(&path).unwrap().profiles.iter().any(|p| p.default_preset_id.as_deref() == Some("pre_beta_night")));

        s.watch_window("Beta", "beta.exe", "");
        let Some(Job::Apply(Some(_), skip, _)) = rx.try_iter().last() else { panic!("нет задания драйверу") };
        assert!(skip.is_empty());
        s.watch_window("Чужое окно", "other.exe", one);

        s.activate("pre_delta_one");
        s.watch_window("Чужое окно", "other.exe", one);
        assert_eq!(on(&s), "pre_delta_one");

        s.watch_window("Beta", "beta.exe", one);
        s.activate("pre_beta_day");
        let _ = rx.try_iter().count();
        s.watch_window("Beta", "beta.exe", one);
        assert!(rx.try_recv().is_err());

        s.auto = false;
        s.watch_window("Beta", "beta.exe", one);
        s.reset();
        s.auto = true;
        s.watch_window("Beta", "beta.exe", one);
        assert_eq!(on(&s), "pre_beta_day");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn one_key_does_one_thing() {
        let path = std::env::temp_dir().join(gen_id("cg"));
        let (shared, _rx) = new_shared(path.clone());
        let mut s = lock(&shared);
        let key = Some(Hotkey { vk: 0x77, ..Default::default() });
        let pre = |id: &str, direct_hotkey| Preset { id: id.into(), direct_hotkey, ..Default::default() };
        s.cfg.profiles = vec![Profile { cycle_hotkey: key.clone(), presets: vec![pre("a", key.clone()), pre("b", None)], ..Default::default() }];
        s.hotkeys(0, &|vk| vk == 0x77);
        assert_eq!(s.applied.as_deref(), Some("a"));
        s.cfg.profiles[0].presets[0].direct_hotkey = None;
        s.cfg.profiles[0].reset_hotkey = key;
        s.hotkeys(0, &|vk| vk == 0x77);
        assert_eq!(s.applied, None);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn preset_with_own_program_is_not_game_default() {
        let path = std::env::temp_dir().join(gen_id("cg"));
        let (shared, _rx) = new_shared(path.clone());
        let mut s = lock(&shared);
        let pre = |id: &str, apps| Preset { id: id.into(), apps, ..Default::default() };
        s.cfg.profiles = vec![Profile {
            auto_switch: true, default_preset_id: Some("a".into()), apps: vec![exe_rule("game.exe")],
            presets: vec![pre("a", vec![]), pre("b", vec![exe_rule("other.exe")])], ..Default::default()
        }];
        s.activate("b");
        s.watch_window("Чужое окно", "other.exe", "one");
        s.watch_window("Игра", "game.exe", "one");
        assert_eq!(s.applied.as_deref(), Some("a"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn preset_keys_are_ignored_in_foreign_window() {
        let path = std::env::temp_dir().join(gen_id("cg"));
        let (shared, rx) = new_shared(path.clone());
        let mut s = lock(&shared);
        let key = |vk| Some(Hotkey { vk, ..Default::default() });
        let pre = |id: &str, direct_hotkey| Preset { id: id.into(), direct_hotkey, ..Default::default() };
        s.cfg.profiles = vec![Profile {
            auto_switch: true, default_preset_id: Some("a".into()), apps: vec![exe_rule("game.exe")],
            cycle_hotkey: key(0x78), reset_hotkey: key(0x79), presets: vec![pre("a", None), pre("b", key(0x77))], ..Default::default()
        }];
        s.watch_window("Чужое окно", "other.exe", "one");
        let _ = rx.try_iter().count();
        for vk in [0x77, 0x78] {
            s.hotkeys(0, &|k| k == vk);
            assert!(rx.try_recv().is_err());
            assert_eq!(s.cfg.profiles[0].default_preset_id.as_deref(), Some("a"));
        }

        s.hotkeys(0, &|k| k == 0x79);
        assert!(matches!(rx.try_recv(), Ok(Job::Reset(..))));
        s.watch_window("Игра", "game.exe", "one");
        s.hotkeys(0, &|k| k == 0x77);
        assert_eq!(s.applied.as_deref(), Some("b"));

        s.watch_window("Чужое окно", "other.exe", "one");
        s.auto = false;
        s.watch_window("Чужое окно", "other.exe", "one");
        s.hotkeys(0, &|k| k == 0x77);
        assert_eq!(s.applied.as_deref(), Some("b"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn save_error_survives_next_message() {
        let path = std::env::temp_dir().join(gen_id("cg")).join("config.json");
        let (shared, _rx) = new_shared(path);
        let mut s = lock(&shared);
        s.cfg.profiles = vec![Profile { presets: vec![Preset { id: "a".into(), ..Default::default() }], ..Default::default() }];
        s.activate("a");
        s.say("Применено");
        assert!(s.unsaved.is_some());
        s.path = std::env::temp_dir().join(gen_id("cg"));
        s.save();
        assert!(s.unsaved.is_none());
        std::fs::remove_file(&s.path).unwrap();
    }

    #[test]
    fn right_alt_is_assigned_as_right_alt() {
        let path = std::env::temp_dir().join(gen_id("cg"));
        let (shared, _rx) = new_shared(path.clone());
        let mut s = lock(&shared);
        let keys = |list: &[usize]| {
            let mut d = [false; 256];
            list.iter().for_each(|&k| d[k] = true);
            drop_altgr(&mut d);
            d
        };

        let altgr = keys(&[0x11, 0xA2, 0x12, 0xA5]);
        s.capture = Some(Bind::Compare);
        s.capture_key(&altgr, &keys(&[]));
        s.capture_key(&keys(&[]), &altgr);
        let key = s.cfg.compare_hotkey.clone().unwrap();
        assert_eq!((key.vk, key.mods, key.name.as_str()), (0xA5, 0, "Right Alt"));

        s.capture = Some(Bind::Compare);
        s.capture_key(&altgr, &keys(&[0x11, 0xA2]));
        assert!(s.capture.is_some());
        s.capture_key(&keys(&[]), &altgr);
        assert_eq!(s.cfg.compare_hotkey.as_ref().unwrap().vk, 0xA5);

        s.capture = Some(Bind::Compare);
        s.capture_key(&keys(&[0x11, 0xA3, 0x77]), &keys(&[0x11, 0xA3]));
        assert_eq!(s.cfg.compare_hotkey.as_ref().unwrap().name, "Ctrl+F8");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn only_user_reset_is_explicit() {
        let path = std::env::temp_dir().join(gen_id("cg"));
        let (shared, rx) = new_shared(path.clone());
        let mut s = lock(&shared);
        s.reset();
        assert!(matches!(rx.try_recv(), Ok(Job::Reset(..))));
        s.reapply();
        assert!(matches!(rx.try_recv(), Ok(Job::Apply(None, ..))));
        s.compare(1);
        assert!(matches!(rx.try_recv(), Ok(Job::Apply(None, ..))));
        assert!(matches!(s.quit_job(), Job::Quit(true)));
        let _ = std::fs::remove_file(path);
    }
}
