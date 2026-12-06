#[cfg(target_os = "linux")]
use std::fs::{File, OpenOptions};
#[cfg(target_os = "linux")]
use std::io::{Read, Write};
#[cfg(target_os = "linux")]
use std::os::unix::fs::OpenOptionsExt;
#[cfg(target_os = "linux")]
use std::os::unix::io::AsRawFd;
#[cfg(target_os = "linux")]
use std::time::Instant;

const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
#[cfg(target_os = "linux")]
const EV_MSC: u16 = 0x04;

const SYN_REPORT: u16 = 0x00;
const SYN_MT_REPORT: u16 = 0x02;
#[cfg(target_os = "linux")]
const MSC_RAW: u16 = 0x03;

#[cfg(target_os = "linux")]
const MSC_RAW_GSENSOR_PORTRAIT_DOWN: i32 = 0x17;
#[cfg(target_os = "linux")]
const MSC_RAW_GSENSOR_PORTRAIT_UP: i32 = 0x18;
#[cfg(target_os = "linux")]
const MSC_RAW_GSENSOR_LANDSCAPE_RIGHT: i32 = 0x19;
#[cfg(target_os = "linux")]
const MSC_RAW_GSENSOR_LANDSCAPE_LEFT: i32 = 0x1a;

#[cfg(target_os = "linux")]
const KEY_POWER: u16 = 116;
#[cfg(target_os = "linux")]
const KEY_F1: u16 = 59;
#[cfg(target_os = "linux")]
const KEY_F2: u16 = 60;
#[cfg(target_os = "linux")]
const KEY_PAGEUP: u16 = 104;
#[cfg(target_os = "linux")]
const KEY_PAGEDOWN: u16 = 109;
#[cfg(target_os = "linux")]
const KEY_KOBO_PREV: u16 = 193;
#[cfg(target_os = "linux")]
const KEY_KOBO_NEXT: u16 = 194;
const BTN_TOUCH: u16 = 0x14A;

const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
#[cfg(target_os = "linux")]
const ABS_Z: u16 = 0x02;
const ABS_PRESSURE: u16 = 0x18;
#[cfg(target_os = "linux")]
const ABS_MT_SLOT: u16 = 0x2f;
const ABS_MT_TOUCH_MAJOR: u16 = 0x30;
const ABS_MT_POSITION_X: u16 = 0x35;
const ABS_MT_POSITION_Y: u16 = 0x36;
const ABS_MT_TOOL_TYPE: u16 = 0x37;
const ABS_MT_TRACKING_ID: u16 = 0x39;
const ABS_MT_PRESSURE: u16 = 0x3a;

const MT_TOOL_PEN: i32 = 1;

#[cfg(target_os = "linux")]
const INPUT_PROP_DIRECT: u16 = 0x01;
#[cfg(target_os = "linux")]
const INPUT_PROP_ACCELEROMETER: u16 = 0x06;

#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Copy, Clone)]
struct InputEvent {
    tv_sec: libc::c_long,
    tv_usec: libc::c_long,
    etype: u16,
    code: u16,
    value: i32,
}

#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Default)]
struct InputAbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

#[derive(Debug, Clone)]
pub struct TouchCalib {
    pub fb_w: u32,
    pub fb_h: u32,
    pub fb_rotate: u32,
    pub swap: Option<bool>,
    pub flip_x: Option<bool>,
    pub flip_y: Option<bool>,
    pub product_hint: Option<String>,
    pub model_id_hint: Option<u16>,
}

impl TouchCalib {
    #[cfg(target_os = "linux")]
    pub fn from_fb(
        fb_w: u32,
        fb_h: u32,
        fb_rotate: u32,
        swap: Option<bool>,
        flip_x: Option<bool>,
        flip_y: Option<bool>,
    ) -> Self {
        Self {
            fb_w,
            fb_h,
            fb_rotate,
            swap,
            flip_x,
            flip_y,
            product_hint: read_kobo_product(),
            model_id_hint: read_kobo_model_id(),
        }
    }
}

#[allow(dead_code)]
pub enum InputMsg {
    Tap(u32, u32),
    PowerKey,
    PagePrev,
    PageNext,
    Rotate(u8),
}

