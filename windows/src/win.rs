// The island on the Windows desktop: a borderless, always-on-top, per-pixel transparent window
// near the top center of the screen. Hold the left button to drag it; its home spot pulls it back like a magnet.
use crate::island::{now, Action, Island, MenuResult, Spring, BASE, MARGIN};
use crate::{magnet, paths};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::Instant;
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_DIR: u32 = WM_APP + 1;
const WM_MOUSELEAVE: u32 = 0x02A3;
const T_SECOND: usize = 1;
const T_FRAME: usize = 2;
const T_CHANGE: usize = 3;
const SIZES: [f32; 6] = [0.75, 1.0, 1.25, 1.5, 2.0, 2.5];
const DEFAULT_SIZE: f32 = 1.25;
const HOME_GAP: f32 = 12.0; // logical pixels between the top of the screen and the island at home
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct Drag {
    grab: (f32, f32), // pointer minus the island's anchor, when the button went down
    down: (i32, i32),
    moving: bool,
    held: bool,
}

struct App {
    hwnd: HWND,
    isle: Island,
    x: Spring, // the island's anchor (top center), in screen pixels
    y: Spring,
    drag: Option<Drag>,
    last: Instant,
    framing: bool,
    tracking: bool,
    dib: Option<(HDC, HBITMAP, *mut u8, i32, i32)>,
    watcher: Option<std::process::Child>,
    title: String,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

pub fn run(args: &[String]) {
    let dir = paths::run_dir();
    let _ = std::fs::create_dir_all(&dir);
    if args.iter().any(|a| a == "--quit") {
        crate::island::write_json(&dir.join(".command"), &json!({"cmd": "quit", "nonce": format!("{}", now())}));
        return;
    }
    unsafe {
        // One island per user session.
        let _mutex = CreateMutexW(None, true, w!("Local\\AtollIsland"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // A command left from before, such as the --quit of an update, is not for this island.
        let _ = std::fs::remove_file(dir.join(".command"));
        forget_old_tasks(&dir);
        let isle = Island::new(dir.clone(), paths::ext(), paths::settings());

        let inst = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst.into(),
            lpszClassName: w!("AtollIsland"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            w!("AtollIsland"),
            w!("Claude"),
            WS_POPUP,
            0, 0, 10, 10,
            None, None, Some(inst.into()), None,
        )
        .expect("window");
        let mut app = App {
            hwnd,
            isle,
            x: Spring::new(0.0),
            y: Spring::new(0.0),
            drag: None,
            last: Instant::now(),
            framing: false,
            tracking: false,
            dib: None,
            watcher: None,
            title: String::new(),
        };
        app.isle.animations = animations_on();
        let (hx, hy) = app.place_for_settings();
        app.x = Spring::new(hx);
        app.y = Spring::new(hy);
        app.watcher = start_watcher(&dir);
        app.paint();
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        APP.with(|a| *a.borrow_mut() = Some(app));
        watch_dir(hwnd, dir);
        SetTimer(Some(hwnd), T_SECOND, 1000, None);
        kick(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        with(|a| {
            if let Some(mut c) = a.watcher.take() {
                let _ = c.kill();
            }
        });
    }
}

/// Task files from before this boot can't be running any more.
fn forget_old_tasks(dir: &Path) {
    let boot = now() - unsafe { GetTickCount64() } as f64 / 1000.0;
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = f.path();
        let name = f.file_name().to_string_lossy().into_owned();
        if name.ends_with(".answer") || name.ends_with(".tmp") {
            let _ = std::fs::remove_file(&p);
            continue;
        }
        if !name.ends_with(".json") || name.starts_with('.') {
            continue;
        }
        let updated = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["updated"].as_f64());
        if updated.map(|u| u < boot).unwrap_or(true) {
            let _ = std::fs::remove_file(&p);
        }
    }
}

fn animations_on() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut BOOL as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    on.as_bool()
}

/// The watcher (watch-claude.py, shared with Linux) shows what Claude Code is doing without any agent's help.
fn start_watcher(dir: &Path) -> Option<std::process::Child> {
    let script = paths::ext().join("watch-claude.py");
    if !script.is_file() {
        return None;
    }
    let (exe, pre) = python()?;
    std::process::Command::new(exe)
        .args(pre)
        .arg(&script)
        .arg(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()
}

/// A real Python 3, never the Microsoft Store's stand-in (which would open the Store).
fn python() -> Option<(PathBuf, Vec<&'static str>)> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    for launcher in [PathBuf::from(&windir).join("pyw.exe"), PathBuf::from(&windir).join("py.exe")] {
        if launcher.is_file() {
            return Some((launcher, vec!["-3"]));
        }
    }
    let path = std::env::var_os("PATH")?;
    for d in std::env::split_paths(&path) {
        if d.to_string_lossy().contains("WindowsApps") {
            continue;
        }
        for n in ["pythonw.exe", "python.exe", "pyw.exe", "py.exe"] {
            let p = d.join(n);
            if p.is_file() {
                return Some((p, if n.starts_with("py") && n.len() <= 7 { vec!["-3"] } else { vec![] }));
            }
        }
    }
    None
}

/// Tells the window when anything in the task folder changes.
fn watch_dir(hwnd: HWND, dir: PathBuf) {
    let raw = hwnd.0 as isize;
    std::thread::spawn(move || unsafe {
        let hwnd = HWND(raw as *mut _);
        let path = wide(&dir.to_string_lossy());
        let Ok(h) = FindFirstChangeNotificationW(PCWSTR(path.as_ptr()), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE) else { return };
        loop {
            if WaitForSingleObject(h, INFINITE) != WAIT_OBJECT_0 {
                return;
            }
            if PostMessageW(Some(hwnd), WM_DIR, WPARAM(0), LPARAM(0)).is_err() {
                return;
            }
            if FindNextChangeNotification(h).is_err() {
                return;
            }
        }
    });
}

fn kick(hwnd: HWND) {
    with(|a| {
        if !a.framing {
            a.framing = true;
            a.last = Instant::now();
            unsafe { SetTimer(Some(hwnd), T_FRAME, 15, None) };
        }
    });
}

fn work_area_of(pt: POINT) -> (RECT, f32) {
    unsafe {
        let m = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut info);
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        (info.rcWork, dx as f32 / 96.0)
    }
}

