use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use evdev::Device;

use crate::core::{RecordedInputEvent, EVENT_CURSOR_POS};

type WakeCallback = Arc<dyn Fn() + Send + Sync>;

fn trigger_wake(slot: &Arc<Mutex<Option<WakeCallback>>>) {
    if let Ok(guard) = slot.lock() {
        if let Some(cb) = guard.as_ref() {
            cb();
        }
    }
}

pub struct InputRecorder {
    is_recording: Arc<AtomicBool>,
    last_error: Arc<Mutex<Option<String>>>,
    on_wake: Arc<Mutex<Option<WakeCallback>>>,
}

impl InputRecorder {
    pub fn new() -> Self {
        Self {
            is_recording: Arc::new(AtomicBool::new(false)),
            last_error: Arc::new(Mutex::new(None)),
            on_wake: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_wake_callback(&self, cb: WakeCallback) {
        if let Ok(mut guard) = self.on_wake.lock() {
            *guard = Some(cb);
        }
    }

    pub fn take_last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|mut g| g.take())
    }

    pub fn is_active(&self) -> bool {
        self.is_recording.load(Ordering::SeqCst)
    }

    pub fn stop(&self) {
        self.is_recording.store(false, Ordering::SeqCst);
        trigger_wake(&self.on_wake);
    }

    pub fn start(&self, tx: Sender<RecordedInputEvent>) {
        if self.is_active() {
            return;
        }

        if let Ok(mut err) = self.last_error.lock() {
            *err = None;
        }
        self.is_recording.store(true, Ordering::SeqCst);
        let flag = Arc::clone(&self.is_recording);
        let err_slot = Arc::clone(&self.last_error);
        let wake_slot = Arc::clone(&self.on_wake);

        thread::spawn(move || {
            let devices = find_input_devices();
            let mut active_devices = Vec::new();
            let mut poll_fds = Vec::new();

            for path in devices {
                if let Ok(dev) = Device::open(&path) {
                    let _ = dev.set_nonblocking(true);
                    let supported = dev.supported_events();
                    if supported.contains(evdev::EventType::KEY) || supported.contains(evdev::EventType::RELATIVE) {
                        let name = dev.name().unwrap_or("").to_lowercase();
                        if !name.contains("imu") && !name.contains("sensor") && !name.contains("accelerometer") && !name.contains("ogiumacro") {
                            poll_fds.push(libc::pollfd {
                                fd: dev.as_raw_fd(),
                                events: libc::POLLIN,
                                revents: 0,
                            });
                            active_devices.push(dev);
                        }
                    }
                }
            }

            if active_devices.is_empty() {
                if let Ok(mut err) = err_slot.lock() {
                    *err = Some("No accessible input devices (/dev/input/event*). Check udev permissions in About.".to_string());
                }
                flag.store(false, Ordering::SeqCst);
                trigger_wake(&wake_slot);
                return;
            }

            let rec_start = Instant::now();
            let has_pos = Arc::new(AtomicBool::new(false));
            let cur_x = Arc::new(AtomicI32::new(0));
            let cur_y = Arc::new(AtomicI32::new(0));
            let tracker_active = Arc::new(AtomicBool::new(false));

            if let Some((ix, iy)) = crate::core::get_mouse_location() {
                cur_x.store(ix, Ordering::Relaxed);
                cur_y.store(iy, Ordering::Relaxed);
                has_pos.store(true, Ordering::Relaxed);
                tracker_active.store(true, Ordering::Relaxed);
                let _ = tx.send(RecordedInputEvent {
                    timestamp_ms: 0,
                    timestamp_us: 0,
                    event_type: EVENT_CURSOR_POS,
                    code: 0,
                    value: 0,
                    abs_x: Some(ix),
                    abs_y: Some(iy),
                });
                trigger_wake(&wake_slot);
            }

            let tracker_flag = Arc::clone(&flag);
            let tracker_tx = tx.clone();
            let tracker_has = Arc::clone(&has_pos);
            let tracker_x = Arc::clone(&cur_x);
            let tracker_y = Arc::clone(&cur_y);
            let tracker_ready = Arc::clone(&tracker_active);
            let tracker_wake = Arc::clone(&wake_slot);

            thread::spawn(move || {
                run_cursor_tracker(
                    tracker_flag,
                    rec_start,
                    tracker_tx,
                    tracker_has,
                    tracker_x,
                    tracker_y,
                    tracker_ready,
                    tracker_wake,
                );
            });

            while flag.load(Ordering::SeqCst) {
                let poll_ret = unsafe {
                    libc::poll(
                        poll_fds.as_mut_ptr(),
                        poll_fds.len() as libc::nfds_t,
                        5,
                    )
                };

                if poll_ret <= 0 {
                    continue;
                }

                for (idx, dev) in active_devices.iter_mut().enumerate() {
                    if poll_fds[idx].revents & libc::POLLIN == 0 {
                        continue;
                    }

                    if let Ok(events) = dev.fetch_events() {
                        for ev in events {
                            let ev_type = ev.event_type();
                            let code = ev.code();
                            let value = ev.value();
                            let using_abs = tracker_active.load(Ordering::Relaxed);

                            if ev_type == evdev::EventType::KEY {
                                if value == 2 {
                                    continue;
                                }
                            } else if ev_type == evdev::EventType::RELATIVE {
                                let is_wheel = code == 6 || code == 8 || code == 11 || code == 12;
                                if using_abs && !is_wheel {
                                    continue;
                                }
                            } else if ev_type == evdev::EventType::SYNCHRONIZATION {
                                if using_abs {
                                    continue;
                                }
                            } else {
                                continue;
                            }

                            let elapsed = rec_start.elapsed();
                            let timestamp_us = elapsed.as_micros() as u64;
                            let timestamp_ms = elapsed.as_millis() as u64;

                            let (ev_abs_x, ev_abs_y) = if ev_type == evdev::EventType::KEY
                                && (272..=279).contains(&code)
                                && has_pos.load(Ordering::Relaxed)
                            {
                                (
                                    Some(cur_x.load(Ordering::Relaxed)),
                                    Some(cur_y.load(Ordering::Relaxed)),
                                )
                            } else {
                                (None, None)
                            };

                            let recorded = RecordedInputEvent {
                                timestamp_ms,
                                timestamp_us,
                                event_type: ev_type.0,
                                code,
                                value,
                                abs_x: ev_abs_x,
                                abs_y: ev_abs_y,
                            };
                            let _ = tx.send(recorded);
                            trigger_wake(&wake_slot);
                        }
                    }
                }
            }
            trigger_wake(&wake_slot);
        });
    }
}