/// Returns `(mirroring_scheme, swapping_scheme, startup_rotation)` matching Plato & FBInk
/// for the detected Kobo / Tolino model.
pub fn detect_kobo_touch_profile(product: Option<&str>, model_id: Option<u16>) -> ((i8, i8), i8, u8) {
    if let Some(id) = model_id {
        match id {
            390 | 690 => return ((2, 1), 1, 1), // Libra Colour (monza) / Tolino Vision Color
            389 => return ((2, 1), 1, 1),       // Elipsa 2E (condor)
            388 => return ((3, 1), 1, 1),       // Libra 2 (io)
            384 => return ((3, 1), 0, 0),       // Libra H2O (storm)
            383 => return ((0, 1), 1, 1),       // Sage (cadmus)
            377 | 380 => return ((2, -1), 1, 1), // Forma (frost)
            374 => return ((3, 1), 1, 1),       // Aura H2O Ed2 v1 (snow)
            378 => return ((0, -1), 1, 3),      // Aura H2O Ed2 v2 (snow r2)
            393 | 693 | 391 | 691 | 386 | 376 | 382 => return ((2, 1), 1, 3),
            _ => {}
        }
    }

    if let Some(prod) = product {
        let p = prod.trim().to_ascii_lowercase();
        if p.starts_with("monza") || p.starts_with("condor") {
            return ((2, 1), 1, 1);
        }
        if p.starts_with("io") {
            return ((3, 1), 1, 1);
        }
        if p.starts_with("storm") {
            return ((3, 1), 0, 0);
        }
        if p.starts_with("cadmus") {
            return ((0, 1), 1, 1);
        }
        if p.starts_with("frost") {
            return ((2, -1), 1, 1);
        }
    }

    ((2, 1), 1, 3)
}

/// Resolves `(swap, flip_x, flip_y)` for raw touch coordinates into `/dev/fb0` coordinates.
pub fn resolve_touch_axes(span_x: i32, span_y: i32, cal: &TouchCalib) -> (bool, bool, bool) {
    let auto_swap = (span_x > span_y) != (cal.fb_w > cal.fb_h);
    let ((mxy, dir), swapping_scheme, startup_rotation) =
        detect_kobo_touch_profile(cal.product_hint.as_deref(), cal.model_id_hint);

    let r = (cal.fb_rotate % 4) as i8;
    let eff_rot = if (r % 2 == swapping_scheme) == auto_swap {
        r
    } else {
        startup_rotation as i8
    };

    let mx = (4 + mxy + dir) % 4;
    let my = (4 + mxy - dir) % 4;
    let auto_flip_x = eff_rot == mxy || eff_rot == mx;
    let auto_flip_y = eff_rot == mxy || eff_rot == my;

    let swap = cal.swap.unwrap_or(auto_swap);
    let flip_x = cal.flip_x.unwrap_or(auto_flip_x);
    let flip_y = cal.flip_y.unwrap_or(auto_flip_y);
    (swap, flip_x, flip_y)
}

pub fn raw_to_fb(
    rx: i32,
    ry: i32,
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
    cal: &TouchCalib,
) -> (u32, u32) {
    let span_x = (max_x - min_x).max(1);
    let span_y = (max_y - min_y).max(1);
    let nx = ((rx - min_x) as f32 / span_x as f32).clamp(0.0, 1.0);
    let ny = ((ry - min_y) as f32 / span_y as f32).clamp(0.0, 1.0);

    let (swap, flip_x, flip_y) = resolve_touch_axes(span_x, span_y, cal);

    let (u, v) = if swap { (ny, nx) } else { (nx, ny) };
    let u = if flip_x { 1.0 - u } else { u };
    let v = if flip_y { 1.0 - v } else { v };

    let sx = (u * (cal.fb_w as f32)) as i32;
    let sy = (v * (cal.fb_h as f32)) as i32;
    (
        sx.clamp(0, (cal.fb_w as i32).saturating_sub(1)) as u32,
        sy.clamp(0, (cal.fb_h as i32).saturating_sub(1)) as u32,
    )
}

/// Multi-protocol Linux evdev touch state machine supporting Protocol B (`ABS_MT_TRACKING_ID -1`),
/// Snow protocol (`BTN_TOUCH 0`), Protocol A (`SYN_MT_REPORT` empty frame), pressure-zero lift,
/// and hovering stylus rejection.
pub struct TouchTracker {
    rx: i32,
    ry: i32,
    touch_down: bool,
    saw_pos_pressure: bool,
    saw_btn_touch: bool,
    tool_is_pen: bool,
    uses_mt_report: bool,
    frame_has_mt_contact: bool,
    frame_released: bool,
    frame_pressure: Option<i32>,
}