fn primary() -> (RECT, f32) {
    work_area_of(POINT { x: 0, y: 0 })
}

impl App {
    fn dpi(&self) -> f32 {
        work_area_of(POINT { x: self.x.value as i32, y: self.y.value as i32 + 4 }).1
    }

    fn zoom(&self) -> f32 {
        self.isle.settings.get("float_size").and_then(Value::as_f64).map(|z| z as f32).unwrap_or(DEFAULT_SIZE).clamp(0.75, 2.5)
    }

    fn scale(&self) -> f32 {
        self.dpi() * self.zoom()
    }

    /// Top center of the primary screen, a little below its edge.
    fn home(&self) -> (f32, f32) {
        let (r, dpi) = primary();
        ((r.left + r.right) as f32 / 2.0, r.top as f32 + HOME_GAP * dpi)
    }

    fn place_for_settings(&self) -> (f32, f32) {
        let (r, _) = primary();
        match self.isle.settings.get("float_at") {
            Some(Value::Object(o)) => {
                let fx = o.get("x").and_then(Value::as_f64).unwrap_or(0.5) as f32;
                let fy = o.get("y").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
                self.keep_on_screen((r.left as f32 + fx * w, r.top as f32 + fy * h))
            }
            _ => self.home(),
        }
    }

    fn keep_on_screen(&self, (x, y): (f32, f32)) -> (f32, f32) {
        unsafe {
            let (vx, vy) = (GetSystemMetrics(SM_XVIRTUALSCREEN) as f32, GetSystemMetrics(SM_YVIRTUALSCREEN) as f32);
            let (vw, vh) = (GetSystemMetrics(SM_CXVIRTUALSCREEN) as f32, GetSystemMetrics(SM_CYVIRTUALSCREEN) as f32);
            let s = self.scale();
            let half = self.isle.w.target.min(self.isle.w.value) * s / 2.0;
            (x.clamp(vx + half.min(vw / 2.0), vx + vw - half.min(vw / 2.0)), y.clamp(vy, vy + vh - (BASE + 8.0) * s))
        }
    }

