use crate::logic::{preview_pixels, shrink, Preset, Rule, Shot, Values};
use crate::{sys, win};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{BOOL, HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HDC,
};
use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, IsHungAppWindow};

const INTERVAL: Duration = Duration::from_millis(1000);

const FULL: [usize; 2] = [1920, 1080];

const PRINT_FLAGS: u32 = 1 | 2;

#[link(name = "user32")]
extern "system" {
    fn PrintWindow(hwnd: HWND, hdc: HDC, flags: u32) -> BOOL;
}

#[derive(Clone, Copy, PartialEq)]
pub enum Status {

    Closed,
    Minimized,

    Blank,
    Live,
}

#[derive(Clone)]
pub struct Request {

    pub id: u64,
    pub rules: Vec<Rule>,

    pub look: Preset,

    pub max: [usize; 2],
}

impl Request {
    fn target(&self) -> String {
        self.rules.iter().map(|r| format!("{}:{}\n", r.match_mode, r.pattern)).collect()
    }

    fn color(&self) -> (Values, bool, bool) {
        (self.look.values, self.look.use_driver_default, self.look.temperature_enabled.unwrap_or(true))
    }

    fn same(&self, other: &Request) -> bool {
        self.max == other.max && self.color() == other.color() && self.target() == other.target()
    }
}

#[derive(Default)]
struct Update {
    id: u64,
    status: Option<Status>,
    before: Option<ColorImage>,
    after: Option<ColorImage>,
}

type Mailbox = Arc<Mutex<Update>>;

fn open(mail: &Mailbox) -> MutexGuard<'_, Update> {
    mail.lock().unwrap_or_else(|e| e.into_inner())
}

fn post(mail: &Mailbox, new: Update) {
    let mut slot = open(mail);
    let keep = slot.id == new.id && new.status != Some(Status::Closed);
    let before = new.before.or_else(|| slot.before.take().filter(|_| keep));
    let after = new.after.or_else(|| slot.after.take().filter(|_| keep));
    *slot = Update { id: new.id, status: new.status, before, after };
}

pub struct Preview {
    requests: Sender<Option<Request>>,
    mail: Mailbox,
    sent: Option<Request>,
    target: String,
    id: u64,
    pub status: Option<Status>,
    pub before: Option<TextureHandle>,
    pub after: Option<TextureHandle>,
}

impl Preview {
    pub fn new(ctx: &egui::Context) -> Self {
        let (requests, inbox) = channel();
        let mail = Mailbox::default();
        let (outbox, ctx) = (mail.clone(), ctx.clone());
        std::thread::spawn(move || {

            unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
            work(&inbox, &outbox, &ctx);
        });
        Preview { requests, mail, sent: None, target: String::new(), id: 0, status: None, before: None, after: None }
    }

    pub fn request(&mut self, ctx: &egui::Context, mut want: Option<Request>) {
        let same = match (&self.sent, &want) {
            (None, None) => true,
            (Some(old), Some(new)) => old.same(new),
            _ => false,
        };
        if same { return; }
        if let Some(request) = &mut want {
            let target = request.target();
            if target != self.target {
                self.target = target;
                self.id += 1;
                (self.status, self.before, self.after) = (None, None, None);
                ctx.request_repaint();
            }
            request.id = self.id;
        }
        self.sent = want.clone();
        let _ = self.requests.send(want);
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        let update = std::mem::take(&mut *open(&self.mail));
        if update.id != self.id || update.status.is_none() { return; }
        self.status = update.status;
        if self.status == Some(Status::Closed) { (self.before, self.after) = (None, None); }
        for (slot, name, image) in [(&mut self.before, "before", update.before), (&mut self.after, "after", update.after)] {
            let Some(image) = image else { continue };
            match slot {

                Some(texture) => texture.set(image, TextureOptions::LINEAR),
                None => *slot = Some(ctx.load_texture(name, image, TextureOptions::LINEAR)),
            }
        }
    }
}

fn work(inbox: &Receiver<Option<Request>>, outbox: &Mailbox, ctx: &egui::Context) {
    let mut want: Option<Request> = None;

    let (mut full, mut view): (Option<Shot>, Option<Shot>) = (None, None);
    let (mut id, mut max, mut color, mut status) = (0u64, [0usize; 2], None, None);
    let mut next = Instant::now();
    loop {

        let message = if want.is_none() {
            inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            inbox.recv_timeout(next.saturating_duration_since(Instant::now()))
        };
        let (mut resize, mut recolor) = (false, false);
        match message {
            Ok(mut new) => {

                while let Ok(newer) = inbox.try_recv() { new = newer; }
                if let Some(request) = &new {
                    if request.id != id {
                        (id, full, view, status) = (request.id, None, None, None);
                        next = Instant::now();
                    } else {
                        resize = max != request.max;
                        recolor = color != Some(request.color());
                    }
                    (max, color) = (request.max, Some(request.color()));
                }
                want = new;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let Some(request) = &want else { continue };

        let (mut fresh, mut changed) = (false, false);
        if Instant::now() >= next {
            next = Instant::now() + INTERVAL;

            if win::in_front() {
                let (now, shot) = capture(&request.rules);
                if now == Status::Closed { (full, view) = (None, None); }

                if shot.is_some() && shot != full {
                    full = shot;
                    fresh = true;
                }
                changed = status != Some(now);
                status = Some(now);
            }
        }

        let mut before = None;
        if fresh || resize {
            let smaller = full.as_ref().map(|f| shrink(&f.rgb, f.size, 3, false, request.max));
            if smaller != view {
                view = smaller;
                before = view.as_ref().map(|v| ColorImage::from_rgb(v.size, &v.rgb));
            }
        }
        let after = view.as_ref().filter(|_| before.is_some() || recolor).map(|v| {
            let mut pixels = v.rgb.clone();
            preview_pixels(&mut pixels, &request.look);
            ColorImage::from_rgb(v.size, &pixels)
        });
        if status.is_some() && (changed || after.is_some()) {
            post(outbox, Update { id, status, before, after });
            if win::window_visible() { ctx.request_repaint(); }
        }
    }
}

fn capture(rules: &[Rule]) -> (Status, Option<Shot>) {
    match sys::find_window(rules) {
        None => (Status::Closed, None),
        Some((_, true)) => (Status::Minimized, None),
        Some((window, false)) => match grab(window) {

            Some(shot) if shot.rgb.iter().any(|&c| c != 0) => (Status::Live, Some(shot)),
            _ => (Status::Blank, None),
        },
    }
}

fn grab(window: HWND) -> Option<Shot> {

    unsafe {

        if IsHungAppWindow(window) != 0 { return None; }
        let mut rect: RECT = std::mem::zeroed();
        if GetClientRect(window, &mut rect) == 0 { return None; }
        let (w, h) = (rect.right, rect.bottom);
        if w <= 0 || h <= 0 || w > 8192 || h > 8192 { return None; }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() { return None; }
        let mut bits: *mut c_void = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut shot = None;
        if !bitmap.is_null() {
            let old = SelectObject(dc, bitmap);
            if PrintWindow(window, dc, PRINT_FLAGS) != 0 {
                GdiFlush();
                let size = [w as usize, h as usize];
                let pixels = std::slice::from_raw_parts(bits as *const u8, size[0] * size[1] * 4);
                shot = Some(shrink(pixels, size, 4, true, FULL));
            }
            SelectObject(dc, old);
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        shot
    }
}