impl TouchTracker {
    pub fn new(init_x: i32, init_y: i32) -> Self {
        Self {
            rx: init_x,
            ry: init_y,
            touch_down: false,
            saw_pos_pressure: false,
            saw_btn_touch: false,
            tool_is_pen: false,
            uses_mt_report: false,
            frame_has_mt_contact: false,
            frame_released: false,
            frame_pressure: None,
        }
    }

    pub fn feed(&mut self, etype: u16, code: u16, value: i32) -> Option<(i32, i32)> {
        match etype {
            EV_ABS => match code {
                ABS_MT_POSITION_X | ABS_X => {
                    self.rx = value;
                    self.frame_has_mt_contact = true;
                }
                ABS_MT_POSITION_Y | ABS_Y => {
                    self.ry = value;
                    self.frame_has_mt_contact = true;
                }
                ABS_MT_TOOL_TYPE => {
                    self.tool_is_pen = value == MT_TOOL_PEN;
                }
                ABS_MT_TRACKING_ID => {
                    if value >= 0 {
                        self.frame_has_mt_contact = true;
                        if !self.tool_is_pen {
                            self.touch_down = true;
                        }
                    } else if self.touch_down {
                        self.frame_released = true;
                    } else {
                        self.tool_is_pen = false;
                    }
                }
                ABS_MT_PRESSURE | ABS_PRESSURE | ABS_MT_TOUCH_MAJOR => {
                    self.frame_pressure = Some(value);
                    if value > 0 {
                        self.saw_pos_pressure = true;
                        self.touch_down = true;
                        self.frame_has_mt_contact = true;
                    } else if self.touch_down && self.saw_pos_pressure {
                        self.frame_released = true;
                    }
                }
                _ => {}
            },
            EV_KEY if code == BTN_TOUCH => {
                if value == 1 {
                    self.touch_down = true;
                    self.saw_btn_touch = true;
                } else if value == 0 && self.touch_down {
                    self.frame_released = true;
                }
            }
            EV_SYN => match code {
                SYN_MT_REPORT => {
                    self.uses_mt_report = true;
                }
                SYN_REPORT => {
                    // Reject hovering stylus contact (pen near screen with pressure == 0)
                    if self.tool_is_pen
                        && self.frame_pressure == Some(0)
                        && !self.saw_pos_pressure
                        && !self.saw_btn_touch
                    {
                        self.touch_down = false;
                        self.frame_released = false;
                    }

                    // Protocol A empty frame indicates all contacts lifted
                    if self.uses_mt_report && self.touch_down && !self.frame_has_mt_contact {
                        self.frame_released = true;
                    }

                    self.frame_has_mt_contact = false;
                    self.frame_pressure = None;

                    if self.frame_released {
                        self.frame_released = false;
                        self.touch_down = false;
                        self.saw_pos_pressure = false;
                        self.saw_btn_touch = false;
                        self.tool_is_pen = false;
                        return Some((self.rx, self.ry));
                    }
                }
                _ => {}
            },
            _ => {}
        }
        None
    }
}

#[cfg(target_os = "linux")]
fn read_kobo_model_id() -> Option<u16> {
    let raw = std::fs::read_to_string("/mnt/onboard/.kobo/version").ok()?;
    let line = raw.lines().next()?.trim();
    if line.len() < 3 {
        return None;
    }
    line[line.len() - 3..].parse::<u16>().ok()
}

#[cfg(target_os = "linux")]
fn read_kobo_product() -> Option<String> {
    if let Ok(p) = std::env::var("PRODUCT") {
        let trimmed = p.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn evdev_has_bit(fd: i32, ev_type: u16, bit: u16) -> bool {
    let mut buf = [0u8; 96];
    let len = buf.len() as libc::c_ulong;
    // _IOC(_IOC_READ=2, 'E'=0x45, 0x20 + ev_type, len)
    let req: libc::c_ulong = (2u32 << 30) as libc::c_ulong
        | (len << 16)
        | (0x45u32 << 8) as libc::c_ulong
        | (0x20 + ev_type as libc::c_ulong);
    let rc = unsafe { libc::ioctl(fd, req as _, buf.as_mut_ptr()) };
    if rc < 0 {
        return false;
    }
    let idx = (bit / 8) as usize;
    let shift = bit % 8;
    idx < buf.len() && (buf[idx] & (1 << shift)) != 0
}

#[cfg(target_os = "linux")]
fn evdev_has_prop(fd: i32, prop_bit: u16) -> bool {
    let mut buf = [0u8; 16];
    let len = buf.len() as libc::c_ulong;
    // EVIOCGPROP(len): _IOC(_IOC_READ=2, 'E'=0x45, 0x09, len)
    let req: libc::c_ulong = (2u32 << 30) as libc::c_ulong
        | (len << 16)
        | (0x45u32 << 8) as libc::c_ulong
        | 0x09;
    let rc = unsafe { libc::ioctl(fd, req as _, buf.as_mut_ptr()) };
    if rc < 0 {
        return false;
    }
    let idx = (prop_bit / 8) as usize;
    let shift = prop_bit % 8;
    idx < buf.len() && (buf[idx] & (1 << shift)) != 0
}

#[cfg(target_os = "linux")]
fn evdev_name(fd: i32) -> String {
    let mut buf = [0u8; 128];
    let len = buf.len() as libc::c_ulong;
    // EVIOCGNAME(len): _IOC(_IOC_READ=2, 'E'=0x45, 0x06, len)
    let req: libc::c_ulong = (2u32 << 30) as libc::c_ulong
        | (len << 16)
        | (0x45u32 << 8) as libc::c_ulong
        | 0x06;
    let rc = unsafe { libc::ioctl(fd, req as _, buf.as_mut_ptr()) };
    if rc <= 0 {
        return String::from("unknown");
    }
    let nul = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..nul]).into_owned()
}

