use crate::logic::{drop_altgr, gamma_ramp, matches_rule, needs_driver, safe_ramp, targets, vendor_from_id, GpuVendor, Original, Originals, Preset, Rule, Values};
use crate::nvidia::Nvidia;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, EnumDisplayDevicesW, GetMonitorInfoW, MonitorFromWindow, DISPLAY_DEVICEW, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
    DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICE_PRIMARY_DEVICE,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyNameTextW, MapVirtualKeyW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClientRect, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
};

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

unsafe extern "system" fn adl_alloc(size: i32) -> *mut c_void { malloc(size as usize) }

const ADL_TEMPERATURE: i32 = 16;

const ADL_KINDS: [i32; 5] = [1, 2, 4, 8, ADL_TEMPERATURE];
const TEMP_SOURCE_EDID: i32 = 32;
const TEMP_SOURCE_USER: i32 = 64;

#[repr(C)]
struct DisplayInfo {
    logical: i32, physical: i32, adapter: i32, physical_adapter: i32, controller: i32,
    name: [u8; 256], manufacturer: [u8; 256],
    kind: i32, output: i32, connector: i32, mask: i32, value: i32,
}

#[repr(C)]
struct AdapterInfo {
    size: i32, index: i32, udid: [u8; 256], bus: i32, device: i32, function: i32, vendor: i32,
    adapter_name: [u8; 256], display_name: [u8; 256], present: i32, exist: i32,
    driver_path: [u8; 256], driver_path_ext: [u8; 256], pnp: [u8; 256], os_display_index: i32,
}
type Adapters = unsafe extern "C" fn(*mut AdapterInfo, i32) -> i32;

type Create = unsafe extern "C" fn(unsafe extern "system" fn(i32) -> *mut c_void, i32) -> i32;
type Destroy = unsafe extern "C" fn() -> i32;
type AdapterCount = unsafe extern "C" fn(*mut i32) -> i32;
type Displays = unsafe extern "C" fn(i32, *mut i32, *mut *mut DisplayInfo, i32) -> i32;
type ColorGet = unsafe extern "C" fn(i32, i32, i32, *mut i32, *mut i32, *mut i32, *mut i32, *mut i32) -> i32;
type ColorSet = unsafe extern "C" fn(i32, i32, i32, i32) -> i32;
type SourceGet = unsafe extern "C" fn(i32, i32, *mut i32) -> i32;
type SourceSet = unsafe extern "C" fn(i32, i32, i32) -> i32;

