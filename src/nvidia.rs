use crate::logic::{vibrance_level, Original, Preset};
use std::ffi::{c_void, CString};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

pub type Display = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct Dvc { version: u32, current: i32, min: i32, max: i32, default: i32 }
#[repr(C)]
#[derive(Default)]
struct Hue { version: u32, current: i32, default: i32 }

fn version<T>() -> u32 { std::mem::size_of::<T>() as u32 | 1 << 16 }

type Query = unsafe extern "C" fn(u32) -> *const c_void;
type Initialize = unsafe extern "C" fn() -> i32;
type FindDisplay = unsafe extern "C" fn(*const u8, *mut Display) -> i32;
type DvcCall = unsafe extern "C" fn(Display, u32, *mut Dvc) -> i32;
type HueGet = unsafe extern "C" fn(Display, u32, *mut Hue) -> i32;
type HueSet = unsafe extern "C" fn(Display, u32, i32) -> i32;

pub struct Nvidia {
    find: FindDisplay, dvc_get: DvcCall, dvc_set: DvcCall, hue_get: HueGet, hue_set: HueSet,
}

impl Nvidia {

    pub fn load() -> Option<Self> {
        let name: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();

        unsafe {
            let dll = LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if dll.is_null() { return None; }
            let query: Query = std::mem::transmute(GetProcAddress(dll, c"nvapi_QueryInterface".as_ptr().cast())?);
            macro_rules! f {
                ($id:literal, $ty:ty) => {{
                    let p = query($id);
                    if p.is_null() { return None; }
                    std::mem::transmute::<*const c_void, $ty>(p)
                }};
            }
            if f!(0x0150E828, Initialize)() != 0 { return None; }
            Some(Nvidia {
                find: f!(0x35C29134, FindDisplay),
                dvc_get: f!(0x0E45002D, DvcCall),
                dvc_set: f!(0x4A82C2B1, DvcCall),
                hue_get: f!(0x95B64341, HueGet),
                hue_set: f!(0xF5A0F22C, HueSet),
            })
        }
    }

    pub fn display(&self, device: &str) -> Option<Display> {
        let name = CString::new(device).ok()?;
        let mut display = std::ptr::null_mut();

        let status = unsafe { (self.find)(name.as_ptr().cast(), &mut display) };
        (status == 0).then_some(display)
    }

    pub fn read(&self, display: Display) -> (Option<i32>, Option<i32>) {
        let mut dvc = Dvc { version: version::<Dvc>(), ..Default::default() };
        let mut hue = Hue { version: version::<Hue>(), ..Default::default() };

        unsafe {
            (
                ((self.dvc_get)(display, 0, &mut dvc) == 0).then_some(dvc.current),
                ((self.hue_get)(display, 0, &mut hue) == 0).then_some(hue.current),
            )
        }
    }

    pub fn apply(&self, preset: Option<&Preset>, display: Display, original: Option<&Original>) -> Result<(), String> {
        let values = preset.map(|p| p.values);

        unsafe {
            let mut dvc = Dvc { version: version::<Dvc>(), ..Default::default() };
            let mut vibrance = (self.dvc_get)(display, 0, &mut dvc);
            if vibrance == 0 {
                let target = values.map(|v| vibrance_level(v.saturation.unwrap_or(100.0), dvc.min, dvc.default, dvc.max))
                    .or_else(|| original.and_then(|o| o.vibrance));
                if let Some(level) = target.filter(|&level| level != dvc.current) {
                    dvc.current = level;
                    vibrance = (self.dvc_set)(display, 0, &mut dvc);
                }
            }
            let mut info = Hue { version: version::<Hue>(), ..Default::default() };
            let mut hue = (self.hue_get)(display, 0, &mut info);
            if hue == 0 {

                let target = values.map(|v| (v.hue.unwrap_or(0.0).round() as i32).rem_euclid(360))
                    .or_else(|| original.and_then(|o| o.hue));
                if let Some(angle) = target.filter(|&angle| angle != info.current) {
                    hue = (self.hue_set)(display, 0, angle);
                }
            }
            match (vibrance, hue) {
                (0, 0) => Ok(()),
                (0, code) => Err(crate::i18n::fmt1(crate::i18n::t().err_nv_hue_fmt, code)),
                (code, _) => Err(crate::i18n::fmt1(crate::i18n::t().err_nv_vib_fmt, code)),
            }
        }
    }
}