#[cfg(target_os = "linux")]
fn get_abs_range(fd: i32, axis: u16) -> Option<(i32, i32)> {
    let mut info = InputAbsInfo::default();
    let req: libc::c_ulong = 0x8018_4540 + (axis as libc::c_ulong);
    let rc = unsafe { libc::ioctl(fd, req as _, &mut info as *mut InputAbsInfo) };
    if rc == 0 && info.maximum > info.minimum {
        Some((info.minimum, info.maximum))
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
struct TouchDev {
    file: File,
    path: String,
    name: String,
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
    tracker: TouchTracker,
}

#[cfg(target_os = "linux")]
impl TouchDev {
    fn open_from_file(file: File, path: String, cal: &TouchCalib) -> Self {
        let fd = file.as_raw_fd();
        let name = evdev_name(fd);
        let (min_x, max_x) = get_abs_range(fd, ABS_MT_POSITION_X)
            .or_else(|| get_abs_range(fd, ABS_X))
            .unwrap_or((0, cal.fb_h.max(cal.fb_w) as i32));
        let (min_y, max_y) = get_abs_range(fd, ABS_MT_POSITION_Y)
            .or_else(|| get_abs_range(fd, ABS_Y))
            .unwrap_or((0, cal.fb_w.min(cal.fb_h) as i32));
        Self {
            file,
            path,
            name,
            min_x,
            max_x,
            min_y,
            max_y,
            tracker: TouchTracker::new(min_x, min_y),
        }
    }
}

#[cfg(target_os = "linux")]
struct KeyDev {
    file: File,
    path: String,
    name: String,
}

#[cfg(target_os = "linux")]
fn is_touch_evdev(fd: i32) -> bool {
    let has_ev_abs = evdev_has_bit(fd, 0, EV_ABS);
    if !has_ev_abs {
        return false;
    }
    let has_ev_key = evdev_has_bit(fd, 0, EV_KEY);
    let has_abs_xy = evdev_has_bit(fd, EV_ABS, ABS_X) && evdev_has_bit(fd, EV_ABS, ABS_Y);

    let is_accel = evdev_has_prop(fd, INPUT_PROP_ACCELEROMETER)
        || (!has_ev_key && has_abs_xy && evdev_has_bit(fd, EV_ABS, ABS_Z));
    if is_accel {
        return false;
    }

    let mut has_mt = evdev_has_bit(fd, EV_ABS, ABS_MT_POSITION_X)
        && evdev_has_bit(fd, EV_ABS, ABS_MT_POSITION_Y);
    // Unset has_mt if device erroneously claims to have all ABS axes
    if has_mt && evdev_has_bit(fd, EV_ABS, ABS_MT_SLOT) && evdev_has_bit(fd, EV_ABS, ABS_MT_SLOT - 1) {
        has_mt = false;
    }

    let has_st_or_tablet = has_abs_xy
        && (evdev_has_bit(fd, EV_KEY, BTN_TOUCH) || evdev_has_prop(fd, INPUT_PROP_DIRECT));

    has_mt || has_st_or_tablet
}

#[cfg(target_os = "linux")]
fn is_key_or_gyro_evdev(fd: i32) -> bool {
    let is_key = evdev_has_bit(fd, 0, EV_KEY)
        && (evdev_has_bit(fd, EV_KEY, KEY_POWER)
            || evdev_has_bit(fd, EV_KEY, KEY_F1)
            || evdev_has_bit(fd, EV_KEY, KEY_F2)
            || evdev_has_bit(fd, EV_KEY, KEY_PAGEUP)
            || evdev_has_bit(fd, EV_KEY, KEY_PAGEDOWN)
            || evdev_has_bit(fd, EV_KEY, KEY_KOBO_PREV)
            || evdev_has_bit(fd, EV_KEY, KEY_KOBO_NEXT));
    let is_gyro = evdev_has_bit(fd, 0, EV_MSC) && evdev_has_bit(fd, EV_MSC, MSC_RAW);
    is_key || is_gyro
}

#[cfg(target_os = "linux")]
fn open_evdev_devices(cal: &TouchCalib) -> (Vec<TouchDev>, Vec<KeyDev>) {
    let mut touches: Vec<TouchDev> = Vec::new();
    let mut keys: Vec<KeyDev> = Vec::new();

    for idx in 0..16 {
        let path = format!("/dev/input/event{}", idx);
        let Ok(file) = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&path)
        else {
            continue;
        };
        let fd = file.as_raw_fd();

        if is_touch_evdev(fd) {
            touches.push(TouchDev::open_from_file(file, path, cal));
            continue;
        }

        if is_key_or_gyro_evdev(fd) {
            let name = evdev_name(fd);
            keys.push(KeyDev { file, path, name });
        }
    }

    if touches.is_empty() {
        for cand in [
            "/dev/input/by-path/platform-2-0010-event",
            "/dev/input/by-path/platform-1-0038-event",
            "/dev/input/by-path/platform-1-0010-event",
            "/dev/input/by-path/platform-0-0010-event",
            "/dev/input/event1",
        ] {
            if let Ok(file) = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(cand)
            {
                touches.push(TouchDev::open_from_file(file, cand.to_string(), cal));
                break;
            }
        }
    }

    if keys.is_empty() {
        for cand in [
            "/dev/input/by-path/platform-gpio-keys-event",
            "/dev/input/by-path/platform-ntx_event0-event",
            "/dev/input/event0",
        ] {
            if let Ok(file) = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(cand)
            {
                let name = evdev_name(file.as_raw_fd());
                keys.push(KeyDev {
                    file,
                    path: cand.to_string(),
                    name,
                });
                break;
            }
        }
    }

    (touches, keys)
}

#[cfg(target_os = "linux")]
fn write_input_diag_log(cal: &TouchCalib, touches: &[TouchDev], keys: &[KeyDev]) {
    let Ok(mut f) = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open("/tmp/inklyrics_input.log")
    else {
        return;
    };
    let _ = writeln!(
        f,
        "fb={}x{} rotate={} product={:?} model_id={:?} override_swap={:?} override_fx={:?} override_fy={:?}",
        cal.fb_w,
        cal.fb_h,
        cal.fb_rotate,
        cal.product_hint,
        cal.model_id_hint,
        cal.swap,
        cal.flip_x,
        cal.flip_y
    );
    for t in touches {
        let span_x = (t.max_x - t.min_x).max(1);
        let span_y = (t.max_y - t.min_y).max(1);
        let (swap, fx, fy) = resolve_touch_axes(span_x, span_y, cal);
        let _ = writeln!(
            f,
            "touch: {} ({}) x=[{}..{}] y=[{}..{}] -> swap={} flip_x={} flip_y={}",
            t.path, t.name, t.min_x, t.max_x, t.min_y, t.max_y, swap, fx, fy
        );
    }
    for k in keys {
        let _ = writeln!(f, "key: {} ({})", k.path, k.name);
    }
}

#[cfg(target_os = "linux")]
pub fn has_gsensor() -> bool {
    for idx in 0..16 {
        let path = format!("/dev/input/event{}", idx);
        let Ok(file) = OpenOptions::new().read(true).open(&path) else {
            continue;
        };
        let fd = file.as_raw_fd();
        if evdev_has_bit(fd, 0, EV_MSC) && evdev_has_bit(fd, EV_MSC, MSC_RAW) {
            return true;
        }
    }
    false
}

#[cfg(target_os = "linux")]
fn drain_events(file: &mut File, out: &mut Vec<InputEvent>) {
    let ev_size = std::mem::size_of::<InputEvent>();
    let mut buf = [0u8; 512];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let count = n / ev_size;
                for i in 0..count {
                    let ev = unsafe {
                        std::ptr::read_unaligned(buf.as_ptr().add(i * ev_size) as *const InputEvent)
                    };
                    out.push(ev);
                }
                if n < buf.len() {
                    break;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(_) => break,
        }
    }
}