struct Adl {
    adapters: Adapters,
    create: Create, destroy: Destroy, count: AdapterCount, displays: Displays,
    color_get: ColorGet, color_set: ColorSet, source_get: SourceGet, source_set: SourceSet,
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

impl Adl {
    unsafe fn load() -> Result<Self, String> {

        let dll = LoadLibraryExW(wide("atiadlxx.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if dll.is_null() { return Err(crate::i18n::t().err_adl_missing.into()); }
        macro_rules! f {
            ($name:literal, $ty:ty) => {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(
                    GetProcAddress(dll, concat!($name, "\0").as_ptr())
                        .ok_or_else(|| crate::i18n::fmt1(crate::i18n::t().err_adl_func_fmt, $name))?,
                )
            };
        }
        Ok(Adl {
            adapters: f!("ADL_Adapter_AdapterInfo_Get", Adapters),
            create: f!("ADL_Main_Control_Create", Create),
            destroy: f!("ADL_Main_Control_Destroy", Destroy),
            count: f!("ADL_Adapter_NumberOfAdapters_Get", AdapterCount),
            displays: f!("ADL_Display_DisplayInfo_Get", Displays),
            color_get: f!("ADL_Display_Color_Get", ColorGet),
            color_set: f!("ADL_Display_Color_Set", ColorSet),
            source_get: f!("ADL_Display_ColorTemperatureSource_Get", SourceGet),
            source_set: f!("ADL_Display_ColorTemperatureSource_Set", SourceSet),
        })
    }

    unsafe fn active_displays(&self) -> Vec<(i32, i32)> {
        let mut count = 0;
        (self.count)(&mut count);
        let mut found = std::collections::BTreeSet::new();
        for a in 0..count {
            let (mut n, mut info) = (0, null_mut::<DisplayInfo>());
            if (self.displays)(a, &mut n, &mut info, 0) == 0 && !info.is_null() {
                for d in std::slice::from_raw_parts(info, n as usize) {
                    if d.value & 3 == 3 { found.insert((d.adapter, d.logical)); }
                }
            }
            if !info.is_null() { free(info.cast()); }
        }
        if found.is_empty() { found.insert((0, 0)); }
        found.into_iter().collect()
    }

    unsafe fn device_names(&self) -> HashMap<i32, String> {
        let mut count = 0;
        (self.count)(&mut count);
        let mut info: Vec<AdapterInfo> = (0..count.max(0)).map(|_| std::mem::zeroed()).collect();
        let bytes = std::mem::size_of_val(info.as_slice()) as i32;
        if info.is_empty() || (self.adapters)(info.as_mut_ptr(), bytes) != 0 { return HashMap::new(); }
        info.iter().map(|a| {
            let end = a.display_name.iter().position(|&c| c == 0).unwrap_or(256);
            (a.index, String::from_utf8_lossy(&a.display_name[..end]).into_owned())
        }).collect()
    }

    unsafe fn set_source(&self, a: i32, d: i32, source: i32) -> bool {
        let mut current = 0;
        if (self.source_get)(a, d, &mut current) == 0 && current == source { return true; }
        (self.source_set)(a, d, source) == 0
    }
}

#[derive(Default)]
pub struct Hardware {
    adl: Option<Adl>,
    nvidia: Option<Nvidia>,

    temp_source: HashMap<(i32, i32), i32>,
    originals: Originals,
}

impl Hardware {

    pub fn new(path: PathBuf) -> (Self, Option<String>) {
        let (originals, warning) = Originals::load(path);
        (Hardware { originals, ..Default::default() }, warning)
    }

    pub fn apply(&mut self, preset: Option<&Preset>, skip: &[String], explicit: bool) -> Result<(), String> {
        let preset = preset.filter(|p| !p.use_driver_default);
        let auto = preset.is_none() && !explicit;
        let connected: HashSet<String> = monitors().into_iter().map(|m| m.device).collect();
        let touched: HashSet<String> = self.originals.monitors.keys().cloned().collect();
        let selected = targets(&connected, skip, &touched, auto);

        let stale: HashSet<String> = touched.difference(&selected).filter(|d| connected.contains(*d)).cloned().collect();
        let restored = self.restore(&stale);
        if selected.is_empty() {

            return if connected.is_empty() && !auto { Err(crate::i18n::t().err_no_monitor.into()) } else { restored };
        }
        if preset.is_none() { return self.restore(&selected).and(restored); }
        let saved = self.remember(&selected);
        self.apply_to(preset, &selected).and(saved).and(restored)
    }

    fn remember(&mut self, devices: &HashSet<String>) -> Result<(), String> {
        let new: HashSet<String> = devices.iter().filter(|d| !self.originals.monitors.contains_key(*d)).cloned().collect();
        if new.is_empty() { return self.originals.save(); }
        if self.nvidia.is_none() { self.nvidia = Nvidia::load(); }
        let others: HashSet<String> = new.iter()
            .filter(|d| self.nvidia.as_ref().and_then(|n| n.display(d)).is_none())
            .cloned().collect();
        let mut amd = if others.is_empty() { HashMap::new() } else { self.read_amd(&others) };
        for device in &new {
            let mut original = amd.remove(device).unwrap_or_default();
            original.ramp = get_gamma(device);
            if let Some(nvidia) = &self.nvidia {
                if let Some(display) = nvidia.display(device) { (original.vibrance, original.hue) = nvidia.read(display); }
            }
            self.originals.remember(device, original);
        }
        self.originals.save()
    }

    fn read_amd(&mut self, targets: &HashSet<String>) -> HashMap<String, Original> {
        let mut found: HashMap<String, Original> = HashMap::new();

        unsafe {
            if self.adl.is_none() { self.adl = Adl::load().ok(); }
            let Some(adl) = &self.adl else { return found };
            if (adl.create)(adl_alloc, 1) != 0 { return found; }
            let names = adl.device_names();
            for (a, d) in adl.active_displays() {
                let Some(name) = names.get(&a).filter(|n| targets.contains(*n)) else { continue };

                let original = found.entry(name.clone()).or_default();
                for kind in ADL_KINDS {
                    let (mut cur, mut def, mut lo, mut hi, mut step) = (0, 0, 0, 0, 0);
                    if (adl.color_get)(a, d, kind, &mut cur, &mut def, &mut lo, &mut hi, &mut step) == 0 {
                        original.amd.entry(kind).or_insert(cur);
                    }
                }
                let mut source = 0;
                if (adl.source_get)(a, d, &mut source) == 0 { original.temp_source.get_or_insert(source); }
            }
            (adl.destroy)();
        }
        found
    }

    fn restore(&mut self, devices: &HashSet<String>) -> Result<(), String> {
        let mut result = Ok(());
        for device in devices {
            let one = self.apply_to(None, &HashSet::from([device.clone()])).and_then(|_| {
                if self.driver_missing(device) {
                    return Err(crate::i18n::fmt1(crate::i18n::t().err_restore_no_driver_fmt, device));
                }
                self.originals.forget(device)
            });
            result = result.and(one);
        }
        result
    }

    fn driver_missing(&self, device: &str) -> bool {
        let Some(o) = self.originals.monitors.get(device) else { return false };
        let nvidia = (o.vibrance.is_some() || o.hue.is_some()) && self.nvidia.as_ref().and_then(|n| n.display(device)).is_none();
        nvidia || (!o.amd.is_empty() && self.adl.is_none())
    }

    fn apply_to(&mut self, preset: Option<&Preset>, targets: &HashSet<String>) -> Result<(), String> {
        let preset = preset.filter(|p| !p.use_driver_default);
        let v = preset.map(|p| p.values).unwrap_or_default();
        let values = [(1, v.brightness), (2, v.contrast), (4, v.saturation), (8, v.hue), (ADL_TEMPERATURE, v.temperature)];
        let temp_on = preset.map(|p| p.temperature_enabled.unwrap_or(true));

        if self.nvidia.is_none() { self.nvidia = Nvidia::load(); }
        let on_nvidia: HashMap<&String, _> = targets.iter()
            .filter_map(|d| Some((d, self.nvidia.as_ref()?.display(d)?)))
            .collect();
        let others: HashSet<String> = targets.iter().filter(|d| !on_nvidia.contains_key(d)).cloned().collect();
        let mut amd = if others.is_empty() { Ok(()) } else { self.apply_amd(&values, temp_on, &others) };
        if self.adl.is_none() {

            amd = if needs_driver(preset) {
                amd.map_err(|e| crate::i18n::fmt1(crate::i18n::t().err_sat_hue_vendor_fmt, e))
            } else {
                Ok(())
            };
        }

        let results: Vec<_> = targets.iter().map(|device| {
            let display = on_nvidia.get(device).copied();
            let v = preset.map(|p| p.values).unwrap_or_default();

            let v = if display.is_some() || self.adl.is_none() { v } else { Values { gamma: v.gamma, ..Default::default() } };
            let original = self.originals.monitors.get(device).filter(|_| preset.is_none());

            let ramp = match original.and_then(|o| o.ramp.as_deref()).filter(|r| r.len() == 3 * 256) {
                Some(saved) => set_gamma(saved, device),
                None => set_gamma(gamma_ramp(v, temp_on.unwrap_or(false)).as_flattened(), device),
            };
            let color = match (display, self.nvidia.as_ref()) {
                (Some(display), Some(nvidia)) => nvidia.apply(preset, display, original),
                _ => Ok(()),
            };
            ramp.and(color)
        }).collect();
        results.into_iter().collect::<Result<(), String>>().and(amd)
    }

    fn apply_amd(&mut self, values: &[(i32, Option<f64>)], temp_on: Option<bool>, targets: &HashSet<String>) -> Result<(), String> {
        let restore = temp_on.is_none();
        let (mut failed, mut seen) = (false, HashSet::new());

        unsafe {
            if self.adl.is_none() { self.adl = Some(Adl::load()?); }
            let adl = self.adl.as_ref().unwrap();
            if (adl.create)(adl_alloc, 1) != 0 { return Err(crate::i18n::t().err_adl_init.into()); }
            let names = adl.device_names();
            for (a, d) in adl.active_displays() {
                let name = names.get(&a);
                if name.is_some_and(|n| !n.is_empty() && !targets.contains(n)) { continue; }
                if let Some(name) = name { seen.insert(name.clone()); }
                let original = name.and_then(|n| self.originals.monitors.get(n)).filter(|_| restore);
                if let Some(on) = temp_on {
                    let mut current = 0;
                    if !self.temp_source.contains_key(&(a, d)) && (adl.source_get)(a, d, &mut current) == 0 {
                        self.temp_source.insert((a, d), current);
                    }
                    if self.temp_source.contains_key(&(a, d)) {
                        adl.set_source(a, d, if on { TEMP_SOURCE_USER } else { TEMP_SOURCE_EDID });
                    }
                }
                for &(kind, value) in values {
                    if kind == ADL_TEMPERATURE && temp_on == Some(false) { continue; }
                    let (mut cur, mut def, mut lo, mut hi, mut step) = (0, 0, 0, 0, 0);
                    if (adl.color_get)(a, d, kind, &mut cur, &mut def, &mut lo, &mut hi, &mut step) != 0 { continue; }
                    let target = original.and_then(|o| o.amd.get(&kind).copied())
                        .or(value.map(|x| x.round() as i32))
                        .map_or(def, |x| x.min(hi).max(lo));
                    if target != cur && (adl.color_set)(a, d, kind, target) != 0 { failed |= original.is_some(); }
                }

                if restore {
                    let own = self.temp_source.remove(&(a, d));
                    if let Some(source) = original.and_then(|o| o.temp_source).or(own) {
                        if !adl.set_source(a, d, source) { failed |= original.is_some(); }
                    }
                }
            }
            (adl.destroy)();
        }
        let missed = restore && targets.iter()
            .any(|t| !seen.contains(t) && self.originals.monitors.get(t).is_some_and(|o| !o.amd.is_empty()));
        if failed || missed { return Err(crate::i18n::t().err_amd_restore.into()); }
        Ok(())
    }
}

fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())])
}