    fn save_place(&mut self, home: bool) {
        if home {
            if let Some(o) = self.isle.settings.as_object_mut() {
                o.remove("float_at");
            }
        } else {
            let (r, _) = primary();
            let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
            self.isle.settings["float_at"] = json!({"x": (self.x.target - r.left as f32) / w, "y": (self.y.target - r.top as f32) / h});
        }
        self.isle.save_settings();
    }

    /// Draws the island and hands the picture to Windows, at its place on the screen.
    fn paint(&mut self) {
        let s = self.scale();
        let pix = self.isle.render(s);
        let (w, h) = (pix.width() as i32, pix.height() as i32);
        let left = (self.x.value - pix.width() as f32 / 2.0).round() as i32;
        let top = (self.y.value - MARGIN * s).round() as i32;
        unsafe {
            let screen = GetDC(None);
            if self.dib.map(|d| d.3 != w || d.4 != h).unwrap_or(true) {
                if let Some((dc, bmp, ..)) = self.dib.take() {
                    let _ = DeleteDC(dc);
                    let _ = DeleteObject(bmp.into());
                }
                let dc = CreateCompatibleDC(Some(screen));
                let bi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits = std::ptr::null_mut();
                if let Ok(bmp) = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
                    SelectObject(dc, bmp.into());
                    self.dib = Some((dc, bmp, bits as *mut u8, w, h));
                }
            }
            if let Some((dc, _, bits, ..)) = self.dib {
                let src = pix.data();
                let dst = std::slice::from_raw_parts_mut(bits, src.len());
                for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                    d[0] = s[2];
                    d[1] = s[1];
                    d[2] = s[0];
                    d[3] = s[3];
                }
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                let _ = UpdateLayeredWindow(
                    self.hwnd,
                    Some(screen),
                    Some(&POINT { x: left, y: top }),
                    Some(&SIZE { cx: w, cy: h }),
                    Some(dc),
                    Some(&POINT { x: 0, y: 0 }),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                );
            }
            ReleaseDC(None, screen);
            let name = self.isle.accessible_name();
            if name != self.title {
                let _ = SetWindowTextW(self.hwnd, PCWSTR(wide(&name).as_ptr()));
                self.title = name;
            }
        }
    }

    /// From window pixels to the island's own units.
    fn local(&self, cx: i32, cy: i32) -> (f32, f32) {
        let s = self.scale();
        let w = 2.0 * (self.isle.w.value * s / 2.0).round();
        let left = (self.x.value - (w / 2.0 + MARGIN * s)).round();
        let top = (self.y.value - MARGIN * s).round();
        let mut p = POINT { x: cx, y: cy };
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut p);
        }
        ((p.x as f32 - left) / s - MARGIN, (p.y as f32 - top) / s - MARGIN)
    }

    fn frame(&mut self) -> bool {
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        let mut busy = self.isle.tick(dt);
        busy |= self.x.step(dt, 700.0) | self.y.step(dt, 700.0);
        self.paint();
        busy || self.drag.is_some()
    }
}

fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

fn lparam_xy(l: LPARAM) -> (i32, i32) {
    ((l.0 & 0xffff) as i16 as i32, ((l.0 >> 16) & 0xffff) as i16 as i32)
}

extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER => {
                match wp.0 {
                    T_FRAME => {
                        let more = with(|a| a.frame()).unwrap_or(false);
                        if !more {
                            let _ = KillTimer(Some(hwnd), T_FRAME);
                            with(|a| a.framing = false);
                        }
                    }
                    T_SECOND => {
                        with(|a| {
                            a.isle.refresh();
                            a.isle.animations = animations_on();
                            // Other always-on-top windows can come in front; take the top back.
                            let _ = SetWindowPos(a.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                        });
                        kick(hwnd);
                    }
                    T_CHANGE => {
                        let _ = KillTimer(Some(hwnd), T_CHANGE);
                        let quit = with(|a| {
                            let q = a.isle.command();
                            a.isle.refresh();
                            q
                        });
                        if quit == Some(true) {
                            let _ = DestroyWindow(hwnd);
                        }
                        kick(hwnd);
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_DIR => {
                // a burst of changes is read once, as on Linux
                SetTimer(Some(hwnd), T_CHANGE, 60, None);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let (cx, cy) = lparam_xy(lp);
                with(|a| {
                    if !a.tracking {
                        let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut t);
                        a.tracking = true;
                    }
                    let (px, py) = cursor();
                    let home = a.home();
                    let dpi = a.dpi();
                    if let Some(d) = a.drag.as_mut() {
                        if !d.moving && ((px - d.down.0).abs() > 4 || (py - d.down.1).abs() > 4) {
                            d.moving = true;
                            a.isle.drag_started();
                        }
                        if d.moving {
                            let raw = (px as f32 - d.grab.0, py as f32 - d.grab.1);
                            let ((x, y), held) = magnet::place(raw, home, dpi);
                            let was_held = d.held;
                            d.held = held;
                            if held {
                                // snaps in with a spring: the magnet
                                a.x.target = x;
                                a.y.target = y;
                                if !was_held {
                                    a.x.speed *= 0.3;
                                    a.y.speed *= 0.3;
                                }
                            } else {
                                let (x, y) = a.keep_on_screen((x, y));
                                a.x.target = x;
                                a.y.target = y;
                                a.x.jump();
                                a.y.jump();
                            }
                            return;
                        }
                    }
                    let (x, y) = a.local(cx, cy);
                    a.isle.pointer(x, y);
                });
                kick(hwnd);
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                with(|a| {
                    a.tracking = false;
                    if a.drag.is_none() {
                        a.isle.leave();
                    }
                });
                kick(hwnd);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                SetCapture(hwnd);
                let (px, py) = cursor();
                with(|a| {
                    a.drag = Some(Drag { grab: (px as f32 - a.x.value, py as f32 - a.y.value), down: (px, py), moving: false, held: false });
                    a.isle.press();
                });
                kick(hwnd);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                // Taken first: ReleaseCapture sends WM_CAPTURECHANGED at once, which forgets the drag, and the click with it.
                let drag = with(|a| a.drag.take()).flatten();
                let _ = ReleaseCapture();
                let (cx, cy) = lparam_xy(lp);
                let action = with(|a| {
                    let d = drag?;
                    if d.moving {
                        a.isle.release();
                        a.save_place(d.held);
                        let (cx, cy) = (cx, cy);
                        let (x, y) = a.local(cx, cy);
                        a.isle.pointer(x, y);
                        None
                    } else {
                        let (x, y) = a.local(cx, cy);
                        a.isle.click(x, y)
                    }
                })
                .flatten();
                if let Some(Action::OpenClaude(host)) = action {
                    open_claude(host.as_deref());
                }
                kick(hwnd);
                LRESULT(0)
            }
            WM_CAPTURECHANGED => {
                with(|a| {
                    if a.drag.as_ref().map(|d| d.moving).unwrap_or(false) {
                        let held = a.drag.as_ref().unwrap().held;
                        a.save_place(held);
                    }
                    a.drag = None;
                    a.isle.release();
                });
                kick(hwnd);
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                menu(hwnd);
                kick(hwnd);
                LRESULT(0)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
                with(|a| {
                    let (x, y) = a.place_for_settings();
                    a.x.target = x;
                    a.y.target = y;
                    a.x.jump();
                    a.y.jump();
                });
                kick(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                with(|a| {
                    if let Some(mut c) = a.watcher.take() {
                        let _ = c.kill();
                    }
                    let _ = std::fs::remove_file(a.isle.dir.join(".island-status"));
                });
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

/// The Claude desktop app opens at the conversation shown, when it is installed (it handles claude:// links).
fn open_claude(host: Option<&str>) {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CLASSES_ROOT, w!("claude"), None, KEY_READ, &mut key).is_err() {
            return;
        }
        let _ = RegCloseKey(key);
        let uri = match host {
            Some(h) => format!("claude://code/continue?session={}&source=desktop_action", encode(h)),
            None => "claude://code/main-window?source=desktop_action".into(),
        };
        ShellExecuteW(None, w!("open"), PCWSTR(wide(&uri).as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn menu(hwnd: HWND) {
    let Some(entries) = with(|a| a.isle.menu()) else { return };
    let zoom = with(|a| a.zoom()).unwrap_or(DEFAULT_SIZE);
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        for e in &entries {
            if e.separator {
                let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
            } else if e.id == 0 {
                let _ = AppendMenuW(m, MF_STRING | MF_GRAYED, 0, PCWSTR(wide(&e.label).as_ptr()));
            } else {
                let flags = MF_STRING | if e.checked { MF_CHECKED } else { MF_UNCHECKED };
                let _ = AppendMenuW(m, flags, e.id as usize, PCWSTR(wide(&e.label).as_ptr()));
            }
            if e.label == "Choose a picture…" {
                // the size sits with the look of the island
                if let Ok(sub) = CreatePopupMenu() {
                    for (i, z) in SIZES.iter().enumerate() {
                        let flags = MF_STRING | if (z - zoom).abs() < 0.01 { MF_CHECKED } else { MF_UNCHECKED };
                        let _ = AppendMenuW(sub, flags, 1000 + i, PCWSTR(wide(&format!("{}%", (z * 100.0) as i32)).as_ptr()));
                    }
                    let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, w!("Size"));
                }
            }
        }
        let (px, py) = cursor();
        let _ = SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_TOPALIGN | TPM_CENTERALIGN, px, py, Some(0), hwnd, None).0 as u32;
        let _ = DestroyMenu(m);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        if (1000..1000 + SIZES.len() as u32).contains(&id) {
            with(|a| {
                a.isle.settings["float_size"] = json!(SIZES[(id - 1000) as usize]);
                a.isle.save_settings();
                let (x, y) = a.keep_on_screen((a.x.target, a.y.target));
                a.x.target = x;
                a.y.target = y;
            });
            return;
        }
        let result = with(|a| {
            let r = a.isle.menu_choose(id);
            a.isle.menu_closed();
            r
        });
        match result {
            Some(MenuResult::ChoosePicture) => choose_picture(hwnd),
            Some(MenuResult::Home) => {
                with(|a| {
                    let (x, y) = a.home();
                    a.x.target = x;
                    a.y.target = y;
                    a.save_place(true);
                });
            }
            Some(MenuResult::OpenClaude) => open_claude(None),
            Some(MenuResult::Quit) => {
                let _ = DestroyWindow(hwnd);
            }
            _ => {}
        }
    }
}

/// Windows' own file dialog; the picture is copied like pick_icon.py does, so the original can move.
fn choose_picture(hwnd: HWND) {
    let mut buf = vec![0u16; 1024];
    let filter: Vec<u16> = "Pictures (PNG, SVG, JPEG)\0*.png;*.svg;*.jpg;*.jpeg\0\0".encode_utf16().collect();
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: windows::core::PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrTitle: w!("Choose a picture for the island"),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut ofn) }.as_bool() {
        return;
    }
    let n = buf.iter().position(|c| *c == 0).unwrap_or(0);
    let path = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
    if let Err(e) = use_picture(&path) {
        let text = wide(&e);
        unsafe { MessageBoxW(Some(hwnd), PCWSTR(text.as_ptr()), w!("Atoll"), MB_OK | MB_ICONINFORMATION) };
    }
}

fn use_picture(path: &Path) -> Result<(), String> {
    let lower = path.to_string_lossy().to_lowercase();
    let ext = [".png", ".svg", ".jpg", ".jpeg"].into_iter().find(|e| lower.ends_with(e)).ok_or("Use a PNG, SVG or JPEG file.")?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() > 4 << 20 {
        return Err("This picture is over 4 MB; a 20-pixel icon needs much less.".into());
    }
    crate::island::load_picture(path, 40).ok_or("This file could not be read as a picture.")?;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    let name = format!("{:012x}{}", h.finish() & 0xffff_ffff_ffff, if lower.ends_with("-symbolic.svg") { "-symbolic.svg" } else { ext });
    let icons = paths::icons();
    let _ = std::fs::create_dir_all(&icons);
    for old in std::fs::read_dir(&icons).into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(old.path());
    }
    let dest = icons.join(name);
    std::fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
    with(|a| {
        a.isle.settings["icon"] = json!("file");
        a.isle.settings["icon_file"] = json!(dest.to_string_lossy());
        a.isle.save_settings();
        a.isle.apply_icon();
        a.isle.retarget();
    });
    Ok(())
}