#[cfg(target_os = "linux")]
fn handle_key_or_gyro_event<F>(ev: &InputEvent, on_msg: &mut F) -> bool
where
    F: FnMut(InputMsg) -> bool,
{
    if ev.etype == EV_KEY && ev.value == 0 {
        let msg = match ev.code {
            KEY_POWER => Some(InputMsg::PowerKey),
            KEY_F1 | KEY_PAGEUP | KEY_KOBO_PREV => Some(InputMsg::PagePrev),
            KEY_F2 | KEY_PAGEDOWN | KEY_KOBO_NEXT => Some(InputMsg::PageNext),
            _ => None,
        };
        if let Some(m) = msg {
            return on_msg(m);
        }
    } else if ev.etype == EV_MSC && ev.code == MSC_RAW {
        let orient = match ev.value {
            MSC_RAW_GSENSOR_PORTRAIT_UP => Some(0u8),
            MSC_RAW_GSENSOR_LANDSCAPE_RIGHT => Some(1u8),
            MSC_RAW_GSENSOR_PORTRAIT_DOWN => Some(2u8),
            MSC_RAW_GSENSOR_LANDSCAPE_LEFT => Some(3u8),
            _ => None,
        };
        if let Some(o) = orient {
            return on_msg(InputMsg::Rotate(o));
        }
    }
    true
}