pub struct Monitor { pub device: String, pub label: String, pub gpu: String, pub vendor: GpuVendor }

pub fn monitors() -> Vec<Monitor> {
    let blank = || {

        let mut d: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        d.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        d
    };
    let mut found = Vec::new();
    for i in 0.. {
        let mut adapter = blank();
        if unsafe { EnumDisplayDevicesW(null(), i, &mut adapter, 0) } == 0 { break; }
        if adapter.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 { continue; }
        let mut screen = blank();
        unsafe { EnumDisplayDevicesW(adapter.DeviceName.as_ptr(), 0, &mut screen, 0) };
        let device = text(&adapter.DeviceName);
        let gpu = text(&adapter.DeviceString);
        let vendor = vendor_from_id(&text(&adapter.DeviceID), &gpu);
        let primary = if adapter.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0 { crate::i18n::t().primary_suffix } else { "" };
        let label = format!("{} — {}{primary}", device.trim_start_matches(['\\', '.']), text(&screen.DeviceString));
        found.push(Monitor { device, label, gpu, vendor });
    }
    found
}

fn get_gamma(device: &str) -> Option<Vec<u16>> {
    let name = wide(device);
    let mut ramp = vec![0u16; 3 * 256];

    unsafe {
        let dc = CreateDCW(name.as_ptr(), null(), null(), null());
        if dc.is_null() { return None; }
        let ok = GetDeviceGammaRamp(dc, ramp.as_mut_ptr().cast());
        DeleteDC(dc);
        (ok != 0).then_some(ramp)
    }
}

