use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::time::Instant;

const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const EV_MSC: u16 = 0x04;
const MSC_RAW: u16 = 0x03;

const MSC_RAW_GSENSOR_PORTRAIT_DOWN: i32 = 0x17;
const MSC_RAW_GSENSOR_PORTRAIT_UP: i32 = 0x18;
const MSC_RAW_GSENSOR_LANDSCAPE_RIGHT: i32 = 0x19;
const MSC_RAW_GSENSOR_LANDSCAPE_LEFT: i32 = 0x1a;

const KEY_POWER: u16 = 116;
const KEY_F1: u16 = 59;
const KEY_F2: u16 = 60;
const KEY_PAGEUP: u16 = 104;
const KEY_PAGEDOWN: u16 = 109;
const KEY_KOBO_PREV: u16 = 193;
const KEY_KOBO_NEXT: u16 = 194;
const BTN_TOUCH: u16 = 0x14A;

const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_MT_POSITION_X: u16 = 0x35;
const ABS_MT_POSITION_Y: u16 = 0x36;
const ABS_MT_TRACKING_ID: u16 = 0x39;

#[repr(C)]
#[derive(Copy, Clone)]
struct InputEvent {
    tv_sec: libc::c_long,
    tv_usec: libc::c_long,
    etype: u16,
    code: u16,
    value: i32,
}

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

pub struct TouchCalib {
    pub fb_w: u32,
    pub fb_h: u32,
    pub swap: Option<bool>,
    pub flip_x: Option<bool>,
    pub flip_y: Option<bool>,
}

pub enum InputMsg {
    Tap(u32, u32),
    PowerKey,
    PagePrev,
    PageNext,
    Rotate(u8),
}

fn evdev_has_bit(fd: i32, ev_type: u16, bit: u16) -> bool {
    let mut buf = [0u8; 96];
    let len = buf.len() as libc::c_ulong;
    // _IOC(_IOC_READ=2, 'E'=0x45, 0x20 + ev_type, len)
    let req: libc::c_ulong =
        (2u32 << 30) as libc::c_ulong | (len << 16) | (0x45u32 << 8) as libc::c_ulong | (0x20 + ev_type as libc::c_ulong);
    let rc = unsafe { libc::ioctl(fd, req as _, buf.as_mut_ptr()) };
    if rc < 0 {
        return false;
    }
    let idx = (bit / 8) as usize;
    let shift = bit % 8;
    idx < buf.len() && (buf[idx] & (1 << shift)) != 0
}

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

fn open_evdev_devices() -> (Option<File>, Vec<File>) {
    let mut touch: Option<File> = None;
    let mut keys: Vec<File> = Vec::new();

    for idx in 0..10 {
        let path = format!("/dev/input/event{}", idx);
        let Ok(file) = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&path)
        else {
            continue;
        };
        let fd = file.as_raw_fd();

        if touch.is_none()
            && evdev_has_bit(fd, 0, EV_ABS)
            && (evdev_has_bit(fd, EV_ABS, ABS_MT_POSITION_X) || evdev_has_bit(fd, EV_ABS, ABS_X))
        {
            touch = Some(file);
            continue;
        }

        let is_key = evdev_has_bit(fd, 0, EV_KEY)
            && (evdev_has_bit(fd, EV_KEY, KEY_POWER)
                || evdev_has_bit(fd, EV_KEY, KEY_F1)
                || evdev_has_bit(fd, EV_KEY, KEY_F2)
                || evdev_has_bit(fd, EV_KEY, KEY_PAGEUP)
                || evdev_has_bit(fd, EV_KEY, KEY_PAGEDOWN)
                || evdev_has_bit(fd, EV_KEY, KEY_KOBO_PREV)
                || evdev_has_bit(fd, EV_KEY, KEY_KOBO_NEXT));
        let is_gyro = evdev_has_bit(fd, 0, EV_MSC) && evdev_has_bit(fd, EV_MSC, MSC_RAW);

        if is_key || is_gyro {
            keys.push(file);
        }
    }

    if touch.is_none() {
        touch = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open("/dev/input/event1")
            .ok();
    }
    if keys.is_empty() {
        if let Ok(fk) = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open("/dev/input/event0")
        {
            keys.push(fk);
        }
    }

    (touch, keys)
}