#[cfg(target_os = "linux")]
pub fn run_event_loop<F>(cal: TouchCalib, mut on_msg: F)
where
    F: FnMut(InputMsg) -> bool,
{
    let (mut f_touches, mut f_keys) = open_evdev_devices(&cal);
    write_input_diag_log(&cal, &f_touches, &f_keys);
    if f_touches.is_empty() && f_keys.is_empty() {
        return;
    }

    let mut last_tap = Instant::now() - std::time::Duration::from_secs(2);
    let mut events = Vec::with_capacity(64);
    let n_touches = f_touches.len();

    loop {
        let mut pfds = Vec::with_capacity(n_touches + f_keys.len());
        for td in &f_touches {
            pfds.push(libc::pollfd {
                fd: td.file.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            });
        }
        for kd in &f_keys {
            pfds.push(libc::pollfd {
                fd: kd.file.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            });
        }

        let rc = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, 5000) };
        if rc <= 0 {
            continue;
        }

        for (i, kd) in f_keys.iter_mut().enumerate() {
            if (pfds[n_touches + i].revents & libc::POLLIN) != 0 {
                events.clear();
                drain_events(&mut kd.file, &mut events);
                for ev in &events {
                    if !handle_key_or_gyro_event(ev, &mut on_msg) {
                        return;
                    }
                }
            }
        }

        for (i, td) in f_touches.iter_mut().enumerate() {
            if (pfds[i].revents & libc::POLLIN) != 0 {
                events.clear();
                drain_events(&mut td.file, &mut events);
                for ev in &events {
                    if !handle_key_or_gyro_event(ev, &mut on_msg) {
                        return;
                    }
                    if let Some((rx, ry)) = td.tracker.feed(ev.etype, ev.code, ev.value) {
                        if last_tap.elapsed().as_millis() < 180 {
                            continue;
                        }
                        last_tap = Instant::now();
                        let (sx, sy) = raw_to_fb(
                            rx,
                            ry,
                            td.min_x,
                            td.max_x,
                            td.min_y,
                            td.max_y,
                            &cal,
                        );
                        if !on_msg(InputMsg::Tap(sx, sy)) {
                            return;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn libra_calib(fb_w: u32, fb_h: u32, fb_rotate: u32) -> TouchCalib {
        TouchCalib {
            fb_w,
            fb_h,
            fb_rotate,
            swap: None,
            flip_x: None,
            flip_y: None,
            product_hint: Some("monza".to_string()),
            model_id_hint: Some(390),
        }
    }

    fn clara_calib(fb_w: u32, fb_h: u32, fb_rotate: u32) -> TouchCalib {
        TouchCalib {
            fb_w,
            fb_h,
            fb_rotate,
            swap: None,
            flip_x: None,
            flip_y: None,
            product_hint: Some("spaColour".to_string()),
            model_id_hint: Some(393),
        }
    }

    #[test]
    fn libra_colour_corners_all_rotations() {
        // Real corner taps from Kobo Libra Colour (Plato #364, raw panel 1680x1264)
        // rot=1 (portrait 1264x1680): top-left ~(1560,107), top-right ~(1602,1166),
        // bottom-right ~(102,1174), bottom-left ~(84,78)
        let cal1 = libra_calib(1264, 1680, 1);
        let (sx, sy) = raw_to_fb(1560, 107, 0, 1680, 0, 1264, &cal1);
        assert!(sx < 150 && sy < 150, "rot=1 top-left got ({}, {})", sx, sy);

        let (sx, sy) = raw_to_fb(1602, 1166, 0, 1680, 0, 1264, &cal1);
        assert!(sx > 1100 && sy < 150, "rot=1 top-right got ({}, {})", sx, sy);

        let (sx, sy) = raw_to_fb(102, 1174, 0, 1680, 0, 1264, &cal1);
        assert!(sx > 1100 && sy > 1500, "rot=1 bottom-right got ({}, {})", sx, sy);

        let (sx, sy) = raw_to_fb(84, 78, 0, 1680, 0, 1264, &cal1);
        assert!(sx < 150 && sy > 1500, "rot=1 bottom-left got ({}, {})", sx, sy);

        // rot=0 (landscape 1680x1264): top-left ~(99, 74)
        let cal0 = libra_calib(1680, 1264, 0);
        let (sx, sy) = raw_to_fb(99, 74, 0, 1680, 0, 1264, &cal0);
        assert!(sx < 150 && sy < 150, "rot=0 top-left got ({}, {})", sx, sy);

        // rot=2 (landscape 1680x1264): top-left ~(1585, 1174)
        let cal2 = libra_calib(1680, 1264, 2);
        let (sx, sy) = raw_to_fb(1585, 1174, 0, 1680, 0, 1264, &cal2);
        assert!(sx < 150 && sy < 150, "rot=2 top-left got ({}, {})", sx, sy);

        // rot=3 (portrait 1264x1680): top-left ~(92, 1193)
        let cal3 = libra_calib(1264, 1680, 3);
        let (sx, sy) = raw_to_fb(92, 1193, 0, 1680, 0, 1264, &cal3);
        assert!(sx < 150 && sy < 150, "rot=3 top-left got ({}, {})", sx, sy);
    }

    #[test]
    fn clara_colour_corners() {
        // Clara Colour boots at rot=3 (1072x1448, raw 1448x1072) with flip_x=true, flip_y=false
        let cal3 = clara_calib(1072, 1448, 3);
        assert_eq!(resolve_touch_axes(1448, 1072, &cal3), (true, true, false));
        let (sx, sy) = raw_to_fb(89, 1380, 0, 1448, 0, 1072, &cal3);
        assert!(sx < 150 && sy < 150, "clara rot=3 top-left got ({}, {})", sx, sy);

        assert_eq!(resolve_touch_axes(1448, 1072, &clara_calib(1448, 1072, 0)), (false, false, false));
        assert_eq!(resolve_touch_axes(1448, 1072, &clara_calib(1072, 1448, 1)), (true, false, true));
        assert_eq!(resolve_touch_axes(1448, 1072, &clara_calib(1448, 1072, 2)), (false, true, true));
    }

    #[test]
    fn other_kobo_profiles_and_parity_fallback() {
        // Libra 2 (388): mirroring=(3,1) -> rot=1 gives swap=true, flip_x=false, flip_y=false
        let libra2 = TouchCalib {
            fb_w: 1264,
            fb_h: 1680,
            fb_rotate: 1,
            swap: None,
            flip_x: None,
            flip_y: None,
            product_hint: Some("luna".to_string()),
            model_id_hint: Some(388),
        };
        assert_eq!(resolve_touch_axes(1680, 1264, &libra2), (true, false, false));

        // Libra H2O (384): mirroring=(3,1) -> mx=0, my=2; swapping=0, startup=0 -> rot=0 gives swap=true, flip_x=true, flip_y=false
        let libra_h2o = TouchCalib {
            fb_w: 1264,
            fb_h: 1680,
            fb_rotate: 0,
            swap: None,
            flip_x: None,
            flip_y: None,
            product_hint: None,
            model_id_hint: Some(384),
        };
        assert_eq!(resolve_touch_axes(1680, 1264, &libra_h2o), (true, true, false));

        // Sage (383): mirroring=(0,1), rot=1 -> mx=1, my=3 -> swap=true, flip_x=true, flip_y=false
        let sage = TouchCalib {
            fb_w: 1440,
            fb_h: 1920,
            fb_rotate: 1,
            swap: None,
            flip_x: None,
            flip_y: None,
            product_hint: None,
            model_id_hint: Some(383),
        };
        assert_eq!(resolve_touch_axes(1920, 1440, &sage), (true, true, false));

        // Forma (377): mirroring=(2,-1), rot=1 -> mx=1, my=3 -> swap=true, flip_x=true, flip_y=false
        let forma = TouchCalib {
            fb_w: 1440,
            fb_h: 1920,
            fb_rotate: 1,
            swap: None,
            flip_x: None,
            flip_y: None,
            product_hint: None,
            model_id_hint: Some(377),
        };
        assert_eq!(resolve_touch_axes(1920, 1440, &forma), (true, true, false));

        // Parity-mismatch safeguard: kernel reports fb_rotate=0 while fb is portrait 1264x1680 on Libra Colour
        let mismatched = libra_calib(1264, 1680, 0);
        assert_eq!(resolve_touch_axes(1680, 1264, &mismatched), (true, false, true));
    }

    #[test]
    fn tracker_protocol_b_and_dedup() {
        let mut tr = TouchTracker::new(0, 0);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_TRACKING_ID, 0), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_POSITION_X, 420), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_POSITION_Y, 840), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), None);

        // Both TRACKING_ID=-1 and BTN_TOUCH=0 in the same release frame -> emits once
        assert_eq!(tr.feed(EV_ABS, ABS_MT_TRACKING_ID, -1), None);
        assert_eq!(tr.feed(EV_KEY, BTN_TOUCH, 0), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), Some((420, 840)));
    }

    #[test]
    fn tracker_snow_protocol_btn_touch() {
        let mut tr = TouchTracker::new(0, 0);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_TRACKING_ID, 0), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_POSITION_X, 300), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_POSITION_Y, 500), None);
        assert_eq!(tr.feed(EV_KEY, BTN_TOUCH, 1), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), None);

        // Snow devices never send TRACKING_ID=-1, only BTN_TOUCH=0
        assert_eq!(tr.feed(EV_KEY, BTN_TOUCH, 0), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), Some((300, 500)));
    }

    #[test]
    fn tracker_protocol_a_syn_mt_report() {
        let mut tr = TouchTracker::new(0, 0);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_POSITION_X, 710), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_POSITION_Y, 220), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_PRESSURE, 64), None);
        assert_eq!(tr.feed(EV_SYN, SYN_MT_REPORT, 0), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), None);

        // Empty frame (SYN_MT_REPORT + SYN_REPORT without contact data) indicates lift
        assert_eq!(tr.feed(EV_SYN, SYN_MT_REPORT, 0), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), Some((710, 220)));
    }

    #[test]
    fn tracker_pressure_zero_release() {
        let mut tr = TouchTracker::new(0, 0);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_TRACKING_ID, 1), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_POSITION_X, 900), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_POSITION_Y, 600), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_PRESSURE, 50), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), None);

        assert_eq!(tr.feed(EV_ABS, ABS_MT_PRESSURE, 0), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), Some((900, 600)));
    }

    #[test]
    fn tracker_stylus_hover_rejected() {
        let mut tr = TouchTracker::new(0, 0);
        // Hovering stylus (TOOL_TYPE=1, PRESSURE=0) must NOT trigger a tap when leaving
        assert_eq!(tr.feed(EV_ABS, ABS_MT_TRACKING_ID, 0), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_TOOL_TYPE, MT_TOOL_PEN), None);
        assert_eq!(tr.feed(EV_ABS, ABS_X, 500), None);
        assert_eq!(tr.feed(EV_ABS, ABS_Y, 500), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_PRESSURE, 0), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), None);

        assert_eq!(tr.feed(EV_ABS, ABS_MT_TRACKING_ID, -1), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), None);

        // Actual stylus press (PRESSURE > 0) followed by lift (PRESSURE = 0) SHOULD trigger tap
        assert_eq!(tr.feed(EV_ABS, ABS_MT_TRACKING_ID, 0), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_TOOL_TYPE, MT_TOOL_PEN), None);
        assert_eq!(tr.feed(EV_ABS, ABS_X, 512), None);
        assert_eq!(tr.feed(EV_ABS, ABS_Y, 612), None);
        assert_eq!(tr.feed(EV_ABS, ABS_MT_PRESSURE, 128), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), None);

        assert_eq!(tr.feed(EV_ABS, ABS_MT_PRESSURE, 0), None);
        assert_eq!(tr.feed(EV_SYN, SYN_REPORT, 0), Some((512, 612)));
    }
}