fn set_gamma(ramp: &[u16], device: &str) -> Result<(), String> {
    let name = wide(device);

    let apply = |data: &[u16]| unsafe {
        let dc = CreateDCW(name.as_ptr(), null(), null(), null());
        if dc.is_null() { return 0; }
        let ok = SetDeviceGammaRamp(dc, data.as_ptr().cast());
        DeleteDC(dc);
        ok
    };
    if apply(ramp) == 0 && apply(&safe_ramp(ramp)) == 0 {
        return Err(crate::i18n::t().err_gamma_rejected.into());
    }
    Ok(())
}

fn window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn window_process(hwnd: HWND) -> (String, u32) {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() { return (String::new(), pid); }
        let (mut buf, mut size) = ([0u16; 1024], 1024u32);
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        if ok == 0 { return (String::new(), pid); }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        (path.rsplit('\\').next().unwrap_or_default().to_string(), pid)
    }
}

pub fn window_monitor(hwnd: HWND) -> String {

    unsafe {
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), (&mut info as *mut MONITORINFOEXW).cast());
        text(&info.szDevice)
    }
}

pub fn foreground() -> Option<(String, String, String)> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() { return None; }
    let (exe, pid) = window_process(hwnd);

    if pid == std::process::id() { return None; }
    Some((window_title(hwnd), exe, window_monitor(hwnd)))
}

unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
    let found = &mut *(data as *mut Vec<(String, String)>);
    if IsWindowVisible(hwnd) != 0 {
        let title = window_title(hwnd);
        let (exe, pid) = window_process(hwnd);
        if !title.is_empty() && !exe.is_empty() && pid != std::process::id() {
            found.push((exe, title));
        }
    }
    1
}

pub fn running_apps() -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    unsafe { EnumWindows(Some(visit), &mut found as *mut _ as LPARAM) };
    found.sort_by_key(|a| a.0.to_lowercase());
    found.dedup_by_key(|a| a.0.to_lowercase());
    found
}

struct Search<'a> { rules: &'a [Rule], shown: Option<HWND>, minimized: Option<HWND> }

unsafe extern "system" fn match_window(hwnd: HWND, data: LPARAM) -> BOOL {
    let search = &mut *(data as *mut Search);
    if IsWindowVisible(hwnd) == 0 { return 1; }
    let (exe, pid) = window_process(hwnd);
    if pid == std::process::id() { return 1; }
    let title = window_title(hwnd);
    if !search.rules.iter().any(|r| matches_rule(&title, r, &exe)) { return 1; }
    if IsIconic(hwnd) != 0 {
        search.minimized.get_or_insert(hwnd);
        return 1;
    }
    let mut rect: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rect);

    if rect.right < 200 || rect.bottom < 150 { return 1; }
    search.shown = Some(hwnd);
    0
}

pub fn find_window(rules: &[Rule]) -> Option<(HWND, bool)> {
    let mut search = Search { rules, shown: None, minimized: None };
    unsafe { EnumWindows(Some(match_window), &mut search as *mut _ as LPARAM) };
    search.shown.map(|w| (w, false)).or_else(|| search.minimized.map(|w| (w, true)))
}

pub fn keys_down() -> [bool; 256] {
    let mut down = std::array::from_fn(|vk| unsafe { GetAsyncKeyState(vk as i32) } < 0);
    drop_altgr(&mut down);
    down
}

pub fn key_name(vk: u32) -> String {
    let tr = crate::i18n::t();
    match vk {
        1 => tr.key_lmb.into(),
        2 => tr.key_rmb.into(),
        4 => tr.key_mmb.into(),
        5 => tr.key_mouse4.into(),
        6 => tr.key_mouse5.into(),
        0x13 => "Pause".into(),
        0x2C => "PrintScreen".into(),
        0x5B => "Left Win".into(),
        0x5C => "Right Win".into(),
        0x5D => "Menu".into(),
        0x6F => "Num /".into(),
        0x90 => "NumLock".into(),
        0xA0 => "Left Shift".into(),
        0xA1 => "Right Shift".into(),
        0xA2 => "Left Ctrl".into(),
        0xA3 => "Right Ctrl".into(),
        0xA4 => "Left Alt".into(),
        0xA5 => "Right Alt".into(),
        0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => {
            let mut scan = unsafe { MapVirtualKeyW(vk, 0) } as i32;
            if (0x21..=0x2E).contains(&vk) { scan |= 0x100; }
            let mut buf = [0u16; 64];
            let n = unsafe { GetKeyNameTextW(scan << 16, buf.as_mut_ptr(), 64) };
            if n > 0 { String::from_utf16_lossy(&buf[..n as usize]) } else { format!("VK {vk}") }
        }
    }
}
