//! Android shell. Java forwards the surface and the pen; one render thread owns
//! the app and sleeps whenever nothing is changing.
#![cfg(target_os = "android")]
#![allow(non_snake_case)]

use app::app::{App, Kind, Phase, Pointer};
use app::gpu::Screen;
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle};
use std::ffi::{c_char, c_int, c_void, CString};
use std::ptr::NonNull;
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[link(name = "android")]
extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn ANativeWindow_release(window: *mut c_void);
}
#[link(name = "log")]
extern "C" {
    fn __android_log_write(level: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

/// Holds the window open until dropped.
struct Window(NonNull<c_void>);
unsafe impl Send for Window {}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe { ANativeWindow_release(self.0.as_ptr()) }
    }
}

enum Msg {
    Surface { window: Window, w: u32, h: u32, density: f32 },
    Gone(SyncSender<()>),
    Touch { p: Pointer, age: f32 },
    Hover,
    Back(SyncSender<bool>),
}

static APP: OnceLock<Sender<Msg>> = OnceLock::new();

fn send(m: Msg) {
    let tx = APP.get_or_init(|| {
        std::panic::set_hook(Box::new(|e| log(&e.to_string())));
        let (tx, rx) = channel();
        std::thread::Builder::new().name("smartnotes".into()).spawn(move || run(rx)).expect("render thread");
        tx
    });
    let _ = tx.send(m);
}

fn log(s: &str) {
    if let Ok(s) = CString::new(s) {
        unsafe { __android_log_write(6, c"SmartNotes".as_ptr(), s.as_ptr()) };
    }
}

const FRAME: f64 = 1.0 / 120.0;

fn run(rx: Receiver<Msg>) {
    let clock = Instant::now();
    let now = || clock.elapsed().as_secs_f64();
    let instance = wgpu::Instance::default();
    let mut app: Option<App> = None;
    // Drop order matters: the screen must go before the window it draws to.
    let mut out: Option<(Screen, Window)> = None;
    let mut due: Option<f64> = None;
    loop {
        let mut next = match due.filter(|_| out.is_some()) {
            None => match rx.recv() {
                Ok(m) => Some(m),
                Err(_) => return,
            },
            Some(t) => rx.recv_timeout(Duration::from_secs_f64((t - now()).max(0.0))).ok(),
        };
        // Take everything that has arrived, then draw once.
        while let Some(m) = next {
            match m {
                Msg::Surface { window, w, h, density } => {
                    drop(out.take());
                    let (dw, dh) = (w as f32 / density, h as f32 / density);
                    match &mut app {
                        Some(a) => a.resize(dw, dh, density),
                        None => app = Some(App::new(dw, dh, density)),
                    }
                    out = match show(&instance, &window, w, h) {
                        Ok(s) => {
                            app.as_mut().unwrap().scene.text.changed = true;
                            Some((s, window))
                        }
                        Err(e) => {
                            log(&e);
                            None
                        }
                    };
                }
                Msg::Gone(done) => {
                    out = None;
                    let _ = done.send(());
                }
                Msg::Touch { mut p, age } => {
                    p.time = now() - age as f64;
                    if let Some(a) = &mut app {
                        a.pointer(&p);
                    }
                }
                Msg::Hover => {
                    if let Some(a) = &mut app {
                        a.hover(now());
                    }
                }
                Msg::Back(done) => {
                    let _ = done.send(app.as_mut().is_some_and(|a| a.back()));
                }
            }
            next = rx.try_recv().ok();
        }
        let (Some(a), Some((screen, _))) = (&mut app, &mut out) else { continue };
        let t = now();
        if a.wake().is_some_and(|w| w <= t) {
            screen.draw(a.frame(t));
        }
        due = a.wake().map(|w| w.max(t + FRAME));
    }
}

fn show(instance: &wgpu::Instance, window: &Window, w: u32, h: u32) -> Result<Screen, String> {
    let surface = unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(AndroidDisplayHandle::new().into()),
            raw_window_handle: AndroidNdkWindowHandle::new(window.0).into(),
        })
    };
    Screen::new(instance, surface.map_err(|e| e.to_string())?, w, h)
}

// ---- called from Java (Pad.java) ----

#[no_mangle]
pub extern "system" fn Java_com_tverma101_smartnotes_Pad_surface(env: *mut c_void, _: *mut c_void, surface: *mut c_void, w: c_int, h: c_int, density: f32) {
    if let Some(window) = NonNull::new(unsafe { ANativeWindow_fromSurface(env, surface) }) {
        send(Msg::Surface { window: Window(window), w: w as u32, h: h as u32, density });
    }
}

#[no_mangle]
pub extern "system" fn Java_com_tverma101_smartnotes_Pad_gone(_: *mut c_void, _: *mut c_void) {
    let (tx, rx) = sync_channel(1);
    send(Msg::Gone(tx));
    let _ = rx.recv_timeout(Duration::from_secs(2));
}

#[no_mangle]
pub extern "system" fn Java_com_tverma101_smartnotes_Pad_touch(
    _: *mut c_void,
    _: *mut c_void,
    id: c_int,
    kind: c_int,
    phase: c_int,
    x: f32,
    y: f32,
    pressure: f32,
    age: f32,
) {
    let kind = [Kind::Finger, Kind::Pen, Kind::Eraser, Kind::Mouse][kind.clamp(0, 3) as usize];
    let phase = [Phase::Down, Phase::Move, Phase::Up, Phase::Cancel][phase.clamp(0, 3) as usize];
    send(Msg::Touch { p: Pointer { id, kind, phase, x, y, pressure, time: 0.0 }, age });
}

#[no_mangle]
pub extern "system" fn Java_com_tverma101_smartnotes_Pad_hover(_: *mut c_void, _: *mut c_void) {
    send(Msg::Hover);
}

#[no_mangle]
pub extern "system" fn Java_com_tverma101_smartnotes_Pad_back(_: *mut c_void, _: *mut c_void) -> u8 {
    let (tx, rx) = sync_channel(1);
    send(Msg::Back(tx));
    rx.recv_timeout(Duration::from_secs(1)).unwrap_or(false) as u8
}
