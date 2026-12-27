use crate::engine::{lock, Shared};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub static DRIVER_DONE: AtomicBool = AtomicBool::new(false);
static MAIN: AtomicIsize = AtomicIsize::new(0);
static TRAY: AtomicIsize = AtomicIsize::new(0);
static QUIT: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static SHARED: OnceLock<Shared> = OnceLock::new();

const TRAY_CLASS: &str = "ChromaGateTray";
const ICON_MESSAGE: u32 = WM_APP + 1;
const SHOW_MESSAGE: u32 = WM_APP + 2;
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const ICM_KEY: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\ICM";

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

pub fn single_instance() -> bool {
    unsafe {

        CreateMutexW(null(), 0, wide("Local\\ChromaGateSingleInstance").as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS { return true; }
        let other = FindWindowW(wide(TRAY_CLASS).as_ptr(), null());
        if !other.is_null() {
            AllowSetForegroundWindow(ASFW_ANY);
            PostMessageW(other, SHOW_MESSAGE, 0, 0);
        }
        false
    }
}

pub fn remember_window(cc: &eframe::CreationContext) {
    if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) {
        MAIN.store(h.hwnd.get(), Ordering::SeqCst);
    }
}

fn main_window() -> HWND { MAIN.load(Ordering::SeqCst) as HWND }

pub fn monitor() -> String {
    crate::sys::window_monitor(main_window())
}

pub fn window_visible() -> bool {
    let w = main_window();
    w.is_null() || unsafe { IsWindowVisible(w) != 0 && IsIconic(w) == 0 }
}

pub fn in_front() -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    pid == std::process::id()
}

pub fn hide_main() {
    unsafe { ShowWindow(main_window(), SW_HIDE) };
}

fn show_main() {
    let w = main_window();
    unsafe {
        ShowWindow(w, if IsIconic(w) != 0 { SW_RESTORE } else { SW_SHOW });
        SetForegroundWindow(w);
    }
}

pub fn quitting() -> bool { QUIT.load(Ordering::SeqCst) }

unsafe fn make_icon() -> HICON {
    let (mut mask, mut color) = ([0u8; 128], [0u8; 32 * 32 * 4]);
    for y in 0..32usize {
        for x in 0..32usize {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            if dx * dx + dy * dy <= 225.0 {
                let bgra = if x < 16 { [0xff, 0xa2, 0x5a, 0xff] } else { [0x3c, 0x9a, 0xff, 0xff] };
                color[(y * 32 + x) * 4..][..4].copy_from_slice(&bgra);
            } else {
                mask[y * 4 + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    CreateIcon(GetModuleHandleW(null()), 32, 32, 1, 32, mask.as_ptr(), color.as_ptr())
}

unsafe fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = std::mem::zeroed();
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = 1;
    data
}

unsafe fn add_icon(window: HWND) {
    let mut data = icon_data(window);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = ICON_MESSAGE;
    data.hIcon = make_icon();
    let tip = wide("ChromaGate");
    data.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(NIM_ADD, &data);
}

pub fn remove_tray() {
    let window = TRAY.load(Ordering::SeqCst) as HWND;
    if !window.is_null() { unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(window)) }; }
}

unsafe fn menu(window: HWND) {
    let tr = crate::i18n::t();
    let menu = CreatePopupMenu();
    AppendMenuW(menu, MF_STRING, 1, wide(tr.tray_open).as_ptr());
    AppendMenuW(menu, MF_STRING, 2, wide(tr.color_off).as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 3, wide(tr.tray_exit).as_ptr());
    let mut at = POINT { x: 0, y: 0 };
    GetCursorPos(&mut at);
    SetForegroundWindow(window);
    let choice = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, 0, window, null());
    DestroyMenu(menu);
    match choice {
        1 => show_main(),
        2 => { if let Some(s) = SHARED.get() { lock(s).reset(); } }
        3 => {
            QUIT.store(true, Ordering::SeqCst);
            show_main();
            PostMessageW(main_window(), WM_CLOSE, 0, 0);
        }
        _ => {}
    }
}

fn end_session() {
    let Some(shared) = SHARED.get() else { return };
    {
        let mut s = lock(shared);
        s.save();
        let _ = s.jobs.send(s.quit_job());
    }
    for _ in 0..60 {
        if DRIVER_DONE.load(Ordering::SeqCst) { break; }
        std::thread::sleep(Duration::from_millis(50));
    }
}

unsafe extern "system" fn tray_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        ICON_MESSAGE => match lparam as u32 {
            WM_LBUTTONUP => show_main(),
            WM_RBUTTONUP => menu(window),
            _ => {}
        },
        SHOW_MESSAGE => show_main(),
        WM_ENDSESSION if wparam != 0 => end_session(),

        m if m == TASKBAR_CREATED.load(Ordering::SeqCst) => add_icon(window),
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    0
}

pub fn spawn_tray(shared: Shared) {
    let _ = SHARED.set(shared);
    std::thread::spawn(|| unsafe {
        TASKBAR_CREATED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::SeqCst);
        let name = wide(TRAY_CLASS);
        let mut class: WNDCLASSW = std::mem::zeroed();
        class.lpfnWndProc = Some(tray_proc);
        class.hInstance = GetModuleHandleW(null());
        class.lpszClassName = name.as_ptr();
        RegisterClassW(&class);
        let window = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), class.hInstance, null());
        if window.is_null() { return; }
        TRAY.store(window as isize, Ordering::SeqCst);
        add_icon(window);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

fn autostart_command() -> String {
    format!("\"{}\" --tray", std::env::current_exe().unwrap_or_default().display())
}

pub fn autostart_enabled() -> bool {
    let mut buf = [0u16; 1024];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    let code = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide("ChromaGate").as_ptr(),
            RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut bytes)
    };
    code == 0 && String::from_utf16_lossy(&buf[..(bytes as usize / 2).saturating_sub(1)]) == autostart_command()
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let (key, name, command) = (wide(RUN_KEY), wide("ChromaGate"), wide(&autostart_command()));
    let code = unsafe {
        if on {
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, command.as_ptr().cast(), (command.len() * 2) as u32)
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
        }
    };
    if code == 0 { Ok(()) } else { Err(crate::i18n::fmt1(crate::i18n::t().err_autostart_fmt, code)) }
}

pub fn gamma_unlocked() -> bool {
    let (mut value, mut bytes) = (0u32, 4u32);
    let code = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, wide(ICM_KEY).as_ptr(), wide("GdiICMGammaRange").as_ptr(),
            RRF_RT_REG_DWORD, null_mut(), (&mut value as *mut u32).cast(), &mut bytes)
    };
    code == 0 && value == 256
}

pub fn unlock_gamma() -> Result<(), String> {
    let mut dir = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(dir.as_mut_ptr(), dir.len() as u32) } as usize;

    let reg = format!("{}\\reg.exe", String::from_utf16_lossy(&dir[..n]));
    let args = format!("add \"HKLM\\{ICM_KEY}\" /v GdiICMGammaRange /t REG_DWORD /d 256 /f");
    let result = unsafe {
        ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&reg).as_ptr(), wide(&args).as_ptr(), null(), SW_HIDE)
    };
    if result as isize > 32 { Ok(()) } else { Err(crate::i18n::t().err_admin_denied.into()) }
}