pub struct GlobalHotkeyListener {
    running: Arc<AtomicBool>,
    on_wake: Arc<Mutex<Option<WakeCallback>>>,
}

impl GlobalHotkeyListener {
    pub fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            on_wake: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_wake_callback(&self, cb: WakeCallback) {
        if let Ok(mut guard) = self.on_wake.lock() {
            *guard = Some(cb);
        }
    }

    pub fn is_active(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn start(&self, tx: Sender<u32>) {
        if self.is_active() {
            return;
        }

        self.running.store(true, Ordering::SeqCst);
        let flag = Arc::clone(&self.running);
        let wake_slot = Arc::clone(&self.on_wake);

        thread::spawn(move || {
            let devices = find_input_devices();
            let mut key_devices = Vec::new();

            for path in devices {
                if let Ok(dev) = Device::open(&path) {
                    let _ = dev.set_nonblocking(true);
                    let supported = dev.supported_events();
                    if supported.contains(evdev::EventType::KEY) {
                        let name = dev.name().unwrap_or("").to_lowercase();
                        if !name.contains("imu") && !name.contains("sensor") && !name.contains("accelerometer") {
                            key_devices.push(dev);
                        }
                    }
                }
            }

            let mut esc_press_times: Vec<std::time::Instant> = Vec::new();

            while flag.load(Ordering::SeqCst) {
                let mut captured_any = false;

                for dev in &mut key_devices {
                    if let Ok(events) = dev.fetch_events() {
                        for ev in events {
                            if ev.event_type() == evdev::EventType::KEY && ev.value() == 1 {
                                if ev.code() == 1 {
                                    let now = std::time::Instant::now();
                                    esc_press_times.retain(|&t| now.duration_since(t) <= std::time::Duration::from_millis(1200));
                                    esc_press_times.push(now);

                                    if esc_press_times.len() >= 3 {
                                        esc_press_times.clear();
                                        captured_any = true;
                                        let _ = tx.send(999);
                                        trigger_wake(&wake_slot);
                                    }
                                }

                                if let Some(fkey) = crate::core::evdev_to_fkey(ev.code()) {
                                    captured_any = true;
                                    let _ = tx.send(fkey);
                                    trigger_wake(&wake_slot);
                                }
                            }
                        }
                    }
                }

                if !captured_any {
                    thread::sleep(std::time::Duration::from_millis(10));
                }
            }
        });
    }
}

fn find_input_devices() -> Vec<String> {
    let mut result = Vec::new();

    if let Ok(entries) = fs::read_dir("/dev/input") {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(file_name) = path.file_name().and_then(|n| n.to_str()) {
                if file_name.starts_with("event") {
                    result.push(path.to_string_lossy().to_string());
                }
            }
        }
    }