pub fn has_gsensor() -> bool {
    for idx in 0..10 {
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

fn raw_to_fb(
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

    let touch_landscape = span_x > span_y;
    let fb_landscape = cal.fb_w > cal.fb_h;
    let auto_swap = touch_landscape != fb_landscape;
    let swap = cal.swap.unwrap_or(auto_swap);
    let flip_x = cal.flip_x.unwrap_or(swap);
    let flip_y = cal.flip_y.unwrap_or(false);

    let (u, v) = if swap { (ny, nx) } else { (nx, ny) };
    let u = if flip_x { 1.0 - u } else { u };
    let v = if flip_y { 1.0 - v } else { v };

    let sx = (u * (cal.fb_w as f32)) as i32;
    let sy = (v * (cal.fb_h as f32)) as i32;
    (
        sx.clamp(0, (cal.fb_w as i32) - 1) as u32,
        sy.clamp(0, (cal.fb_h as i32) - 1) as u32,
    )
}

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

pub fn run_event_loop<F>(cal: TouchCalib, mut on_msg: F)
where
    F: FnMut(InputMsg) -> bool,
{
    let (Some(mut f_touch), mut f_keys) = open_evdev_devices() else {
        return;
    };

    let (min_x, max_x) = get_abs_range(f_touch.as_raw_fd(), ABS_MT_POSITION_X)
        .or_else(|| get_abs_range(f_touch.as_raw_fd(), ABS_X))
        .unwrap_or((0, cal.fb_h.max(cal.fb_w) as i32));

    let (min_y, max_y) = get_abs_range(f_touch.as_raw_fd(), ABS_MT_POSITION_Y)
        .or_else(|| get_abs_range(f_touch.as_raw_fd(), ABS_Y))
        .unwrap_or((0, cal.fb_w.min(cal.fb_h) as i32));

    let mut rx = min_x;
    let mut ry = min_y;
    let mut touch_down = false;
    let mut last_tap = Instant::now() - std::time::Duration::from_secs(2);
    let mut events = Vec::with_capacity(64);

    loop {
        let mut pfds = Vec::with_capacity(1 + f_keys.len());
        pfds.push(libc::pollfd {
            fd: f_touch.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        });
        for fk in &f_keys {
            pfds.push(libc::pollfd {
                fd: fk.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            });
        }

        let rc = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, 5000) };
        if rc <= 0 {
            continue;
        }

        for (i, fk) in f_keys.iter_mut().enumerate() {
            if (pfds[1 + i].revents & libc::POLLIN) != 0 {
                events.clear();
                drain_events(fk, &mut events);
                for ev in &events {
                    if ev.etype == EV_KEY && ev.value == 0 {
                        let msg = match ev.code {
                            KEY_POWER => Some(InputMsg::PowerKey),
                            KEY_F1 | KEY_PAGEUP | KEY_KOBO_PREV => Some(InputMsg::PagePrev),
                            KEY_F2 | KEY_PAGEDOWN | KEY_KOBO_NEXT => Some(InputMsg::PageNext),
                            _ => None,
                        };
                        if let Some(m) = msg {
                            if !on_msg(m) {
                                return;
                            }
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
                            if !on_msg(InputMsg::Rotate(o)) {
                                return;
                            }
                        }
                    }
                }
            }
        }

        if (pfds[0].revents & libc::POLLIN) != 0 {
            events.clear();
            drain_events(&mut f_touch, &mut events);
            for ev in &events {
                let mut released = false;
                if ev.etype == EV_ABS {
                    match ev.code {
                        ABS_MT_POSITION_X | ABS_X => rx = ev.value,
                        ABS_MT_POSITION_Y | ABS_Y => ry = ev.value,
                        ABS_MT_TRACKING_ID => {
                            if ev.value >= 0 {
                                touch_down = true;
                            } else if touch_down {
                                touch_down = false;
                                released = true;
                            }
                        }
                        _ => {}
                    }
                } else if ev.etype == EV_KEY && ev.code == BTN_TOUCH {
                    if ev.value == 1 {
                        touch_down = true;
                    } else if ev.value == 0 && touch_down {
                        touch_down = false;
                        released = true;
                    }
                }

                if released {
                    if last_tap.elapsed().as_millis() < 180 {
                        continue;
                    }
                    last_tap = Instant::now();
                    let (sx, sy) = raw_to_fb(rx, ry, min_x, max_x, min_y, max_y, &cal);
                    if !on_msg(InputMsg::Tap(sx, sy)) {
                        return;
                    }
                }
            }
        }
    }
}