    result
}

fn capture_user_env() -> (bool, String, u32, String, String, String) {
    let elevated = unsafe { libc::geteuid() == 0 };
    if let Ok(pk_uid_str) = env::var("PKEXEC_UID") {
        if let Ok(uid) = pk_uid_str.parse::<u32>() {
            let mut user = String::new();
            unsafe {
                let pw = libc::getpwuid(uid);
                if !pw.is_null() && !(*pw).pw_name.is_null() {
                    if let Ok(s) = std::ffi::CStr::from_ptr((*pw).pw_name).to_str() {
                        user = s.to_string();
                    }
                }
            }
            let wayland = env::var("WAYLAND_DISPLAY").unwrap_or_default();
            let display = env::var("DISPLAY").unwrap_or_else(|_| ":0".to_string());
            let xdg = format!("/run/user/{}", uid);
            return (elevated, user, uid, wayland, display, xdg);
        }
    }
    if let Ok(sudo_user) = env::var("SUDO_USER") {
        let user_c = std::ffi::CString::new(sudo_user.clone()).unwrap_or_default();
        unsafe {
            let pw = libc::getpwnam(user_c.as_ptr());
            if !pw.is_null() {
                let uid = (*pw).pw_uid;
                let wayland = env::var("WAYLAND_DISPLAY").unwrap_or_default();
                let display = env::var("DISPLAY").unwrap_or_else(|_| ":0".to_string());
                let xdg = format!("/run/user/{}", uid);
                return (elevated, sudo_user, uid, wayland, display, xdg);
            }
        }
    }
    let uid = unsafe { libc::getuid() };
    let user = env::var("USER").unwrap_or_default();
    let wayland = env::var("WAYLAND_DISPLAY").unwrap_or_default();
    let display = env::var("DISPLAY").unwrap_or_else(|_| ":0".to_string());
    let xdg = env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| format!("/run/user/{}", uid));
    (elevated, user, uid, wayland, display, xdg)
}

#[allow(clippy::too_many_arguments)]
fn emit_cursor_sample(
    x: i32,
    y: i32,
    last_sent: &mut Option<(i32, i32)>,
    rec_start: Instant,
    tx: &Sender<RecordedInputEvent>,
    has_pos: &Arc<AtomicBool>,
    cur_x: &Arc<AtomicI32>,
    cur_y: &Arc<AtomicI32>,
    tracker_ready: &Arc<AtomicBool>,
    wake_slot: &Arc<Mutex<Option<WakeCallback>>>,
) {
    cur_x.store(x, Ordering::Relaxed);
    cur_y.store(y, Ordering::Relaxed);
    has_pos.store(true, Ordering::Relaxed);
    tracker_ready.store(true, Ordering::Relaxed);
    if *last_sent == Some((x, y)) {
        return;
    }
    *last_sent = Some((x, y));
    let elapsed = rec_start.elapsed();
    let _ = tx.send(RecordedInputEvent {
        timestamp_ms: elapsed.as_millis() as u64,
        timestamp_us: elapsed.as_micros() as u64,
        event_type: EVENT_CURSOR_POS,
        code: 0,
        value: 0,
        abs_x: Some(x),
        abs_y: Some(y),
    });
    trigger_wake(wake_slot);
}

#[allow(clippy::too_many_arguments)]
fn run_cursor_tracker(
    flag: Arc<AtomicBool>,
    rec_start: Instant,
    tx: Sender<RecordedInputEvent>,
    has_pos: Arc<AtomicBool>,
    cur_x: Arc<AtomicI32>,
    cur_y: Arc<AtomicI32>,
    tracker_ready: Arc<AtomicBool>,
    wake_slot: Arc<Mutex<Option<WakeCallback>>>,
) {
    let (elevated, real_user, real_uid, wayland_display, display, xdg_runtime_dir) = capture_user_env();
    let mut last_sent: Option<(i32, i32)> = if has_pos.load(Ordering::Relaxed) {
        Some((cur_x.load(Ordering::Relaxed), cur_y.load(Ordering::Relaxed)))
    } else {
        None
    };

    if !wayland_display.is_empty() {
        if try_track_kwin_cursor(
            &flag,
            elevated,
            &real_user,
            real_uid,
            &wayland_display,
            &display,
            &xdg_runtime_dir,
            &mut last_sent,
            rec_start,
            &tx,
            &has_pos,
            &cur_x,
            &cur_y,
            &tracker_ready,
            &wake_slot,
        ) {
            return;
        }

        if let Ok(sig) = env::var("HYPRLAND_INSTANCE_SIGNATURE") {
            let sock_path = format!("{}/hypr/{}/.socket.sock", xdg_runtime_dir, sig);
            if UnixStream::connect(&sock_path).is_ok() {
                while flag.load(Ordering::SeqCst) {
                    if let Ok(mut s) = UnixStream::connect(&sock_path) {
                        if s.write_all(b"cursorpos").is_ok() {
                            let mut buf = [0u8; 64];
                            if let Ok(n) = s.read(&mut buf) {
                                let text = String::from_utf8_lossy(&buf[..n]);
                                let parts: Vec<&str> = text.split(',').collect();
                                if parts.len() >= 2 {
                                    if let (Ok(x), Ok(y)) = (
                                        parts[0].trim().parse::<i32>(),
                                        parts[1].trim().parse::<i32>(),
                                    ) {
                                        emit_cursor_sample(
                                            x,
                                            y,
                                            &mut last_sent,
                                            rec_start,
                                            &tx,
                                            &has_pos,
                                            &cur_x,
                                            &cur_y,
                                            &tracker_ready,
                                            &wake_slot,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    thread::sleep(std::time::Duration::from_millis(8));
                }
                return;
            }
        }
    }

    if !display.is_empty() && track_x11_cursor(
        &flag,
        &mut last_sent,
        rec_start,
        &tx,
        &has_pos,
        &cur_x,
        &cur_y,
        &tracker_ready,
        &wake_slot,
    ) {
        return;
    }

    while flag.load(Ordering::SeqCst) {
        thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[allow(clippy::too_many_arguments)]
fn try_track_kwin_cursor(
    flag: &Arc<AtomicBool>,
    elevated: bool,
    real_user: &str,
    real_uid: u32,
    wayland_display: &str,
    display: &str,
    xdg_runtime_dir: &str,
    last_sent: &mut Option<(i32, i32)>,
    rec_start: Instant,
    tx: &Sender<RecordedInputEvent>,
    has_pos: &Arc<AtomicBool>,
    cur_x: &Arc<AtomicI32>,
    cur_y: &Arc<AtomicI32>,
    tracker_ready: &Arc<AtomicBool>,
    wake_slot: &Arc<Mutex<Option<WakeCallback>>>,
) -> bool {
    let py_script = r#"
import dbus, dbus.service, dbus.mainloop.glib, tempfile, os, sys, threading
from gi.repository import GLib

try:
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    loop = GLib.MainLoop()

    class Recv(dbus.service.Object):
        def __init__(self):
            super().__init__(bus, "/Track")
        @dbus.service.method("org.ogiu.Track", in_signature="ii")
        def P(self, x, y):
            print(f"{x} {y}", flush=True)

    r = Recv()
    svc = f"org.ogiu.Track{os.getpid()}"
    name = dbus.service.BusName(svc, bus)

    js = f"""
    var lastX = -999999;
    var lastY = -999999;
    function emitPos() {{
        var p = workspace.cursorPos;
        var rx = Math.round(p.x);
        var ry = Math.round(p.y);
        if (rx !== lastX || ry !== lastY) {{
            lastX = rx;
            lastY = ry;
            callDBus("{svc}", "/Track", "org.ogiu.Track", "P", rx, ry);
        }}
    }}
    emitPos();
    if (workspace.cursorPosChanged) {{
        workspace.cursorPosChanged.connect(emitPos);
    }}
    """

    with tempfile.NamedTemporaryFile(mode="w", suffix=".js", delete=False) as f:
        f.write(js)
        js_name = f.name

    scripting = bus.get_object("org.kde.KWin", "/Scripting")
    script_id = scripting.loadScript(js_name, dbus_interface="org.kde.kwin.Scripting")
    script_obj = bus.get_object("org.kde.KWin", f"/Scripting/Script{script_id}")
    script_obj.run(dbus_interface="org.kde.kwin.Script")

    def watch_stdin():
        try:
            sys.stdin.read()
        except Exception:
            pass
        GLib.idle_add(loop.quit)

    t = threading.Thread(target=watch_stdin, daemon=True)
    t.start()
    loop.run()

    try:
        script_obj.stop(dbus_interface="org.kde.kwin.Script")
    except Exception:
        pass
    try:
        scripting.unloadScript(js_name, dbus_interface="org.kde.kwin.Scripting")
    except Exception:
        pass
    try:
        os.remove(js_name)
    except Exception:
        pass
    sys.exit(0)
except Exception:
    pass
sys.exit(1)
"#;

    let mut cmd = if elevated && !real_user.is_empty() {
        let mut c = Command::new("sudo");
        c.arg("-u")
            .arg(real_user)
            .arg(format!("WAYLAND_DISPLAY={}", wayland_display))
            .arg(format!("XDG_RUNTIME_DIR={}", xdg_runtime_dir))
            .arg(format!("DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/{}/bus", real_uid));
        if !display.is_empty() {
            c.arg(format!("DISPLAY={}", display));
        }
        c.arg("python3").arg("-c").arg(py_script);
        c
    } else {
        let mut c = Command::new("python3");
        c.arg("-c").arg(py_script);
        c
    };

    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let Ok(mut child) = cmd.spawn() else {
        return false;
    };

    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return false;
    };
    let stdin_pipe = child.stdin.take();

    let stop_flag = Arc::clone(flag);
    thread::spawn(move || {
        while stop_flag.load(Ordering::SeqCst) {
            thread::sleep(std::time::Duration::from_millis(25));
        }
        drop(stdin_pipe);
    });

    let mut received_any = false;
    let reader = BufReader::new(stdout);
    for line_res in reader.lines() {
        if !flag.load(Ordering::SeqCst) {
            break;
        }
        let Ok(line) = line_res else {
            break;
        };
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            if let (Ok(x), Ok(y)) = (parts[0].parse::<i32>(), parts[1].parse::<i32>()) {
                received_any = true;
                emit_cursor_sample(
                    x,
                    y,
                    last_sent,
                    rec_start,
                    tx,
                    has_pos,
                    cur_x,
                    cur_y,
                    tracker_ready,
                    wake_slot,
                );
            }
        }
    }

    let _ = child.kill();
    let _ = child.wait();
    received_any
}

#[allow(clippy::too_many_arguments)]
fn track_x11_cursor(
    flag: &Arc<AtomicBool>,
    last_sent: &mut Option<(i32, i32)>,
    rec_start: Instant,
    tx: &Sender<RecordedInputEvent>,
    has_pos: &Arc<AtomicBool>,
    cur_x: &Arc<AtomicI32>,
    cur_y: &Arc<AtomicI32>,
    tracker_ready: &Arc<AtomicBool>,
    wake_slot: &Arc<Mutex<Option<WakeCallback>>>,
) -> bool {
    let lib_name = std::ffi::CString::new("libX11.so.6").unwrap();
    let lib = unsafe { libc::dlopen(lib_name.as_ptr(), libc::RTLD_LAZY) };
    if lib.is_null() {
        return false;
    }

    type FnOpenDisplay = unsafe extern "C" fn(*const libc::c_char) -> *mut libc::c_void;
    type FnDefaultRoot = unsafe extern "C" fn(*mut libc::c_void) -> libc::c_ulong;
    type FnQueryPointer = unsafe extern "C" fn(
        *mut libc::c_void,
        libc::c_ulong,
        *mut libc::c_ulong,
        *mut libc::c_ulong,
        *mut libc::c_int,
        *mut libc::c_int,
        *mut libc::c_int,
        *mut libc::c_int,
        *mut libc::c_uint,
    ) -> libc::c_int;
    type FnCloseDisplay = unsafe extern "C" fn(*mut libc::c_void) -> libc::c_int;

    let open_sym = std::ffi::CString::new("XOpenDisplay").unwrap();
    let root_sym = std::ffi::CString::new("XDefaultRootWindow").unwrap();
    let query_sym = std::ffi::CString::new("XQueryPointer").unwrap();
    let close_sym = std::ffi::CString::new("XCloseDisplay").unwrap();

    let open_ptr = unsafe { libc::dlsym(lib, open_sym.as_ptr()) };
    let root_ptr = unsafe { libc::dlsym(lib, root_sym.as_ptr()) };
    let query_ptr = unsafe { libc::dlsym(lib, query_sym.as_ptr()) };
    let close_ptr = unsafe { libc::dlsym(lib, close_sym.as_ptr()) };

    if open_ptr.is_null() || root_ptr.is_null() || query_ptr.is_null() || close_ptr.is_null() {
        unsafe { libc::dlclose(lib) };
        return false;
    }

    let x_open: FnOpenDisplay = unsafe { std::mem::transmute(open_ptr) };
    let x_root: FnDefaultRoot = unsafe { std::mem::transmute(root_ptr) };
    let x_query: FnQueryPointer = unsafe { std::mem::transmute(query_ptr) };
    let x_close: FnCloseDisplay = unsafe { std::mem::transmute(close_ptr) };

    let dpy = unsafe { x_open(std::ptr::null()) };
    if dpy.is_null() {
        unsafe { libc::dlclose(lib) };
        return false;
    }

    let root = unsafe { x_root(dpy) };
    while flag.load(Ordering::SeqCst) {
        let mut root_ret: libc::c_ulong = 0;
        let mut child_ret: libc::c_ulong = 0;
        let mut rx: libc::c_int = 0;
        let mut ry: libc::c_int = 0;
        let mut wx: libc::c_int = 0;
        let mut wy: libc::c_int = 0;
        let mut mask: libc::c_uint = 0;
        let ok = unsafe {
            x_query(
                dpy,
                root,
                &mut root_ret,
                &mut child_ret,
                &mut rx,
                &mut ry,
                &mut wx,
                &mut wy,
                &mut mask,
            )
        };
        if ok != 0 {
            emit_cursor_sample(
                rx,
                ry,
                last_sent,
                rec_start,
                tx,
                has_pos,
                cur_x,
                cur_y,
                tracker_ready,
                wake_slot,
            );
        }
        thread::sleep(std::time::Duration::from_millis(8));
    }

    unsafe {
        x_close(dpy);
        libc::dlclose(lib);
    }
    true
}
