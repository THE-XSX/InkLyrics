use crate::net::{CoverImage, MusicState};
use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform,
};

#[cfg(target_os = "linux")]
use std::fs::OpenOptions;
#[cfg(target_os = "linux")]
use std::io::{Seek, SeekFrom, Write};
#[cfg(target_os = "linux")]
use std::os::unix::io::AsRawFd;
#[cfg(target_os = "linux")]
use std::process::Command;
#[cfg(target_os = "linux")]
use std::sync::OnceLock;

pub const REF_PORTRAIT_W: f32 = 758.0;
pub const REF_PORTRAIT_H: f32 = 1024.0;

#[cfg(target_os = "linux")]
pub const FB_PATH: &str = "/dev/fb0";

#[cfg(target_os = "linux")]
static FB_LOCK: Mutex<()> = Mutex::new(());

#[cfg(target_os = "linux")]
static FBINK_PATH_CACHE: OnceLock<Option<String>> = OnceLock::new();

#[derive(Debug, Clone, Copy)]
pub struct FbInfo {
    pub width: u32,
    pub height: u32,
    pub stride_bytes: usize,
    pub bpp: u32,
    pub is_bgra: bool,
    pub rotate: u32,
}

impl Default for FbInfo {
    fn default() -> Self {
        Self {
            width: 758,
            height: 1024,
            stride_bytes: 768 * 4,
            bpp: 32,
            is_bgra: true,
            rotate: 0,
        }
    }
}

#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Default)]
struct FbBitfield {
    offset: u32,
    length: u32,
    msb_right: u32,
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct FbVarScreeninfo {
    xres: u32,
    yres: u32,
    xres_virtual: u32,
    yres_virtual: u32,
    xoffset: u32,
    yoffset: u32,
    bits_per_pixel: u32,
    grayscale: u32,
    red: FbBitfield,
    green: FbBitfield,
    blue: FbBitfield,
    transp: FbBitfield,
    _timing: [u32; 14], // nonstd..vmode (u32 indices 20..33)
    rotate: u32,        // u32 index 34
    _tail: [u32; 9],    // colorspace + reserved + slack
}

#[cfg(target_os = "linux")]
impl Default for FbVarScreeninfo {
    fn default() -> Self {
        Self {
            xres: 0,
            yres: 0,
            xres_virtual: 0,
            yres_virtual: 0,
            xoffset: 0,
            yoffset: 0,
            bits_per_pixel: 0,
            grayscale: 0,
            red: FbBitfield::default(),
            green: FbBitfield::default(),
            blue: FbBitfield::default(),
            transp: FbBitfield::default(),
            _timing: [0; 14],
            rotate: 0,
            _tail: [0; 9],
        }
    }
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct FbFixScreeninfo {
    id: [u8; 16],
    smem_start: libc::c_ulong,
    smem_len: u32,
    ftype: u32,
    type_aux: u32,
    visual: u32,
    xpanstep: u16,
    ypanstep: u16,
    ywrapstep: u16,
    line_length: u32,
    mmio_start: libc::c_ulong,
    mmio_len: u32,
    accel: u32,
    capabilities: u16,
    reserved: [u16; 2],
}

#[cfg(target_os = "linux")]
impl Default for FbFixScreeninfo {
    fn default() -> Self {
        Self {
            id: [0; 16],
            smem_start: 0,
            smem_len: 0,
            ftype: 0,
            type_aux: 0,
            visual: 0,
            xpanstep: 0,
            ypanstep: 0,
            ywrapstep: 0,
            line_length: 0,
            mmio_start: 0,
            mmio_len: 0,
            accel: 0,
            capabilities: 0,
            reserved: [0; 2],
        }
    }
}

impl FbInfo {
    #[cfg(target_os = "linux")]
    pub fn detect() -> Self {
        const FBIOGET_VSCREENINFO: libc::c_ulong = 0x4600;
        const FBIOGET_FSCREENINFO: libc::c_ulong = 0x4602;
        let Ok(fb) = OpenOptions::new().read(true).open(FB_PATH) else {
            return Self::default();
        };
        let fd = fb.as_raw_fd();
        let mut vinfo = FbVarScreeninfo::default();
        let mut finfo = FbFixScreeninfo::default();
        let v_ok = unsafe { libc::ioctl(fd, FBIOGET_VSCREENINFO as _, &mut vinfo as *mut FbVarScreeninfo) } == 0;
        let f_ok = unsafe { libc::ioctl(fd, FBIOGET_FSCREENINFO as _, &mut finfo as *mut FbFixScreeninfo) } == 0;

        if !v_ok || vinfo.xres < 200 || vinfo.yres < 200 {
            return Self::default();
        }
        let bpp = if vinfo.bits_per_pixel > 0 { vinfo.bits_per_pixel } else { 32 };
        let bytes_pp = (bpp / 8).max(1) as usize;
        let min_stride = (vinfo.xres as usize) * bytes_pp;
        let stride_bytes = if f_ok && (finfo.line_length as usize) >= min_stride {
            finfo.line_length as usize
        } else {
            min_stride
        };
        let is_bgra = vinfo.red.offset == 16 && vinfo.blue.offset == 0;

        Self {
            width: vinfo.xres,
            height: vinfo.yres,
            stride_bytes,
            bpp,
            is_bgra,
            rotate: vinfo.rotate,
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn detect() -> Self {
        Self::default()
    }

    #[allow(dead_code)]
    pub fn render_target_size(&self, want_landscape: bool) -> (u32, u32, bool) {
        let orient = if want_landscape {
            ScreenOrient::LandscapeCw
        } else {
            ScreenOrient::PortraitUp
        };
        let (w, h, rot) = self.render_target_size_orient(orient);
        (w, h, rot != 0)
    }

    pub fn render_target_size_orient(&self, orient: ScreenOrient) -> (u32, u32, u8) {
        let rot = orient.rot_steps(self);
        if rot % 2 == 0 {
            (self.width, self.height, rot)
        } else {
            (self.height, self.width, rot)
        }
    }
}

#[cfg(target_os = "linux")]
fn find_fbink_bin() -> Option<&'static str> {
    FBINK_PATH_CACHE
        .get_or_init(|| {
            for cand in [
                "/mnt/onboard/.adds/alpine/fbink",
                "/mnt/onboard/.adds/koreader/fbink",
                "/usr/bin/fbink",
                "/usr/local/bin/fbink",
            ] {
                if Path::new(cand).exists() {
                    return Some(cand.to_string());
                }
            }
            None
        })
        .as_deref()
}

pub struct FontEntry {
    pub id: String,
    pub label: String,
    pub font: FontArc,
}

pub struct Fonts {
    pub cjk: FontArc,
    pub cjk_bold: Option<FontArc>,
    pub latin_bold: FontArc,
    pub mono: FontArc,
    pub lyric_fonts: Vec<FontEntry>,
}

fn load_first_font(paths: &[&str]) -> Option<FontArc> {
    for p in paths {
        if let Ok(bytes) = fs::read(p) {
            if let Ok(font) = FontArc::try_from_vec(bytes) {
                return Some(font);
            }
        }
    }
    None
}

fn friendly_font_label(stem: &str) -> String {
    let low = stem.to_ascii_lowercase();
    if low.contains("wenkai") || low.contains("lxgw") {
        return "霞鹜文楷".to_string();
    }
    if low.contains("notoserif") || low.contains("sourcehanserif") {
        return "思源宋体".to_string();
    }
    if low.contains("notosanscjk") || low.contains("notosanssc") || low.contains("sourcehansans") {
        return "思源黑体".to_string();
    }
    if low.contains("simkai") || low.contains("kaiti") || low.contains("stkaiti") || low.contains("kai") {
        return "楷体".to_string();
    }
    if low.contains("simfang") || low.contains("fangsong") {
        return "仿宋".to_string();
    }
    if low.contains("simli") || low.contains("lisu") {
        return "隶书".to_string();
    }
    if low.contains("simyou") || low.contains("youyuan") || low.contains("yuan") {
        return "圆体".to_string();
    }
    if low.contains("simsun") || low.contains("song") || low.contains("ming") || low.contains("ryumin") {
        return "宋体".to_string();
    }
    if low.contains("simhei") || low.contains("hei") || low.contains("gothic") {
        return "黑体".to_string();
    }
    if low.contains("droidsansfallback") {
        return "安卓黑体".to_string();
    }
    if low.contains("rakutenserif") {
        return "Rakuten Serif".to_string();
    }
    if low.contains("rakutensans") {
        return "Rakuten Sans".to_string();
    }
    let clean: String = stem.chars().take(12).collect();
    if clean.is_empty() { "自定义".to_string() } else { clean }
}

fn scan_font_dir(dir: &Path, depth: u8, out: &mut Vec<FontEntry>, seen_labels: &mut HashSet<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();

    for p in paths {
        if p.is_dir() {
            if depth > 0 {
                scan_font_dir(&p, depth - 1, out, seen_labels);
            }
            continue;
        }
        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext != "ttf" && ext != "otf" {
            continue;
        }
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let low = stem.to_ascii_lowercase();
        if low.is_empty()
            || low.contains("icon")
            || low.contains("awesome")
            || low.contains("symbol")
            || low.contains("dingbat")
            || low.contains("emoji")
            || low.contains("nerdfont")
            || low.contains("bold")
            || low.contains("italic")
            || low.contains("light")
            || low.contains("thin")
            || low.contains("mono")
        {
            continue;
        }
        let Ok(bytes) = fs::read(&p) else {
            continue;
        };
        let Ok(font) = FontArc::try_from_vec(bytes) else {
            continue;
        };
        // Require Chinese or basic Latin coverage so lyric rendering works cleanly
        let has_cjk = font.glyph_id('的').0 != 0 || font.glyph_id('一').0 != 0;
        let has_latin = font.glyph_id('A').0 != 0 && font.glyph_id('a').0 != 0;
        if !has_cjk && !has_latin {
            continue;
        }
        // Only register CJK-capable fonts automatically (unless from user's explicit alpine/fonts or /mnt/onboard/fonts)
        let in_user_dir = dir.to_string_lossy().contains("alpine") || dir.to_string_lossy().ends_with("fonts");
        if !has_cjk && !in_user_dir {
            continue;
        }

        let mut label = friendly_font_label(stem);
        if seen_labels.contains(&label) {
            continue;
        }
        seen_labels.insert(label.clone());
        // Keep label concise for pill UI
        if label.chars().count() > 10 {
            label = label.chars().take(10).collect();
        }
        out.push(FontEntry {
            id: stem.to_string(),
            label,
            font,
        });
        if out.len() >= 10 {
            return;
        }
    }
}

impl Fonts {
    pub fn load() -> Result<Self, String> {
        let cjk = load_first_font(&[
            "/mnt/onboard/.adds/alpine/fonts/NotoSansCJKsc-Regular.otf",
            "/mnt/onboard/.adds/alpine/fonts/default.otf",
            "/mnt/onboard/.adds/alpine/fonts/default.ttf",
            "/mnt/onboard/.adds/koreader/fonts/noto/NotoSansCJKsc-Regular.otf",
            "/mnt/onboard/.adds/koreader/fonts/noto/NotoSansSC-Regular.otf",
            "/mnt/onboard/fonts/NotoSansCJKsc-Regular.otf",
            "/usr/local/Trolltech/QtEmbedded-4.6.2-arm/lib/fonts/Gothic-Regular.ttf",
            "/usr/local/Kobo/fonts/RakutenSans-Regular.ttf",
            "C:\\Windows\\Fonts\\NotoSansSC-VF.ttf",
            "C:\\Windows\\Fonts\\simhei.ttf",
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/STHeiti Medium.ttc",
            "/System/Library/Fonts/STHeiti Light.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
        ])
        .ok_or_else(|| "无法加载 CJK 字体".to_string())?;

        let cjk_bold = load_first_font(&[
            "/mnt/onboard/.adds/alpine/fonts/NotoSansCJKsc-Bold.otf",
            "/mnt/onboard/.adds/koreader/fonts/noto/NotoSansCJKsc-Bold.otf",
            "/mnt/onboard/.adds/koreader/fonts/noto/NotoSansSC-Bold.otf",
        ]);

        let latin_bold = load_first_font(&[
            "/mnt/onboard/.adds/alpine/fonts/NotoSans-Bold.ttf",
            "/mnt/onboard/.adds/koreader/fonts/noto/NotoSans-Bold.ttf",
            "C:\\Windows\\Fonts\\NotoSansSC-VF.ttf",
            "C:\\Windows\\Fonts\\consolab.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
            "/System/Library/Fonts/PingFang.ttc",
        ])
        .unwrap_or_else(|| cjk.clone());

        let mono = load_first_font(&[
            "/mnt/onboard/.adds/alpine/fonts/DroidSansMono.ttf",
            "/mnt/onboard/.adds/koreader/fonts/droid/DroidSansMono.ttf",
            "C:\\Windows\\Fonts\\consola.ttf",
            "/System/Library/Fonts/Menlo.ttc",
            "/System/Library/Fonts/Monaco.ttf",
        ])
        .unwrap_or_else(|| cjk.clone());

        let mut lyric_fonts = vec![FontEntry {
            id: "default".to_string(),
            label: "默认黑体".to_string(),
            font: cjk.clone(),
        }];
        let mut seen = HashSet::new();
        seen.insert("默认黑体".to_string());
        seen.insert("思源黑体".to_string());

        #[cfg(target_os = "linux")]
        {
            for (dir, depth) in [
                ("/mnt/onboard/.adds/alpine/fonts", 1u8),
                ("/mnt/onboard/fonts", 1u8),
                ("/mnt/onboard/.adds/koreader/fonts", 2u8),
                ("/usr/local/Trolltech/QtEmbedded-4.6.2-arm/lib/fonts", 0u8),
                ("/usr/local/Kobo/fonts", 0u8),
            ] {
                scan_font_dir(Path::new(dir), depth, &mut lyric_fonts, &mut seen);
            }
        }

        #[cfg(not(target_os = "linux"))]
        {
            for (id, label, path) in [
                ("simkai", "楷体", "C:\\Windows\\Fonts\\simkai.ttf"),
                ("simfang", "仿宋", "C:\\Windows\\Fonts\\simfang.ttf"),
                ("notoserif", "思源宋体", "C:\\Windows\\Fonts\\NotoSerifSC-VF.ttf"),
                ("simli", "隶书", "C:\\Windows\\Fonts\\SIMLI.TTF"),
                ("songti", "宋体", "/System/Library/Fonts/Supplemental/Songti.ttc"),
                ("kaiti", "楷体", "/System/Library/Fonts/Supplemental/Kaiti.ttc"),
                ("stheiti", "黑体", "/System/Library/Fonts/STHeiti Light.ttc"),
            ] {
                if let Some(f) = load_first_font(&[path]) {
                    lyric_fonts.push(FontEntry {
                        id: id.to_string(),
                        label: label.to_string(),
                        font: f,
                    });
                }
            }
        }

        Ok(Self {
            cjk,
            cjk_bold,
            latin_bold,
            mono,
            lyric_fonts,
        })
    }

    pub fn lyric_font_index(&self, id: &str) -> usize {
        if id.is_empty() || id == "default" {
            return 0;
        }
        self.lyric_fonts
            .iter()
            .position(|e| e.id == id)
            .unwrap_or(0)
    }

    pub fn lyric_font_label(&self, id: &str) -> &str {
        let idx = self.lyric_font_index(id);
        &self.lyric_fonts[idx].label
    }

    pub fn lyric_custom_font(&self, id: &str) -> Option<&FontArc> {
        let idx = self.lyric_font_index(id);
        if idx == 0 {
            None
        } else {
            Some(&self.lyric_fonts[idx].font)
        }
    }

    pub fn step_lyric_font(&self, cur_id: &str, delta: isize) -> String {
        let len = self.lyric_fonts.len() as isize;
        if len <= 1 {
            return "default".to_string();
        }
        let cur = self.lyric_font_index(cur_id) as isize;
        let next = ((cur + delta).rem_euclid(len)) as usize;
        self.lyric_fonts[next].id.clone()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayMode {
    Color,
    Bw,
    Dark,
}

impl DisplayMode {
    pub fn from_str(s: &str) -> Self {
        match s {
            "bw" => Self::Bw,
            "dark" => Self::Dark,
            _ => Self::Color,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Color => "color",
            Self::Bw => "bw",
            Self::Dark => "dark",
        }
    }

    pub fn tag_label(&self) -> &'static str {
        match self {
            Self::Color => "Kaleido 3",
            Self::Bw => "Carta 300",
            Self::Dark => "暗夜",
        }
    }

    pub fn toast_label(&self) -> &'static str {
        match self {
            Self::Color => "彩墨 · Kaleido 3",
            Self::Bw => "黑白 · Carta 300",
            Self::Dark => "暗夜 · 黑底反色",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::Color => Self::Bw,
            Self::Bw => Self::Dark,
            Self::Dark => Self::Color,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrientMode {
    Landscape,
    Portrait,
    Auto,
}

impl OrientMode {
    pub fn from_config(mode_str: &str, legacy_landscape: bool) -> Self {
        match mode_str {
            "auto" => Self::Auto,
            "portrait" => Self::Portrait,
            "landscape" => Self::Landscape,
            _ => {
                if legacy_landscape {
                    Self::Landscape
                } else {
                    Self::Portrait
                }
            }
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Landscape => "landscape",
            Self::Portrait => "portrait",
            Self::Auto => "auto",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScreenOrient {
    PortraitUp = 0,
    LandscapeCw = 1,
    PortraitDown = 2,
    LandscapeCcw = 3,
}

impl ScreenOrient {
    pub fn from_u8(v: u8) -> Self {
        match v % 4 {
            0 => Self::PortraitUp,
            1 => Self::LandscapeCw,
            2 => Self::PortraitDown,
            _ => Self::LandscapeCcw,
        }
    }

    pub fn is_landscape(&self) -> bool {
        matches!(self, Self::LandscapeCw | Self::LandscapeCcw)
    }

    pub fn rot_steps(&self, fb: &FbInfo) -> u8 {
        let base = if fb.width > fb.height { 3u8 } else { 0u8 };
        ((*self as u8) + base) % 4
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Main,
    Zen,
    Offline,
}

#[derive(Debug, Clone)]
pub struct UiState {
    pub view: ViewMode,
    pub cover_only: bool,
    pub show_sub: bool,
    pub display_mode: DisplayMode,
    pub landscape: bool,
    pub orient_mode: OrientMode,
    pub screen_orient: ScreenOrient,
    pub zen_pill: bool,
    pub sheet_open: bool,
    pub lyric_font: String,
    pub toast: Option<String>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            view: ViewMode::Main,
            cover_only: false,
            show_sub: true,
            display_mode: DisplayMode::Color,
            landscape: true,
            orient_mode: OrientMode::Landscape,
            screen_orient: ScreenOrient::LandscapeCw,
            zen_pill: false,
            sheet_open: false,
            lyric_font: "default".to_string(),
            toast: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HitRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl HitRect {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitAction {
    Exit,
    CycleDisplayMode,
    SetDisplayMode(DisplayMode),
    ToggleCover,
    EnterZen,
    ExitZen,
    OpenSheet,
    CloseSheet,
    Prev,
    PlayPause,
    Next,
    SeekBar,
    JumpPrevLyric,
    JumpNextLyric,
    ToggleZenPill,
    OffsetMinus,
    OffsetPlus,
    PrevLyricFont,
    NextLyricFont,
    SetCoverOnly(bool),
    SetShowSub(bool),
    SetOrientMode(OrientMode),
    FullRefresh,
    Reconnect,
    Noop,
}

pub struct ScreenLayout {
    pub hits: Vec<(HitRect, HitAction)>,
    pub lyrics_rect: Option<(u32, u32, u32, u32)>,
    pub progress_rect: Option<(u32, u32, u32, u32)>,
    pub play_btn_rect: Option<(u32, u32, u32, u32)>,
    pub zen_time_rect: Option<(u32, u32, u32, u32)>,
    pub rot_steps: u8,
    pub render_w: u32,
    pub render_h: u32,
    pub scale: f32,
    pub ox: f32,
    pub oy: f32,
    pub ref_w: f32,
    pub ref_h: f32,
}

impl ScreenLayout {
    pub fn hit_test(&self, lx: u32, ly: u32) -> Option<(HitAction, HitRect)> {
        let px = lx as f32;
        let py = ly as f32;
        for (rect, act) in self.hits.iter().rev() {
            if rect.contains(px, py) {
                if *act == HitAction::Noop {
                    return None;
                }
                return Some((*act, *rect));
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rgb(u8, u8, u8);

impl Rgb {
    fn to_tiny_color(self) -> Color {
        Color::from_rgba8(self.0, self.1, self.2, 255)
    }
}

fn parse_hex_rgb(hex: &str) -> Option<Rgb> {
    let h = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some(Rgb(r, g, b))
}

fn mix_rgb(a: Rgb, b: Rgb, weight_a: f32) -> Rgb {
    let wa = weight_a.clamp(0.0, 1.0);
    let wb = 1.0 - wa;
    Rgb(
        ((a.0 as f32) * wa + (b.0 as f32) * wb).round() as u8,
        ((a.1 as f32) * wa + (b.1 as f32) * wb).round() as u8,
        ((a.2 as f32) * wa + (b.2 as f32) * wb).round() as u8,
    )
}

#[derive(Clone, Copy)]
struct Theme {
    mode: DisplayMode,
    bg: Rgb,
    ink: Rgb,
    ink2: Rgb,
    ink3: Rgb,
    ink4: Rgb,
    fill: Rgb,
    track: Rgb,
    line: Rgb,
    accent: Rgb,
    accent_fg: Rgb,
    art_border: Rgb,
}

impl Theme {
    fn new(mode: DisplayMode, track_accent_hex: &str) -> Self {
        match mode {
            DisplayMode::Color => {
                let accent = parse_hex_rgb(track_accent_hex).unwrap_or(Rgb(0, 0, 0));
                Self {
                    mode,
                    bg: Rgb(255, 255, 255),
                    ink: Rgb(0, 0, 0),
                    ink2: Rgb(51, 51, 51),
                    ink3: Rgb(85, 85, 85),
                    ink4: Rgb(119, 119, 119),
                    fill: Rgb(238, 238, 238),
                    track: Rgb(221, 221, 221),
                    line: Rgb(204, 204, 204),
                    accent,
                    accent_fg: Rgb(255, 255, 255),
                    art_border: Rgb(187, 187, 187),
                }
            }
            DisplayMode::Bw => Self {
                mode,
                bg: Rgb(255, 255, 255),
                ink: Rgb(0, 0, 0),
                ink2: Rgb(51, 51, 51),
                ink3: Rgb(85, 85, 85),
                ink4: Rgb(119, 119, 119),
                fill: Rgb(238, 238, 238),
                track: Rgb(221, 221, 221),
                line: Rgb(204, 204, 204),
                accent: Rgb(0, 0, 0),
                accent_fg: Rgb(255, 255, 255),
                art_border: Rgb(187, 187, 187),
            },
            DisplayMode::Dark => Self {
                mode,
                bg: Rgb(0, 0, 0),
                ink: Rgb(255, 255, 255),
                ink2: Rgb(221, 221, 221),
                ink3: Rgb(170, 170, 170),
                ink4: Rgb(136, 136, 136),
                fill: Rgb(34, 34, 34),
                track: Rgb(68, 68, 68),
                line: Rgb(51, 51, 51),
                accent: Rgb(255, 255, 255),
                accent_fg: Rgb(0, 0, 0),
                art_border: Rgb(68, 68, 68),
            },
        }
    }
}

struct Canvas<'a> {
    pm: &'a mut Pixmap,
    s: f32,
    ox: f32,
    oy: f32,
}

impl<'a> Canvas<'a> {
    #[inline]
    fn tx(&self, x: f32) -> f32 {
        self.ox + x * self.s
    }

    #[inline]
    fn ty(&self, y: f32) -> f32 {
        self.oy + y * self.s
    }

    #[inline]
    fn ts(&self, v: f32) -> f32 {
        v * self.s
    }

    fn phys_rect(&self, x: f32, y: f32, w: f32, h: f32) -> (u32, u32, u32, u32) {
        let pw = self.pm.width() as i32;
        let ph = self.pm.height() as i32;
        let px0 = (self.tx(x).floor() as i32).clamp(0, pw - 1);
        let py0 = (self.ty(y).floor() as i32).clamp(0, ph - 1);
        let px1 = (self.tx(x + w).ceil() as i32).clamp(px0 + 1, pw);
        let py1 = (self.ty(y + h).ceil() as i32).clamp(py0 + 1, ph);
        (py0 as u32, px0 as u32, (px1 - px0) as u32, (py1 - py0) as u32)
    }

    fn fill_round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Option<Rgb>, stroke: Option<(Rgb, f32)>) {
        fill_round_rect_raw(
            self.pm,
            self.tx(x),
            self.ty(y),
            self.ts(w),
            self.ts(h),
            self.ts(r),
            fill,
            stroke.map(|(c, sw)| (c, (sw * self.s).max(1.0))),
        );
    }

    fn stroke_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, width: f32) {
        stroke_line_raw(
            self.pm,
            self.tx(x0),
            self.ty(y0),
            self.tx(x1),
            self.ty(y1),
            c,
            (width * self.s).max(1.0),
        );
    }

    fn stroke_polyline(&mut self, pts: &[(f32, f32)], c: Rgb, width: f32) {
        let scaled: Vec<(f32, f32)> = pts.iter().map(|&(px, py)| (self.tx(px), self.ty(py))).collect();
        stroke_polyline_raw(self.pm, &scaled, c, (width * self.s).max(1.0));
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, fill: Option<Rgb>, stroke: Option<(Rgb, f32)>) {
        fill_circle_raw(
            self.pm,
            self.tx(cx),
            self.ty(cy),
            self.ts(r),
            fill,
            stroke.map(|(c, sw)| (c, (sw * self.s).max(1.0))),
        );
    }

    fn fill_rect_alpha(&mut self, x: f32, y: f32, w: f32, h: f32, r: u8, g: u8, b: u8, a: u8) {
        if let Some(rect) = tiny_skia::Rect::from_xywh(self.tx(x), self.ty(y), self.ts(w), self.ts(h)) {
            self.pm.fill_rect(rect, &rgba_paint(r, g, b, a), Transform::identity(), None);
        }
    }

    fn measure(&self, fonts: &Fonts, role: FontRole, size: f32, text: &str) -> f32 {
        measure_text_raw(fonts, role, self.ts(size), text) / self.s
    }

    fn draw_text(&mut self, fonts: &Fonts, role: FontRole, size: f32, x: f32, top_y: f32, text: &str, col: Rgb) {
        draw_text_raw(self.pm, fonts, role, self.ts(size), self.tx(x), self.ty(top_y), text, col);
    }

    fn draw_centered_text(
        &mut self,
        fonts: &Fonts,
        role: FontRole,
        size: f32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        text: &str,
        col: Rgb,
    ) {
        let tw = self.measure(fonts, role, size, text);
        let tx = x + (w - tw) * 0.5;
        let ty = y + (h - size) * 0.5 - 1.5;
        self.draw_text(fonts, role, size, tx, ty, text, col);
    }

    fn truncate_ellipsis(&self, fonts: &Fonts, role: FontRole, size: f32, text: &str, max_w: f32) -> String {
        truncate_ellipsis_raw(fonts, role, self.ts(size), text, self.ts(max_w))
    }

    fn wrap_text(&self, fonts: &Fonts, role: FontRole, size: f32, text: &str, max_w: f32, max_lines: usize) -> Vec<String> {
        wrap_text_raw(fonts, role, self.ts(size), text, self.ts(max_w), max_lines)
    }
}

fn rgb_paint(c: Rgb) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c.0, c.1, c.2, 255);
    p.anti_alias = true;
    p
}

fn rgba_paint(r: u8, g: u8, b: u8, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(r, g, b, a);
    p.anti_alias = true;
    p
}

fn round_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

fn fill_round_rect_raw(
    pm: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    fill: Option<Rgb>,
    stroke: Option<(Rgb, f32)>,
) {
    if let Some(path) = round_rect_path(x, y, w, h, r) {
        if let Some(fv) = fill {
            pm.fill_path(&path, &rgb_paint(fv), FillRule::Winding, Transform::identity(), None);
        }
        if let Some((sv, sw)) = stroke {
            let st = Stroke {
                width: sw,
                ..Stroke::default()
            };
            pm.stroke_path(&path, &rgb_paint(sv), &st, Transform::identity(), None);
        }
    }
}

fn stroke_line_raw(pm: &mut Pixmap, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, width: f32) {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    if let Some(path) = pb.finish() {
        let st = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &rgb_paint(c), &st, Transform::identity(), None);
    }
}

fn stroke_polyline_raw(pm: &mut Pixmap, pts: &[(f32, f32)], c: Rgb, width: f32) {
    if pts.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for &(px, py) in &pts[1..] {
        pb.line_to(px, py);
    }
    if let Some(path) = pb.finish() {
        let st = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &rgb_paint(c), &st, Transform::identity(), None);
    }
}

fn fill_circle_raw(
    pm: &mut Pixmap,
    cx: f32,
    cy: f32,
    r: f32,
    fill: Option<Rgb>,
    stroke: Option<(Rgb, f32)>,
) {
    let mut pb = PathBuilder::new();
    pb.push_circle(cx, cy, r);
    if let Some(path) = pb.finish() {
        if let Some(fv) = fill {
            pm.fill_path(&path, &rgb_paint(fv), FillRule::Winding, Transform::identity(), None);
        }
        if let Some((sv, sw)) = stroke {
            let st = Stroke {
                width: sw,
                ..Stroke::default()
            };
            pm.stroke_path(&path, &rgb_paint(sv), &st, Transform::identity(), None);
        }
    }
}

#[derive(Clone, Copy)]
enum FontRole<'a> {
    Bold,
    Mono,
    Lyric(Option<&'a FontArc>, bool), // (custom font if any, subtle_bold)
}

fn pick_glyph<'a>(fonts: &'a Fonts, role: FontRole<'a>, ch: char) -> (&'a FontArc, ab_glyph::GlyphId) {
    match role {
        FontRole::Mono => {
            let g = fonts.mono.glyph_id(ch);
            if g.0 != 0 || ch == ' ' {
                (&fonts.mono, g)
            } else {
                (&fonts.cjk, fonts.cjk.glyph_id(ch))
            }
        }
        FontRole::Bold => {
            if ch.is_ascii() {
                let g = fonts.latin_bold.glyph_id(ch);
                if g.0 != 0 || ch == ' ' {
                    return (&fonts.latin_bold, g);
                }
            }
            if let Some(ref cb) = fonts.cjk_bold {
                let g = cb.glyph_id(ch);
                if g.0 != 0 || ch == ' ' {
                    return (cb, g);
                }
            }
            (&fonts.cjk, fonts.cjk.glyph_id(ch))
        }
        FontRole::Lyric(Some(custom), _) => {
            let g = custom.glyph_id(ch);
            if g.0 != 0 || ch == ' ' {
                (custom, g)
            } else {
                (&fonts.cjk, fonts.cjk.glyph_id(ch))
            }
        }
        FontRole::Lyric(None, subtle_bold) => {
            if subtle_bold {
                if ch.is_ascii() {
                    let g = fonts.latin_bold.glyph_id(ch);
                    if g.0 != 0 || ch == ' ' {
                        return (&fonts.latin_bold, g);
                    }
                }
                if let Some(ref cb) = fonts.cjk_bold {
                    let g = cb.glyph_id(ch);
                    if g.0 != 0 || ch == ' ' {
                        return (cb, g);
                    }
                }
            }
            (&fonts.cjk, fonts.cjk.glyph_id(ch))
        }
    }
}

fn faux_params(fonts: &Fonts, role: FontRole, size: f32) -> (bool, f32, f32) {
    match role {
        FontRole::Mono => (false, 0.0, 0.0),
        FontRole::Bold => {
            if fonts.cjk_bold.is_none() {
                (true, (size * 0.020).clamp(0.4, 1.3), 0.85)
            } else {
                (false, 0.0, 0.0)
            }
        }
        FontRole::Lyric(Some(_), subtle_bold) => {
            if subtle_bold {
                (true, (size * 0.015).clamp(0.35, 1.0), 0.72)
            } else {
                (false, 0.0, 0.0)
            }
        }
        FontRole::Lyric(None, subtle_bold) => {
            if subtle_bold && fonts.cjk_bold.is_none() {
                (true, (size * 0.020).clamp(0.4, 1.3), 0.85)
            } else {
                (false, 0.0, 0.0)
            }
        }
    }
}

fn measure_text_raw(fonts: &Fonts, role: FontRole, size: f32, text: &str) -> f32 {
    let scale = PxScale::from(size);
    let mut x = 0.0f32;
    let mut prev: Option<(*const FontArc, ab_glyph::GlyphId)> = None;
    let (use_faux, faux_dx, _) = faux_params(fonts, role, size);

    for ch in text.chars() {
        let (f_ref, gid) = pick_glyph(fonts, role, ch);
        let scaled = f_ref.as_scaled(scale);
        let f_ptr = f_ref as *const FontArc;
        if let Some((pp, pg)) = prev {
            if pp == f_ptr {
                x += scaled.kern(pg, gid);
            }
        }
        x += scaled.h_advance(gid);
        if use_faux && !ch.is_ascii() && ch != ' ' {
            x += faux_dx * 0.55;
        }
        prev = Some((f_ptr, gid));
    }
    x
}

#[inline]
fn eink_sharpen_cov(cov: f32) -> f32 {
    // 截断微弱羽化边缘 (<0.14) 防止墨水屏灰雾残影；拉实笔画核心 (>=0.72 -> 1.0)；中间过渡区用 smoothstep 增强锐度
    if cov < 0.14 {
        0.0
    } else if cov >= 0.72 {
        1.0
    } else {
        let t = (cov - 0.14) / (0.72 - 0.14);
        t * t * (3.0 - 2.0 * t)
    }
}

fn draw_text_raw(
    pm: &mut Pixmap,
    fonts: &Fonts,
    role: FontRole,
    size: f32,
    x: f32,
    top_y: f32,
    text: &str,
    col: Rgb,
) {
    let scale = PxScale::from(size);
    let ref_font = match role {
        FontRole::Bold => fonts.cjk_bold.as_ref().unwrap_or(&fonts.cjk),
        FontRole::Mono => &fonts.mono,
        FontRole::Lyric(Some(custom), _) => custom,
        FontRole::Lyric(None, subtle_bold) => {
            if subtle_bold {
                fonts.cjk_bold.as_ref().unwrap_or(&fonts.cjk)
            } else {
                &fonts.cjk
            }
        }
    };
    let baseline = (top_y + ref_font.as_scaled(scale).ascent()).round();

    let pw = pm.width() as i32;
    let ph = pm.height() as i32;
    let data = pm.data_mut();

    let mut cursor_x = x;
    let mut prev: Option<(*const FontArc, ab_glyph::GlyphId)> = None;
    let (use_faux, faux_dx, faux_alpha) = faux_params(fonts, role, size);
    let mut glyph_buf: Vec<f32> = Vec::new();

    for ch in text.chars() {
        let (f_ref, gid) = pick_glyph(fonts, role, ch);
        let scaled = f_ref.as_scaled(scale);
        let f_ptr = f_ref as *const FontArc;
        if let Some((pp, pg)) = prev {
            if pp == f_ptr {
                cursor_x += scaled.kern(pg, gid);
            }
        }
        let adv = scaled.h_advance(gid);
        let is_faux =
            use_faux && (!ch.is_ascii() || matches!(role, FontRole::Lyric(Some(_), _))) && ch != ' ';
        let snapped_x = cursor_x.round();

        if !is_faux {
            let glyph = gid.with_scale_and_position(scale, ab_glyph::point(snapped_x, baseline));
            if let Some(outlined) = f_ref.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                let ox = bounds.min.x.floor() as i32;
                let oy = bounds.min.y.floor() as i32;
                outlined.draw(|gx, gy, raw_cov| {
                    let cov = eink_sharpen_cov(raw_cov);
                    if cov <= 0.0 {
                        return;
                    }
                    let px = ox + gx as i32;
                    let py = oy + gy as i32;
                    if px >= 0 && px < pw && py >= 0 && py < ph {
                        let inv = 1.0 - cov;
                        let idx = ((py * pw + px) * 4) as usize;
                        data[idx] = ((data[idx] as f32) * inv + (col.0 as f32) * cov)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        data[idx + 1] = ((data[idx + 1] as f32) * inv + (col.1 as f32) * cov)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        data[idx + 2] = ((data[idx + 2] as f32) * inv + (col.2 as f32) * cov)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        data[idx + 3] = 255;
                    }
                });
            }
        } else {
            // 单字缓冲合并伪粗体：两次轮廓取 max 合并为单一干净轮廓，避免二次叠加产生重影与灰边
            let g0 = gid.with_scale_and_position(scale, ab_glyph::point(snapped_x, baseline));
            let g1 = gid.with_scale_and_position(scale, ab_glyph::point(snapped_x + faux_dx, baseline));
            let o0 = f_ref.outline_glyph(g0);
            let o1 = f_ref.outline_glyph(g1);
            if let Some(ref out0) = o0 {
                let b0 = out0.px_bounds();
                let (min_x, min_y, max_x, max_y) = if let Some(ref out1) = o1 {
                    let b1 = out1.px_bounds();
                    (
                        b0.min.x.min(b1.min.x).floor() as i32,
                        b0.min.y.min(b1.min.y).floor() as i32,
                        b0.max.x.max(b1.max.x).ceil() as i32,
                        b0.max.y.max(b1.max.y).ceil() as i32,
                    )
                } else {
                    (
                        b0.min.x.floor() as i32,
                        b0.min.y.floor() as i32,
                        b0.max.x.ceil() as i32,
                        b0.max.y.ceil() as i32,
                    )
                };
                let bw = (max_x - min_x).max(0) as usize;
                let bh = (max_y - min_y).max(0) as usize;
                if bw > 0 && bh > 0 {
                    glyph_buf.clear();
                    glyph_buf.resize(bw * bh, 0.0);

                    let ox0 = b0.min.x.floor() as i32 - min_x;
                    let oy0 = b0.min.y.floor() as i32 - min_y;
                    out0.draw(|gx, gy, cov| {
                        let bx = ox0 + gx as i32;
                        let by = oy0 + gy as i32;
                        if bx >= 0 && (bx as usize) < bw && by >= 0 && (by as usize) < bh {
                            let bi = (by as usize) * bw + (bx as usize);
                            if cov > glyph_buf[bi] {
                                glyph_buf[bi] = cov;
                            }
                        }
                    });

                    if let Some(ref out1) = o1 {
                        let b1 = out1.px_bounds();
                        let ox1 = b1.min.x.floor() as i32 - min_x;
                        let oy1 = b1.min.y.floor() as i32 - min_y;
                        let boost = faux_alpha.max(0.92);
                        out1.draw(|gx, gy, cov| {
                            let bx = ox1 + gx as i32;
                            let by = oy1 + gy as i32;
                            if bx >= 0 && (bx as usize) < bw && by >= 0 && (by as usize) < bh {
                                let bi = (by as usize) * bw + (bx as usize);
                                let c = (cov * boost).min(1.0);
                                if c > glyph_buf[bi] {
                                    glyph_buf[bi] = c;
                                }
                            }
                        });
                    }

                    for by in 0..bh {
                        let py = min_y + by as i32;
                        if py < 0 || py >= ph {
                            continue;
                        }
                        for bx in 0..bw {
                            let px = min_x + bx as i32;
                            if px < 0 || px >= pw {
                                continue;
                            }
                            let cov = eink_sharpen_cov(glyph_buf[by * bw + bx]);
                            if cov <= 0.0 {
                                continue;
                            }
                            let inv = 1.0 - cov;
                            let idx = ((py * pw + px) * 4) as usize;
                            data[idx] = ((data[idx] as f32) * inv + (col.0 as f32) * cov)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                            data[idx + 1] = ((data[idx + 1] as f32) * inv + (col.1 as f32) * cov)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                            data[idx + 2] = ((data[idx + 2] as f32) * inv + (col.2 as f32) * cov)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                            data[idx + 3] = 255;
                        }
                    }
                }
            }
        }

        cursor_x += adv + if is_faux && !ch.is_ascii() { faux_dx * 0.55 } else { 0.0 };
        prev = Some((f_ptr, gid));
    }
}

fn truncate_ellipsis_raw(fonts: &Fonts, role: FontRole, size: f32, text: &str, max_w: f32) -> String {
    if measure_text_raw(fonts, role, size, text) <= max_w {
        return text.to_string();
    }
    let mut cur = String::new();
    for ch in text.chars() {
        let mut next = cur.clone();
        next.push(ch);
        next.push('…');
        if measure_text_raw(fonts, role, size, &next) > max_w {
            break;
        }
        cur.push(ch);
    }
    if cur.is_empty() {
        "…".to_string()
    } else {
        cur.push('…');
        cur
    }
}

fn wrap_text_raw(
    fonts: &Fonts,
    role: FontRole,
    size: f32,
    text: &str,
    max_w: f32,
    max_lines: usize,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().filter(|&c| c != '\n' && c != '\r').collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let mut next = cur.clone();
        next.push(ch);
        if !cur.is_empty() && measure_text_raw(fonts, role, size, &next) > max_w {
            if let Some(sp) = cur.rfind(' ') {
                if sp > 0 && cur.len() - sp < 16 {
                    let tail = cur[sp + 1..].to_string();
                    let head = cur[..sp].trim_end().to_string();
                    lines.push(head);
                    if lines.len() >= max_lines {
                        if let Some(last) = lines.last_mut() {
                            *last = truncate_ellipsis_raw(fonts, role, size, &format!("{}…", last), max_w);
                        }
                        return lines;
                    }
                    cur = tail;
                    cur.push(ch);
                    i += 1;
                    continue;
                }
            }
            lines.push(cur);
            if lines.len() >= max_lines {
                if let Some(last) = lines.last_mut() {
                    if last.chars().count() > 2 {
                        last.pop();
                        last.push('…');
                    }
                }
                return lines;
            }
            cur = if ch == ' ' { String::new() } else { ch.to_string() };
        } else {
            cur = next;
        }
        i += 1;
    }
    if !cur.trim().is_empty() && lines.len() < max_lines {
        lines.push(cur.trim().to_string());
    }
    lines
}

fn fmt_ms(ms: i64) -> String {
    let s = (ms.max(0) / 1000) as i64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

static BATTERY_CACHE: Mutex<Option<(Instant, u8, bool)>> = Mutex::new(None);

fn read_battery() -> (u8, bool) {
    if let Ok(g) = BATTERY_CACHE.lock() {
        if let Some((ts, pct, chg)) = *g {
            if ts.elapsed().as_secs() < 30 {
                return (pct, chg);
            }
        }
    }
    let mut res = (44u8, false);
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            let dir = entry.path();
            let cap_path = dir.join("capacity");
            if Path::new(&cap_path).exists() {
                if let Ok(cap) = fs::read_to_string(&cap_path) {
                    if let Ok(pct) = cap.trim().parse::<u8>() {
                        let charging = fs::read_to_string(dir.join("status"))
                            .map(|s| s.trim().eq_ignore_ascii_case("charging"))
                            .unwrap_or(false);
                        res = (pct.min(100), charging);
                        break;
                    }
                }
            }
        }
    }
    if let Ok(mut g) = BATTERY_CACHE.lock() {
        *g = Some((Instant::now(), res.0, res.1));
    }
    res
}

// =========================================================================
// Minimalist Vector Icons
// =========================================================================

fn draw_icon_chevron_left(c: &mut Canvas, cx: f32, cy: f32, s: f32, col: Rgb) {
    let r = s * 0.28;
    c.stroke_polyline(
        &[(cx + r * 0.65, cy - r * 1.45), (cx - r * 0.75, cy), (cx + r * 0.65, cy + r * 1.45)],
        col,
        2.8,
    );
}

fn draw_icon_wifi(c: &mut Canvas, cx: f32, cy: f32, s: f32, connected: bool, th: Theme) {
    let col = if connected { th.ink } else { th.ink4 };
    let sw = (2.2 * c.s).max(1.2);
    let pcx = c.tx(cx);
    let pcy = c.ty(cy);
    let ps = c.ts(s);

    let draw_arc = |pm: &mut Pixmap, r: f32, clr: Rgb| {
        let mut pb = PathBuilder::new();
        pb.move_to(pcx - r * 0.72, pcy + ps * 0.24 - r * 0.68);
        pb.quad_to(pcx, pcy + ps * 0.24 - r * 1.25, pcx + r * 0.72, pcy + ps * 0.24 - r * 0.68);
        if let Some(path) = pb.finish() {
            let st = Stroke {
                width: sw,
                line_cap: LineCap::Round,
                ..Stroke::default()
            };
            pm.stroke_path(&path, &rgb_paint(clr), &st, Transform::identity(), None);
        }
    };
    draw_arc(c.pm, ps * 0.64, col);
    draw_arc(c.pm, ps * 0.41, col);
    draw_arc(c.pm, ps * 0.20, col);
    if connected {
        c.fill_circle(cx, cy + s * 0.30, 1.8, Some(col), None);
    } else {
        c.stroke_line(cx - s * 0.40, cy - s * 0.40, cx + s * 0.40, cy + s * 0.40, th.ink3, 2.2);
    }
}

fn draw_icon_battery(c: &mut Canvas, x: f32, y: f32, pct: u8, col: Rgb) {
    c.fill_round_rect(x, y, 29.0, 15.0, 3.5, None, Some((col, 2.2)));
    let fill_w = ((pct as f32 / 100.0) * 23.0).clamp(2.5, 23.0);
    c.fill_round_rect(x + 3.0, y + 3.0, fill_w, 9.0, 1.4, Some(col), None);
    c.fill_round_rect(x + 30.8, y + 4.3, 2.8, 6.4, 1.4, Some(col), None);
}

fn draw_icon_zen_expand(c: &mut Canvas, cx: f32, cy: f32, s: f32, col: Rgb) {
    let h = s * 0.42;
    let tip = s * 0.25;
    let sw = 2.4;
    c.stroke_polyline(&[(cx + h - tip, cy - h), (cx + h, cy - h), (cx + h, cy - h + tip)], col, sw);
    c.stroke_line(cx + h, cy - h, cx + s * 0.08, cy - s * 0.08, col, sw);
    c.stroke_polyline(&[(cx - h + tip, cy + h), (cx - h, cy + h), (cx - h, cy + h - tip)], col, sw);
    c.stroke_line(cx - h, cy + h, cx - s * 0.08, cy + s * 0.08, col, sw);
}

fn draw_icon_dots(c: &mut Canvas, cx: f32, cy: f32, col: Rgb) {
    c.fill_circle(cx - 7.0, cy, 2.3, Some(col), None);
    c.fill_circle(cx, cy, 2.3, Some(col), None);
    c.fill_circle(cx + 7.0, cy, 2.3, Some(col), None);
}

fn draw_icon_close(c: &mut Canvas, cx: f32, cy: f32, s: f32, col: Rgb) {
    let r = s * 0.34;
    c.stroke_line(cx - r, cy - r, cx + r, cy + r, col, 2.5);
    c.stroke_line(cx + r, cy - r, cx - r, cy + r, col, 2.5);
}

fn draw_icon_play(c: &mut Canvas, cx: f32, cy: f32, s: f32, col: Rgb) {
    let pcx = c.tx(cx);
    let pcy = c.ty(cy);
    let ps = c.ts(s);
    let w = ps * 0.36;
    let h = ps * 0.38;
    let ox = pcx + ps * 0.06;
    let mut pb = PathBuilder::new();
    pb.move_to(ox - w * 0.65, pcy - h);
    pb.line_to(ox + w * 0.95, pcy);
    pb.line_to(ox - w * 0.65, pcy + h);
    pb.close();
    if let Some(path) = pb.finish() {
        c.pm.fill_path(&path, &rgb_paint(col), FillRule::Winding, Transform::identity(), None);
        let st = Stroke {
            width: ps * 0.11,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        c.pm.stroke_path(&path, &rgb_paint(col), &st, Transform::identity(), None);
    }
}

fn draw_icon_pause(c: &mut Canvas, cx: f32, cy: f32, s: f32, col: Rgb) {
    let bw = s * 0.19;
    let bh = s * 0.64;
    let gap = s * 0.14;
    let r = bw * 0.38;
    c.fill_round_rect(cx - gap * 0.5 - bw, cy - bh * 0.5, bw, bh, r, Some(col), None);
    c.fill_round_rect(cx + gap * 0.5, cy - bh * 0.5, bw, bh, r, Some(col), None);
}

fn draw_icon_prev(c: &mut Canvas, cx: f32, cy: f32, s: f32, col: Rgb) {
    let bar_w = s * 0.12;
    let bar_h = s * 0.48;
    let left_x = cx - s * 0.34;
    c.fill_round_rect(left_x, cy - bar_h * 0.5, bar_w, bar_h, bar_w * 0.5, Some(col), None);

    let pcy = c.ty(cy);
    let ps = c.ts(s);
    let tri_h = ps * 0.22;
    let tri_w = ps * 0.26;
    for offset in [0.0, tri_w * 0.96] {
        let tip_x = c.tx(left_x + bar_w * 1.15) + offset;
        let mut pb = PathBuilder::new();
        pb.move_to(tip_x, pcy);
        pb.line_to(tip_x + tri_w, pcy - tri_h);
        pb.line_to(tip_x + tri_w, pcy + tri_h);
        pb.close();
        if let Some(path) = pb.finish() {
            c.pm.fill_path(&path, &rgb_paint(col), FillRule::Winding, Transform::identity(), None);
            let st = Stroke {
                width: ps * 0.06,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            c.pm.stroke_path(&path, &rgb_paint(col), &st, Transform::identity(), None);
        }
    }
}

fn draw_icon_next(c: &mut Canvas, cx: f32, cy: f32, s: f32, col: Rgb) {
    let bar_w = s * 0.12;
    let bar_h = s * 0.48;
    let right_x = cx + s * 0.34 - bar_w;
    c.fill_round_rect(right_x, cy - bar_h * 0.5, bar_w, bar_h, bar_w * 0.5, Some(col), None);

    let pcy = c.ty(cy);
    let ps = c.ts(s);
    let tri_h = ps * 0.22;
    let tri_w = ps * 0.26;
    for offset in [0.0, tri_w * 0.96] {
        let tip_x = c.tx(right_x - bar_w * 0.15) - offset;
        let mut pb = PathBuilder::new();
        pb.move_to(tip_x, pcy);
        pb.line_to(tip_x - tri_w, pcy - tri_h);
        pb.line_to(tip_x - tri_w, pcy + tri_h);
        pb.close();
        if let Some(path) = pb.finish() {
            c.pm.fill_path(&path, &rgb_paint(col), FillRule::Winding, Transform::identity(), None);
            let st = Stroke {
                width: ps * 0.06,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            c.pm.stroke_path(&path, &rgb_paint(col), &st, Transform::identity(), None);
        }
    }
}

fn draw_icon_contrast(c: &mut Canvas, cx: f32, cy: f32, s: f32, col: Rgb) {
    c.fill_circle(cx, cy, s * 0.38, None, Some((col, 2.2)));
    let pcx = c.tx(cx);
    let pcy = c.ty(cy);
    let r = c.ts(s * 0.38);
    let mut pb = PathBuilder::new();
    pb.move_to(pcx, pcy - r);
    for step in 0..=16 {
        let ang = -std::f32::consts::FRAC_PI_2 + (step as f32 / 16.0) * std::f32::consts::PI;
        pb.line_to(pcx + r * ang.cos(), pcy + r * ang.sin());
    }
    pb.close();
    if let Some(path) = pb.finish() {
        c.pm.fill_path(&path, &rgb_paint(col), FillRule::Winding, Transform::identity(), None);
    }
}

fn draw_icon_music_notes(c: &mut Canvas, cx: f32, cy: f32, s: f32, col: Rgb) {
    let r_head = s * 0.11;
    c.fill_circle(cx - s * 0.22, cy + s * 0.22, r_head, None, Some((col, 2.3)));
    c.fill_circle(cx + s * 0.22, cy + s * 0.14, r_head, None, Some((col, 2.3)));
    c.stroke_line(cx - s * 0.11, cy + s * 0.20, cx - s * 0.11, cy - s * 0.26, col, 2.3);
    c.stroke_line(cx + s * 0.33, cy + s * 0.12, cx + s * 0.33, cy - s * 0.34, col, 2.3);
    c.stroke_line(cx - s * 0.11, cy - s * 0.26, cx + s * 0.33, cy - s * 0.34, col, 2.7);
}

// =========================================================================
// Album Art Rendering (Scaled to Native Resolution)
// =========================================================================

struct CachedCover {
    cover_id: u64,
    src_size: u32,
    is_rgb: bool,
    dst_size: i32,
    radius_x10: i32,
    want_color: bool,
    rgba: Vec<u8>,
}

static COVER_CACHE: Mutex<Option<CachedCover>> = Mutex::new(None);

fn draw_cover_art(
    c: &mut Canvas,
    cover: Option<&CoverImage>,
    cover_id: u64,
    x: f32,
    y: f32,
    size: f32,
    radius: f32,
    th: Theme,
) {
    c.fill_round_rect(x, y, size, size, radius, Some(th.fill), None);

    if let Some(cov) = cover {
        let expected = if cov.is_rgb {
            (cov.size * cov.size * 3) as usize
        } else {
            (cov.size * cov.size) as usize
        };
        if cov.data.len() == expected && cov.size > 0 {
            let pw = c.pm.width() as i32;
            let ph = c.pm.height() as i32;
            let ix0 = c.tx(x).floor() as i32;
            let iy0 = c.ty(y).floor() as i32;
            let psize_f = c.ts(size);
            let pradius = c.ts(radius);
            let isize = psize_f.round().max(1.0) as i32;
            let radius_x10 = (pradius * 10.0).round() as i32;
            let want_color = th.mode == DisplayMode::Color;

            let mut cache_guard = COVER_CACHE.lock().unwrap();
            let hit = cache_guard.as_ref().map_or(false, |cc| {
                cover_id != 0
                    && cc.cover_id == cover_id
                    && cc.src_size == cov.size
                    && cc.is_rgb == cov.is_rgb
                    && cc.dst_size == isize
                    && cc.radius_x10 == radius_x10
                    && cc.want_color == want_color
            });

            if !hit {
                let mut rgba = vec![0u8; (isize * isize * 4) as usize];
                let src_n = cov.size as f32;
                let dst_n = psize_f.max(1.0);
                let s = cov.size as usize;

                for dy in 0..isize {
                    for dx in 0..isize {
                        let fx = dx as f32 + 0.5;
                        let fy = dy as f32 + 0.5;
                        let cx_dist = if fx < pradius {
                            pradius - fx
                        } else if fx > dst_n - pradius {
                            fx - (dst_n - pradius)
                        } else {
                            0.0
                        };
                        let cy_dist = if fy < pradius {
                            pradius - fy
                        } else if fy > dst_n - pradius {
                            fy - (dst_n - pradius)
                        } else {
                            0.0
                        };
                        if cx_dist > 0.0
                            && cy_dist > 0.0
                            && (cx_dist * cx_dist + cy_dist * cy_dist) > pradius * pradius
                        {
                            continue;
                        }

                        let sx = (fx / dst_n) * (src_n - 1.0);
                        let sy = (fy / dst_n) * (src_n - 1.0);
                        let sx0 = (sx.floor() as u32).min(cov.size - 1);
                        let sy0 = (sy.floor() as u32).min(cov.size - 1);
                        let sx1 = (sx0 + 1).min(cov.size - 1);
                        let sy1 = (sy0 + 1).min(cov.size - 1);
                        let tx = sx - sx0 as f32;
                        let ty = sy - sy0 as f32;

                        let (out_r, out_g, out_b) = if cov.is_rgb {
                            let i00 = ((sy0 as usize) * s + (sx0 as usize)) * 3;
                            let i10 = ((sy0 as usize) * s + (sx1 as usize)) * 3;
                            let i01 = ((sy1 as usize) * s + (sx0 as usize)) * 3;
                            let i11 = ((sy1 as usize) * s + (sx1 as usize)) * 3;
                            let sample_ch = |ch: usize| -> f32 {
                                let p00 = cov.data[i00 + ch] as f32;
                                let p10 = cov.data[i10 + ch] as f32;
                                let p01 = cov.data[i01 + ch] as f32;
                                let p11 = cov.data[i11 + ch] as f32;
                                (p00 * (1.0 - tx) + p10 * tx) * (1.0 - ty)
                                    + (p01 * (1.0 - tx) + p11 * tx) * ty
                            };
                            let r = sample_ch(0);
                            let g = sample_ch(1);
                            let b = sample_ch(2);
                            if want_color {
                                (
                                    r.round().clamp(0.0, 255.0) as u8,
                                    g.round().clamp(0.0, 255.0) as u8,
                                    b.round().clamp(0.0, 255.0) as u8,
                                )
                            } else {
                                let luma = (0.299 * r + 0.587 * g + 0.114 * b)
                                    .round()
                                    .clamp(0.0, 255.0) as u8;
                                (luma, luma, luma)
                            }
                        } else {
                            let p00 = cov.data[(sy0 as usize) * s + (sx0 as usize)] as f32;
                            let p10 = cov.data[(sy0 as usize) * s + (sx1 as usize)] as f32;
                            let p01 = cov.data[(sy1 as usize) * s + (sx0 as usize)] as f32;
                            let p11 = cov.data[(sy1 as usize) * s + (sx1 as usize)] as f32;
                            let g = ((p00 * (1.0 - tx) + p10 * tx) * (1.0 - ty)
                                + (p01 * (1.0 - tx) + p11 * tx) * ty)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                            (g, g, g)
                        };

                        let di = ((dy * isize + dx) * 4) as usize;
                        rgba[di] = out_r;
                        rgba[di + 1] = out_g;
                        rgba[di + 2] = out_b;
                        rgba[di + 3] = 255;
                    }
                }
                *cache_guard = Some(CachedCover {
                    cover_id,
                    src_size: cov.size,
                    is_rgb: cov.is_rgb,
                    dst_size: isize,
                    radius_x10,
                    want_color,
                    rgba,
                });
            }

            if let Some(ref cc) = *cache_guard {
                let data = c.pm.data_mut();
                for dy in 0..isize {
                    let py = iy0 + dy;
                    if py < 0 || py >= ph {
                        continue;
                    }
                    for dx in 0..isize {
                        let px = ix0 + dx;
                        if px < 0 || px >= pw {
                            continue;
                        }
                        let si = ((dy * isize + dx) * 4) as usize;
                        if cc.rgba[si + 3] == 0 {
                            continue;
                        }
                        let di = ((py * pw + px) * 4) as usize;
                        data[di..di + 4].copy_from_slice(&cc.rgba[si..si + 4]);
                    }
                }
            }
            drop(cache_guard);
            c.fill_round_rect(x, y, size, size, radius, None, Some((th.art_border, 1.5)));
            return;
        }
    }

    let is_color = th.mode == DisplayMode::Color;
    let card_bg = if is_color { Rgb(245, 230, 204) } else { Rgb(255, 255, 255) };
    c.fill_round_rect(x, y, size, size, radius, Some(card_bg), None);

    let cx = x + size * 0.47;
    let cy = y + size * 0.52;
    let disc_col = if is_color { Rgb(31, 27, 24) } else { Rgb(0, 0, 0) };
    let groove_col = if is_color { Rgb(120, 108, 92) } else { Rgb(160, 160, 160) };
    let label_col = if is_color {
        if th.accent == Rgb(0, 0, 0) { Rgb(200, 70, 30) } else { th.accent }
    } else {
        Rgb(255, 255, 255)
    };

    c.fill_circle(cx, cy, size * 0.315, Some(disc_col), None);
    for frac in [0.258f32, 0.205, 0.155] {
        c.fill_circle(cx, cy, size * frac, None, Some((groove_col, (size * 0.005).max(0.8))));
    }
    c.fill_circle(cx, cy, size * 0.112, Some(label_col), None);
    c.fill_circle(
        cx,
        cy,
        size * 0.075,
        None,
        Some((if is_color { Rgb(245, 230, 204) } else { Rgb(0, 0, 0) }, (size * 0.006).max(1.0))),
    );
    c.fill_circle(cx, cy, size * 0.025, Some(disc_col), None);
    c.fill_round_rect(x, y, size, size, radius, None, Some((th.art_border, 1.5)));
}

// =========================================================================
// Enlarged Borderless Top Meta Bar
// =========================================================================

fn draw_top_meta(
    c: &mut Canvas,
    fonts: &Fonts,
    ref_w: f32,
    landscape: bool,
    connected: bool,
    th: Theme,
    hits: &mut Vec<(HitRect, HitAction)>,
) {
    let pad_x = if landscape { 34.0 } else { 36.0 };
    let top_y = if landscape { 18.0 } else { 20.0 };

    let cy = top_y + 19.0;
    draw_icon_chevron_left(c, pad_x + 14.0, cy, 24.0, th.ink);
    c.draw_text(fonts, FontRole::Bold, 22.0, pad_x + 32.0, cy - 12.0, "阅读", th.ink);
    hits.push((
        HitRect {
            x: 0.0,
            y: 0.0,
            w: pad_x + 132.0,
            h: top_y + 54.0,
        },
        HitAction::Exit,
    ));

    let (pct, charging) = read_battery();
    let bat_txt = if charging {
        format!("{}%+", pct)
    } else {
        format!("{}%", pct)
    };
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        + 8 * 3600;
    let day_secs = secs % 86400;
    let clock_txt = format!("{:02}:{:02}", day_secs / 3600, (day_secs % 3600) / 60);

    let bat_txt_w = c.measure(fonts, FontRole::Bold, 19.5, &bat_txt);
    let clock_w = c.measure(fonts, FontRole::Bold, 20.0, &clock_txt);

    let mut rx = ref_w - pad_x - bat_txt_w;
    c.draw_text(fonts, FontRole::Bold, 19.5, rx, cy - 10.5, &bat_txt, th.ink);

    rx -= 8.0 + 34.0;
    draw_icon_battery(c, rx, cy - 7.5, pct, th.ink);

    rx -= 16.0 + clock_w;
    c.draw_text(fonts, FontRole::Bold, 20.0, rx, cy - 11.0, &clock_txt, th.ink);

    rx -= 16.0 + 24.0;
    draw_icon_wifi(c, rx + 12.0, cy, 23.0, connected, th);

    rx -= 16.0 + 5.5;
    let dot_col = if connected { th.accent } else { th.ink4 };
    c.fill_circle(rx, cy, 5.5, Some(dot_col), None);
    rx -= 5.5;

    let mode_lbl = th.mode.tag_label();
    let tag_w = (c.measure(fonts, FontRole::Bold, 15.5, mode_lbl) + 32.0).max(82.0);
    let tag_h = 38.0;
    let tag_x = rx - 16.0 - tag_w;
    let tag_y = cy - tag_h * 0.5;
    let (pill_bg, pill_fg) = if th.mode == DisplayMode::Color && th.accent != Rgb(0, 0, 0) {
        (mix_rgb(th.accent, th.fill, 0.13), th.accent)
    } else {
        (th.fill, th.ink)
    };
    c.fill_round_rect(tag_x, tag_y, tag_w, tag_h, 19.0, Some(pill_bg), None);
    c.draw_centered_text(fonts, FontRole::Bold, 15.5, tag_x, tag_y, tag_w, tag_h, mode_lbl, pill_fg);
    hits.push((
        HitRect {
            x: tag_x - 4.0,
            y: tag_y - 6.0,
            w: tag_w + 8.0,
            h: tag_h + 12.0,
        },
        HitAction::CycleDisplayMode,
    ));
}

// =========================================================================
// Progress Bar & Circular Transport
// =========================================================================

fn draw_progress_and_times(
    c: &mut Canvas,
    fonts: &Fonts,
    st: &MusicState,
    x: f32,
    y: f32,
    w: f32,
    th: Theme,
    hits: &mut Vec<(HitRect, HitAction)>,
) -> (u32, u32, u32, u32) {
    let track_y = y + 12.0;
    let track_h = 10.0;
    let pct = if st.dur_ms > 0 {
        ((st.pos_ms as f32) / (st.dur_ms as f32)).clamp(0.0, 1.0)
    } else {
        0.0
    };

    c.fill_round_rect(x, track_y, w, track_h, 5.0, Some(th.track), None);
    let fill_w = (w * pct).max(0.0);
    if fill_w > 1.0 {
        c.fill_round_rect(x, track_y, fill_w, track_h, 5.0, Some(th.accent), None);
    }
    let thumb_x = x + fill_w;
    c.fill_circle(thumb_x, track_y + track_h * 0.5, 13.0, Some(th.bg), None);
    c.fill_circle(thumb_x, track_y + track_h * 0.5, 9.8, Some(th.accent), None);

    let times_y = track_y + track_h + 14.0;
    let cur_str = fmt_ms(st.pos_ms);
    let rem_str = if st.dur_ms > 0 {
        format!("-{}", fmt_ms((st.dur_ms - st.pos_ms).max(0)))
    } else {
        "--:--".to_string()
    };
    c.draw_text(fonts, FontRole::Bold, 17.0, x, times_y, &cur_str, th.ink2);

    if st.has_session && !st.playing {
        let cur_w = c.measure(fonts, FontRole::Bold, 17.0, &cur_str);
        let pill_w = 62.0;
        let pill_h = 24.0;
        let px = x + cur_w + 10.0;
        let py = times_y - 2.0;
        c.fill_round_rect(px, py, pill_w, pill_h, 12.0, Some(th.accent), None);
        c.draw_centered_text(fonts, FontRole::Bold, 13.5, px, py, pill_w, pill_h, "已暂停", th.accent_fg);
    }

    let rem_w = c.measure(fonts, FontRole::Bold, 17.0, &rem_str);
    c.draw_text(fonts, FontRole::Bold, 17.0, x + w - rem_w, times_y, &rem_str, th.ink2);

    if st.dur_ms > 0 {
        hits.push((
            HitRect {
                x,
                y: y - 10.0,
                w,
                h: 54.0,
            },
            HitAction::SeekBar,
        ));
    }

    c.phys_rect(x - 16.0, y - 4.0, w + 32.0, 64.0)
}

fn draw_transport(
    c: &mut Canvas,
    cx: f32,
    cy: f32,
    gap: f32,
    skip_size: f32,
    play_size: f32,
    icon_skip_size: f32,
    icon_play_size: f32,
    playing: bool,
    th: Theme,
    hits: &mut Vec<(HitRect, HitAction)>,
) -> (u32, u32, u32, u32) {
    let offset = play_size * 0.5 + gap + skip_size * 0.5;
    let sr = skip_size * 0.5;
    let pr = play_size * 0.5;

    c.fill_circle(cx - offset, cy, sr, Some(th.fill), None);
    draw_icon_prev(c, cx - offset, cy, icon_skip_size, th.ink);
    hits.push((
        HitRect {
            x: cx - offset - sr - 6.0,
            y: cy - sr - 6.0,
            w: skip_size + 12.0,
            h: skip_size + 12.0,
        },
        HitAction::Prev,
    ));

    c.fill_circle(cx, cy, pr, Some(th.accent), None);
    if playing {
        draw_icon_pause(c, cx, cy, icon_play_size, th.accent_fg);
    } else {
        draw_icon_play(c, cx, cy, icon_play_size, th.accent_fg);
    }
    hits.push((
        HitRect {
            x: cx - pr - 6.0,
            y: cy - pr - 6.0,
            w: play_size + 12.0,
            h: play_size + 12.0,
        },
        HitAction::PlayPause,
    ));

    c.fill_circle(cx + offset, cy, sr, Some(th.fill), None);
    draw_icon_next(c, cx + offset, cy, icon_skip_size, th.ink);
    hits.push((
        HitRect {
            x: cx + offset - sr - 6.0,
            y: cy - sr - 6.0,
            w: skip_size + 12.0,
            h: skip_size + 12.0,
        },
        HitAction::Next,
    ));

    c.phys_rect(cx - pr - 6.0, cy - pr - 6.0, play_size + 12.0, play_size + 12.0)
}

fn draw_fn_btn(
    c: &mut Canvas,
    cx: f32,
    cy: f32,
    size: f32,
    r: f32,
    th: Theme,
    act: HitAction,
    hits: &mut Vec<(HitRect, HitAction)>,
) {
    let half = size * 0.5;
    c.fill_round_rect(cx - half, cy - half, size, size, r, Some(th.fill), None);
    hits.push((
        HitRect {
            x: cx - half - 4.0,
            y: cy - half - 4.0,
            w: size + 8.0,
            h: size + 8.0,
        },
        act,
    ));
}

// =========================================================================
// Strictly 3-Line Symmetric Lyrics Stage (with Custom Lyric Font)
// =========================================================================

struct LyricStyle {
    past_size: f32,
    now_size: f32,
    sub_size: f32,
    next_size: f32,
    gap: f32,
    pad_left: f32,
    sub_top_gap: f32,
}

fn draw_three_line_lyrics(
    c: &mut Canvas,
    fonts: &Fonts,
    st: &MusicState,
    ui: &UiState,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    style: LyricStyle,
    th: Theme,
    allow_jump_hits: bool,
    hits: &mut Vec<(HitRect, HitAction)>,
) {
    let custom_font = fonts.lyric_custom_font(&ui.lyric_font);
    let role_past = FontRole::Lyric(custom_font, false);
    let role_now = FontRole::Lyric(custom_font, true);
    let role_sub = FontRole::Lyric(custom_font, false);

    let text_w = (w - style.pad_left).max(120.0);

    let curr_weight: f32 = st
        .curr_line
        .chars()
        .map(|ch| if ch.is_ascii() { 0.55 } else { 1.0 })
        .sum();
    let now_size = if curr_weight > 34.0 {
        (style.now_size * 0.78).max(36.0)
    } else if curr_weight > 24.0 {
        (style.now_size * 0.88).max(42.0)
    } else {
        style.now_size
    };

    let past_is_placeholder = st.prev_line.trim().is_empty();
    let past_txt = if past_is_placeholder {
        "· · ·".to_string()
    } else {
        st.prev_line.clone()
    };
    let past_lines = c.wrap_text(fonts, role_past, style.past_size, &past_txt, text_w, 2);

    let now_lines = c.wrap_text(fonts, role_now, now_size, &st.curr_line, text_w, 3);
    let sub_lines = if ui.show_sub && !st.curr_trans.trim().is_empty() {
        c.wrap_text(fonts, role_sub, style.sub_size, &st.curr_trans, text_w, 3)
    } else {
        Vec::new()
    };

    let next_raw = st.next_lines.first().map(|s| s.as_str()).unwrap_or("");
    let next_is_placeholder = next_raw.trim().is_empty();
    let next_txt = if next_is_placeholder {
        "— 尾声 —".to_string()
    } else {
        next_raw.to_string()
    };
    let next_lines = c.wrap_text(fonts, role_past, style.next_size, &next_txt, text_w, 2);

    let past_lh = style.past_size * 1.34;
    let now_lh = now_size * 1.20;
    let sub_lh = style.sub_size * 1.38;
    let next_lh = style.next_size * 1.34;

    let past_h = (past_lines.len().max(1) as f32) * past_lh;
    let now_main_h = (now_lines.len().max(1) as f32) * now_lh;
    let sub_h = if sub_lines.is_empty() {
        0.0
    } else {
        style.sub_top_gap + (sub_lines.len() as f32) * sub_lh
    };
    let now_h = now_main_h + sub_h;
    let next_h = (next_lines.len().max(1) as f32) * next_lh;

    let mut gap = style.gap;
    let total_raw = past_h + now_h + next_h + gap * 2.0;
    if total_raw > h - 14.0 {
        let avail_gap = (h - 14.0 - (past_h + now_h + next_h)) * 0.5;
        gap = avail_gap.max(12.0);
    }

    let total_h = past_h + now_h + next_h + gap * 2.0;
    let start_y = y + ((h - total_h) * 0.5).max(0.0);

    // 1. Past slot
    let mut cy = start_y;
    for line in &past_lines {
        c.draw_text(fonts, role_past, style.past_size, x + style.pad_left, cy, line, th.ink4);
        cy += past_lh;
    }
    if allow_jump_hits && !past_is_placeholder && st.prev_time_ms.is_some() {
        hits.push((
            HitRect {
                x,
                y: start_y - 8.0,
                w,
                h: past_h + 16.0,
            },
            HitAction::JumpPrevLyric,
        ));
    }

    // 2. Now slot + 7px solid accent vertical bar
    let now_y = start_y + past_h + gap;
    c.fill_round_rect(x, now_y + 6.0, 7.0, (now_h - 12.0).max(24.0), 3.5, Some(th.accent), None);

    cy = now_y;
    for line in &now_lines {
        c.draw_text(fonts, role_now, now_size, x + style.pad_left, cy, line, th.ink);
        cy += now_lh;
    }
    if !sub_lines.is_empty() {
        cy += style.sub_top_gap;
        for sline in &sub_lines {
            c.draw_text(fonts, role_sub, style.sub_size, x + style.pad_left, cy, sline, th.ink2);
            cy += sub_lh;
        }
    }

    // 3. Next slot
    let next_y = now_y + now_h + gap;
    let next_col = if next_is_placeholder { th.ink4 } else { th.ink3 };
    cy = next_y;
    for line in &next_lines {
        c.draw_text(fonts, role_past, style.next_size, x + style.pad_left, cy, line, next_col);
        cy += next_lh;
    }
    if allow_jump_hits && !next_is_placeholder && st.next_time_ms.is_some() {
        hits.push((
            HitRect {
                x,
                y: next_y - 8.0,
                w,
                h: next_h + 16.0,
            },
            HitAction::JumpNextLyric,
        ));
    }
}

// =========================================================================
// View 1: Main Player (4 responsive layouts)
// =========================================================================

fn render_main_view(
    c: &mut Canvas,
    fonts: &Fonts,
    st: &MusicState,
    ui: &UiState,
    cover: Option<&CoverImage>,
    th: Theme,
    hits: &mut Vec<(HitRect, HitAction)>,
) -> (
    Option<(u32, u32, u32, u32)>,
    Option<(u32, u32, u32, u32)>,
    Option<(u32, u32, u32, u32)>,
) {
    let show_cover = !st.has_lyrics || ui.cover_only;
    let title_str = if st.title.trim().is_empty() {
        "暂无播放内容"
    } else {
        st.title.as_str()
    };
    let artist_str = if st.album.trim().is_empty() {
        st.artist.clone()
    } else if st.artist.trim().is_empty() {
        st.album.clone()
    } else {
        format!("{} · {}", st.artist, st.album)
    };
    let quiet_note = if st.has_lyrics {
        "轻触封面或 ··· 切回歌词".to_string()
    } else if !st.lyric_status.trim().is_empty() && st.lyric_status != "纯音乐 / 暂无同步歌词" {
        st.lyric_status.clone()
    } else {
        "纯音乐 · 沉浸聆听".to_string()
    };

    if !ui.landscape {
        // ---- Portrait (758 x 1024 logical) ----
        if !show_cover {
            let art_x = 36.0;
            let art_y = 76.0;
            let art_sz = 92.0;
            draw_cover_art(c, cover, st.cover_id, art_x, art_y, art_sz, 16.0, th);
            hits.push((
                HitRect {
                    x: art_x - 4.0,
                    y: art_y - 4.0,
                    w: art_sz + 8.0,
                    h: art_sz + 8.0,
                },
                HitAction::ToggleCover,
            ));

            let btn_sz = 56.0;
            let act_x_dots = 758.0 - 36.0 - btn_sz * 0.5;
            let act_x_zen = act_x_dots - btn_sz - 12.0;
            let act_cy = art_y + art_sz * 0.5;
            if st.has_lyrics {
                draw_fn_btn(c, act_x_zen, act_cy, btn_sz, 15.0, th, HitAction::EnterZen, hits);
                draw_icon_zen_expand(c, act_x_zen, act_cy, 24.0, th.ink);
            }
            draw_fn_btn(c, act_x_dots, act_cy, btn_sz, 15.0, th, HitAction::OpenSheet, hits);
            draw_icon_dots(c, act_x_dots, act_cy, th.ink);

            let info_x = art_x + art_sz + 18.0;
            let right_bound = if st.has_lyrics {
                act_x_zen - btn_sz * 0.5 - 14.0
            } else {
                act_x_dots - btn_sz * 0.5 - 14.0
            };
            let info_max_w = (right_bound - info_x).max(120.0);
            let t_clip = c.truncate_ellipsis(fonts, FontRole::Bold, 28.0, title_str, info_max_w);
            c.draw_text(fonts, FontRole::Bold, 28.0, info_x, art_y + 12.0, &t_clip, th.ink);
            let a_clip = c.truncate_ellipsis(fonts, FontRole::Bold, 18.0, &artist_str, info_max_w);
            c.draw_text(fonts, FontRole::Bold, 18.0, info_x, art_y + 50.0, &a_clip, th.ink3);

            let lyr_x = 32.0;
            let lyr_y = 180.0;
            let lyr_w = 758.0 - 64.0;
            let lyr_h = 592.0;
            draw_three_line_lyrics(
                c,
                fonts,
                st,
                ui,
                lyr_x,
                lyr_y,
                lyr_w,
                lyr_h,
                LyricStyle {
                    past_size: 34.0,
                    now_size: 60.0,
                    sub_size: 34.0,
                    next_size: 35.0,
                    gap: 34.0,
                    pad_left: 26.0,
                    sub_top_gap: 14.0,
                },
                th,
                true,
                hits,
            );

            let prog_rect = draw_progress_and_times(c, fonts, st, 40.0, 784.0, 758.0 - 80.0, th, hits);
            let play_rect = draw_transport(c, 379.0, 910.0, 48.0, 74.0, 94.0, 38.0, 46.0, st.playing, th, hits);

            (Some(c.phys_rect(lyr_x, lyr_y, lyr_w, lyr_h)), Some(prog_rect), Some(play_rect))
        } else {
            let art_sz = 432.0;
            let art_x = (758.0 - art_sz) * 0.5;
            let art_y = 96.0;
            draw_cover_art(c, cover, st.cover_id, art_x, art_y, art_sz, 22.0, th);
            if st.has_lyrics {
                hits.push((
                    HitRect {
                        x: art_x,
                        y: art_y,
                        w: art_sz,
                        h: art_sz,
                    },
                    HitAction::ToggleCover,
                ));
            }

            let info_y = art_y + art_sz + 24.0;
            let btn_sz = 56.0;
            let act_x_dots = art_x + art_sz - btn_sz * 0.5;
            let act_x_zen = act_x_dots - btn_sz - 12.0;
            let act_cy = info_y + 28.0;
            if st.has_lyrics {
                draw_fn_btn(c, act_x_zen, act_cy, btn_sz, 15.0, th, HitAction::EnterZen, hits);
                draw_icon_zen_expand(c, act_x_zen, act_cy, 24.0, th.ink);
            }
            draw_fn_btn(c, act_x_dots, act_cy, btn_sz, 15.0, th, HitAction::OpenSheet, hits);
            draw_icon_dots(c, act_x_dots, act_cy, th.ink);

            let info_max_w = if st.has_lyrics { art_sz - 134.0 } else { art_sz - 68.0 };
            let t_lines = c.wrap_text(fonts, FontRole::Bold, 36.0, title_str, info_max_w, 2);
            let mut ty = info_y;
            for l in &t_lines {
                c.draw_text(fonts, FontRole::Bold, 36.0, art_x, ty, l, th.ink);
                ty += 42.0;
            }
            let a_clip = c.truncate_ellipsis(fonts, FontRole::Bold, 22.0, &artist_str, art_sz);
            c.draw_text(fonts, FontRole::Bold, 22.0, art_x, ty + 4.0, &a_clip, th.ink3);
            c.draw_text(fonts, FontRole::Bold, 17.0, art_x, ty + 36.0, &quiet_note, th.accent);

            let prog_rect = draw_progress_and_times(c, fonts, st, 44.0, 784.0, 758.0 - 88.0, th, hits);
            let play_rect = draw_transport(c, 379.0, 910.0, 48.0, 74.0, 94.0, 38.0, 46.0, st.playing, th, hits);

            (None, Some(prog_rect), Some(play_rect))
        }
    } else {
        // ---- Landscape (1024 x 758 logical) ----
        if !show_cover {
            let left_pad = 34.0;
            let col_w = 330.0;
            let art_sz = 256.0;
            let art_x = left_pad + (col_w - art_sz) * 0.5;
            let art_y = 78.0;
            draw_cover_art(c, cover, st.cover_id, art_x, art_y, art_sz, 18.0, th);
            hits.push((
                HitRect {
                    x: art_x,
                    y: art_y,
                    w: art_sz,
                    h: art_sz,
                },
                HitAction::ToggleCover,
            ));

            let info_y = art_y + art_sz + 20.0;
            let btn_sz = 54.0;
            let act_x_dots = left_pad + col_w - btn_sz * 0.5;
            let act_x_zen = act_x_dots - btn_sz - 8.0;
            let act_cy = info_y + 27.0;
            if st.has_lyrics {
                draw_fn_btn(c, act_x_zen, act_cy, btn_sz, 14.0, th, HitAction::EnterZen, hits);
                draw_icon_zen_expand(c, act_x_zen, act_cy, 23.0, th.ink);
            }
            draw_fn_btn(c, act_x_dots, act_cy, btn_sz, 14.0, th, HitAction::OpenSheet, hits);
            draw_icon_dots(c, act_x_dots, act_cy, th.ink);

            let right_bound = if st.has_lyrics {
                act_x_zen - btn_sz * 0.5 - 10.0
            } else {
                act_x_dots - btn_sz * 0.5 - 10.0
            };
            let info_max_w = (right_bound - left_pad).max(110.0);
            let t_clip = c.truncate_ellipsis(fonts, FontRole::Bold, 30.0, title_str, info_max_w);
            c.draw_text(fonts, FontRole::Bold, 30.0, left_pad, info_y, &t_clip, th.ink);
            let a_clip = c.truncate_ellipsis(fonts, FontRole::Bold, 18.0, &artist_str, info_max_w);
            c.draw_text(fonts, FontRole::Bold, 18.0, left_pad, info_y + 38.0, &a_clip, th.ink3);

            let prog_rect = draw_progress_and_times(c, fonts, st, left_pad, 444.0, col_w, th, hits);
            let play_rect = draw_transport(
                c,
                left_pad + col_w * 0.5,
                576.0,
                24.0,
                72.0,
                90.0,
                35.0,
                42.0,
                st.playing,
                th,
                hits,
            );

            let lyr_x = left_pad + col_w + 38.0;
            let lyr_y = 66.0;
            let lyr_w = 1024.0 - lyr_x - 32.0;
            let lyr_h = 758.0 - 88.0;
            draw_three_line_lyrics(
                c,
                fonts,
                st,
                ui,
                lyr_x,
                lyr_y,
                lyr_w,
                lyr_h,
                LyricStyle {
                    past_size: 34.0,
                    now_size: 62.0,
                    sub_size: 35.0,
                    next_size: 35.0,
                    gap: 34.0,
                    pad_left: 26.0,
                    sub_top_gap: 14.0,
                },
                th,
                true,
                hits,
            );

            (Some(c.phys_rect(lyr_x, lyr_y, lyr_w, lyr_h)), Some(prog_rect), Some(play_rect))
        } else {
            let art_sz = 430.0;
            let art_x = 40.0;
            let art_y = (64.0 + 758.0 - art_sz) * 0.5 - 4.0;
            draw_cover_art(c, cover, st.cover_id, art_x, art_y, art_sz, 22.0, th);
            if st.has_lyrics {
                hits.push((
                    HitRect {
                        x: art_x,
                        y: art_y,
                        w: art_sz,
                        h: art_sz,
                    },
                    HitAction::ToggleCover,
                ));
            }

            let rx = 520.0;
            let rw = 1024.0 - rx - 44.0;
            let info_y = 186.0;

            let btn_sz = 56.0;
            let act_x_dots = rx + rw - btn_sz * 0.5;
            let act_x_zen = act_x_dots - btn_sz - 12.0;
            let act_cy = info_y + 28.0;
            if st.has_lyrics {
                draw_fn_btn(c, act_x_zen, act_cy, btn_sz, 15.0, th, HitAction::EnterZen, hits);
                draw_icon_zen_expand(c, act_x_zen, act_cy, 24.0, th.ink);
            }
            draw_fn_btn(c, act_x_dots, act_cy, btn_sz, 15.0, th, HitAction::OpenSheet, hits);
            draw_icon_dots(c, act_x_dots, act_cy, th.ink);

            let info_max_w = if st.has_lyrics { rw - 134.0 } else { rw - 68.0 };
            let t_lines = c.wrap_text(fonts, FontRole::Bold, 38.0, title_str, info_max_w, 2);
            let mut ty = info_y;
            for l in &t_lines {
                c.draw_text(fonts, FontRole::Bold, 38.0, rx, ty, l, th.ink);
                ty += 44.0;
            }
            let a_clip = c.truncate_ellipsis(fonts, FontRole::Bold, 22.0, &artist_str, rw);
            c.draw_text(fonts, FontRole::Bold, 22.0, rx, ty + 6.0, &a_clip, th.ink3);
            c.draw_text(fonts, FontRole::Bold, 17.0, rx, ty + 40.0, &quiet_note, th.accent);

            let prog_rect = draw_progress_and_times(c, fonts, st, rx, 398.0, rw, th, hits);
            let play_rect = draw_transport(c, rx + rw * 0.5, 530.0, 38.0, 72.0, 90.0, 35.0, 42.0, st.playing, th, hits);

            (None, Some(prog_rect), Some(play_rect))
        }
    }
}

// =========================================================================
// View 2: Zen Fullscreen Immersive Lyrics
// =========================================================================

fn render_zen_view(
    c: &mut Canvas,
    fonts: &Fonts,
    st: &MusicState,
    ui: &UiState,
    ref_w: f32,
    ref_h: f32,
    th: Theme,
    hits: &mut Vec<(HitRect, HitAction)>,
) -> (Option<(u32, u32, u32, u32)>, Option<(u32, u32, u32, u32)>) {

    let pad_x = if ui.landscape { 76.0 } else { 50.0 };
    let top_y = if ui.landscape { 28.0 } else { 30.0 };

    hits.push((HitRect { x: 0.0, y: 0.0, w: ref_w, h: ref_h }, HitAction::ToggleZenPill));

    let meta = if st.artist.trim().is_empty() {
        st.title.clone()
    } else {
        format!("{} · {}", st.title, st.artist)
    };
    let meta_clip = c.truncate_ellipsis(fonts, FontRole::Bold, 18.5, &meta, ref_w - pad_x * 2.0 - 240.0);
    c.draw_text(fonts, FontRole::Bold, 18.5, pad_x, top_y, &meta_clip, th.ink2);

    if st.has_session && !st.playing {
        let mw = c.measure(fonts, FontRole::Bold, 18.5, &meta_clip);
        let px = pad_x + mw + 12.0;
        let pill_w = 62.0;
        let pill_h = 24.0;
        c.fill_round_rect(px, top_y - 1.0, pill_w, pill_h, 12.0, Some(th.accent), None);
        c.draw_centered_text(fonts, FontRole::Bold, 13.5, px, top_y - 1.0, pill_w, pill_h, "已暂停", th.accent_fg);
    }

    let time_str = if st.dur_ms > 0 {
        format!("{} / {}", fmt_ms(st.pos_ms), fmt_ms(st.dur_ms))
    } else {
        fmt_ms(st.pos_ms)
    };
    let tw = c.measure(fonts, FontRole::Bold, 18.5, &time_str);
    c.draw_text(fonts, FontRole::Bold, 18.5, ref_w - pad_x - tw, top_y, &time_str, th.ink2);

    let lyr_y = 74.0;
    let lyr_h = ref_h - 134.0;
    let style = if ui.landscape {
        LyricStyle {
            past_size: 38.0,
            now_size: 70.0,
            sub_size: 40.0,
            next_size: 38.0,
            gap: 34.0,
            pad_left: 28.0,
            sub_top_gap: 16.0,
        }
    } else {
        LyricStyle {
            past_size: 36.0,
            now_size: 66.0,
            sub_size: 38.0,
            next_size: 36.0,
            gap: 38.0,
            pad_left: 28.0,
            sub_top_gap: 16.0,
        }
    };

    if !st.has_lyrics {
        let custom_font = fonts.lyric_custom_font(&ui.lyric_font);
        let status_txt = if st.curr_line.trim().is_empty() {
            "纯音乐 · 暂无同步歌词"
        } else {
            st.curr_line.as_str()
        };
        let msg_w = (ref_w - pad_x * 2.0 - 28.0).max(160.0);
        let role = FontRole::Lyric(custom_font, false);
        let msg_lines = c.wrap_text(fonts, role, 38.0, status_txt, msg_w, 2);
        let line_h = 52.0;
        let total_h = (msg_lines.len().max(1) as f32) * line_h;
        let mut cy = lyr_y + (lyr_h - total_h) * 0.5;
        for l in &msg_lines {
            let lw = c.measure(fonts, role, 38.0, l);
            c.draw_text(fonts, role, 38.0, (ref_w - lw) * 0.5, cy, l, th.ink3);
            cy += line_h;
        }
    } else {
        draw_three_line_lyrics(
            c,
            fonts,
            st,
            ui,
            pad_x,
            lyr_y,
            ref_w - pad_x * 2.0,
            lyr_h,
            style,
            th,
            true,
            hits,
        );
    }

    let bar_y = ref_h - 37.5;
    let bar_w = ref_w - pad_x * 2.0;
    let pct = if st.dur_ms > 0 {
        ((st.pos_ms as f32) / (st.dur_ms as f32)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    c.fill_round_rect(pad_x, bar_y, bar_w, 3.5, 1.75, Some(th.track), None);
    if pct > 0.0 {
        c.fill_round_rect(pad_x, bar_y, bar_w * pct, 3.5, 1.75, Some(th.accent), None);
    }

    if ui.zen_pill {
        let pill_w = 408.0;
        let pill_h = 74.0;
        let pill_x = (ref_w - pill_w) * 0.5;
        let pill_y = ref_h - 56.0 - pill_h;
        c.fill_round_rect(pill_x, pill_y, pill_w, pill_h, 37.0, Some(th.bg), Some((th.ink, 2.5)));
        hits.push((
            HitRect {
                x: pill_x,
                y: pill_y,
                w: pill_w,
                h: pill_h,
            },
            HitAction::Noop,
        ));

        let cy = pill_y + pill_h * 0.5;
        let mut bx = pill_x + 44.0;

        draw_icon_prev(c, bx, cy, 26.0, th.ink);
        hits.push((HitRect { x: bx - 26.0, y: pill_y, w: 52.0, h: pill_h }, HitAction::Prev));
        bx += 60.0;

        c.fill_circle(bx, cy, 27.0, Some(th.accent), None);
        if st.playing {
            draw_icon_pause(c, bx, cy, 26.0, th.accent_fg);
        } else {
            draw_icon_play(c, bx, cy, 26.0, th.accent_fg);
        }
        hits.push((HitRect { x: bx - 28.0, y: pill_y, w: 56.0, h: pill_h }, HitAction::PlayPause));
        bx += 60.0;

        draw_icon_next(c, bx, cy, 26.0, th.ink);
        hits.push((HitRect { x: bx - 26.0, y: pill_y, w: 52.0, h: pill_h }, HitAction::Next));

        let sep1_x = bx + 34.0;
        c.stroke_line(sep1_x, cy - 13.0, sep1_x, cy + 13.0, th.line, 2.0);
        bx = sep1_x + 34.0;

        draw_icon_contrast(c, bx, cy, 23.0, th.ink);
        hits.push((HitRect { x: bx - 26.0, y: pill_y, w: 52.0, h: pill_h }, HitAction::CycleDisplayMode));
        bx += 58.0;

        draw_icon_dots(c, bx, cy, th.ink);
        hits.push((HitRect { x: bx - 26.0, y: pill_y, w: 52.0, h: pill_h }, HitAction::OpenSheet));

        let sep2_x = bx + 34.0;
        c.stroke_line(sep2_x, cy - 13.0, sep2_x, cy + 13.0, th.line, 2.0);
        bx = sep2_x + 34.0;

        draw_icon_close(c, bx, cy, 23.0, th.ink);
        hits.push((HitRect { x: bx - 28.0, y: pill_y, w: 56.0, h: pill_h }, HitAction::ExitZen));
    }

    (
        Some(c.phys_rect(pad_x, lyr_y, ref_w - pad_x * 2.0, lyr_h)),
        Some(c.phys_rect(pad_x, bar_y - 2.0, bar_w, 8.0)),
    )
}

// =========================================================================
// View 3: Offline / Waiting for PC
// =========================================================================

fn render_offline_view(
    c: &mut Canvas,
    fonts: &Fonts,
    ui: &UiState,
    ref_w: f32,
    ref_h: f32,
    pc_addr: &str,
    th: Theme,
    hits: &mut Vec<(HitRect, HitAction)>,
) {
    let ip_txt = if pc_addr.trim().is_empty() {
        "自动搜索局域网电脑..."
    } else {
        pc_addr
    };

    if !ui.landscape {
        let cy = ref_h * 0.43;
        c.fill_circle(ref_w * 0.5, cy - 102.0, 54.0, Some(th.fill), None);
        draw_icon_music_notes(c, ref_w * 0.5, cy - 102.0, 42.0, th.ink);

        let h1 = "等待连接电脑";
        let h1_w = c.measure(fonts, FontRole::Bold, 32.0, h1);
        c.draw_text(fonts, FontRole::Bold, 32.0, (ref_w - h1_w) * 0.5, cy - 18.0, h1, th.ink);

        let p = "请在电脑端运行 InkLyrics PC";
        let p_w = c.measure(fonts, FontRole::Bold, 18.0, p);
        c.draw_text(fonts, FontRole::Bold, 18.0, (ref_w - p_w) * 0.5, cy + 30.0, p, th.ink2);

        let ip_w = c.measure(fonts, FontRole::Mono, 15.5, ip_txt);
        c.draw_text(fonts, FontRole::Mono, 15.5, (ref_w - ip_w) * 0.5, cy + 64.0, ip_txt, th.ink3);

        let bw = 180.0;
        let bh = 56.0;
        let bx = (ref_w - bw) * 0.5;
        let by = cy + 114.0;
        c.fill_round_rect(bx, by, bw, bh, 28.0, Some(th.accent), None);
        c.draw_centered_text(fonts, FontRole::Bold, 17.5, bx, by, bw, bh, "重新连接", th.accent_fg);
        hits.push((HitRect { x: bx, y: by, w: bw, h: bh }, HitAction::Reconnect));
    } else {
        let block_x = 176.0;
        let cy = ref_h * 0.5 - 12.0;
        c.fill_circle(block_x + 60.0, cy, 60.0, Some(th.fill), None);
        draw_icon_music_notes(c, block_x + 60.0, cy, 44.0, th.ink);

        let tx = block_x + 180.0;
        c.draw_text(fonts, FontRole::Bold, 32.0, tx, cy - 90.0, "等待连接电脑", th.ink);
        c.draw_text(fonts, FontRole::Bold, 18.0, tx, cy - 44.0, "请在电脑端运行 InkLyrics PC", th.ink2);
        c.draw_text(fonts, FontRole::Mono, 15.5, tx, cy - 8.0, ip_txt, th.ink3);

        let bw = 180.0;
        let bh = 56.0;
        let by = cy + 34.0;
        c.fill_round_rect(tx, by, bw, bh, 28.0, Some(th.accent), None);
        c.draw_centered_text(fonts, FontRole::Bold, 17.5, tx, by, bw, bh, "重新连接", th.accent_fg);
        hits.push((HitRect { x: tx, y: by, w: bw, h: bh }, HitAction::Reconnect));
    }
}

// =========================================================================
// Settings Drawer Sheet ("···" with Lyric Font Picker)
// =========================================================================

fn draw_seg_pills(
    c: &mut Canvas,
    fonts: &Fonts,
    right_x: f32,
    y: f32,
    items: &[(&str, bool, HitAction)],
    th: Theme,
    hits: &mut Vec<(HitRect, HitAction)>,
) {
    let pad = 3.0;
    let h = 42.0;
    let inner_h = 36.0;
    let widths: Vec<f32> = items
        .iter()
        .map(|(lbl, _, _)| (c.measure(fonts, FontRole::Bold, 15.0, lbl) + 30.0).max(58.0))
        .collect();
    let total_w: f32 = widths.iter().sum::<f32>() + pad * 2.0;
    let start_x = right_x - total_w;

    c.fill_round_rect(start_x, y, total_w, h, 21.0, Some(th.fill), None);

    let mut cx = start_x + pad;
    for (idx, &(lbl, is_on, act)) in items.iter().enumerate() {
        let bw = widths[idx];
        if is_on {
            c.fill_round_rect(cx, y + pad, bw, inner_h, 18.0, Some(th.accent), None);
        }
        c.draw_centered_text(
            fonts,
            FontRole::Bold,
            15.0,
            cx,
            y + pad,
            bw,
            inner_h,
            lbl,
            if is_on { th.accent_fg } else { th.ink2 },
        );
        hits.push((HitRect { x: cx, y: y - 4.0, w: bw, h: h + 8.0 }, act));
        cx += bw;
    }
}

fn render_sheet(
    c: &mut Canvas,
    fonts: &Fonts,
    st: &MusicState,
    ui: &UiState,
    ref_w: f32,
    ref_h: f32,
    connected: bool,
    pc_addr: &str,
    th: Theme,
    hits: &mut Vec<(HitRect, HitAction)>,
) {
    if th.mode == DisplayMode::Dark {
        c.fill_rect_alpha(0.0, 0.0, ref_w, ref_h, 255, 255, 255, 41);
    } else {
        c.fill_rect_alpha(0.0, 0.0, ref_w, ref_h, 0, 0, 0, 66);
    }
    hits.push((HitRect { x: 0.0, y: 0.0, w: ref_w, h: ref_h }, HitAction::CloseSheet));

    let card_w = if ui.landscape { 480.0 } else { ref_w - 44.0 };
    let row_h = if ui.landscape { 54.0 } else { 58.0 };
    let head_h = 64.0;
    let card_h = head_h + row_h * 8.0 + 12.0;
    let card_x = if ui.landscape { ref_w - 22.0 - card_w } else { 22.0 };
    let card_y = ref_h - 22.0 - card_h;

    c.fill_round_rect(card_x, card_y, card_w, card_h, 26.0, Some(th.bg), Some((th.ink, 2.5)));
    hits.push((
        HitRect {
            x: card_x,
            y: card_y,
            w: card_w,
            h: card_h,
        },
        HitAction::Noop,
    ));

    let px = card_x + 24.0;
    let rx = card_x + card_w - 24.0;

    c.draw_text(fonts, FontRole::Bold, 22.0, px, card_y + 18.0, "播放设置", th.ink);
    let close_sz = 46.0;
    let close_x = rx - close_sz;
    let close_y = card_y + 10.0;
    c.fill_round_rect(close_x, close_y, close_sz, close_sz, 14.0, Some(th.fill), None);
    draw_icon_close(c, close_x + close_sz * 0.5, close_y + close_sz * 0.5, 20.0, th.ink);
    hits.push((
        HitRect {
            x: close_x - 4.0,
            y: close_y - 4.0,
            w: close_sz + 8.0,
            h: close_sz + 8.0,
        },
        HitAction::CloseSheet,
    ));

    let mut ry = card_y + head_h;
    let lbl_sz = if ui.landscape { 16.0 } else { 17.0 };

    // Row 1: 歌词偏移
    c.stroke_line(px, ry, rx, ry, th.line, 1.0);
    c.draw_text(fonts, FontRole::Bold, lbl_sz, px, ry + (row_h - lbl_sz) * 0.5 - 1.0, "歌词偏移", th.ink);
    {
        let sw = 166.0;
        let sh = 42.0;
        let sx = rx - sw;
        let sy = ry + (row_h - sh) * 0.5;
        c.fill_round_rect(sx, sy, sw, sh, 21.0, Some(th.fill), None);
        c.fill_round_rect(sx + 3.0, sy + 3.0, 42.0, 36.0, 18.0, Some(th.bg), None);
        c.fill_round_rect(rx - 45.0, sy + 3.0, 42.0, 36.0, 18.0, Some(th.bg), None);
        c.draw_centered_text(fonts, FontRole::Bold, 19.0, sx + 3.0, sy + 3.0, 42.0, 36.0, "−", th.ink);
        let off_txt = format!("{:+.1}s", (st.offset_ms as f64) / 1000.0);
        c.draw_centered_text(fonts, FontRole::Bold, 15.5, sx + 45.0, sy + 3.0, 76.0, 36.0, &off_txt, th.ink);
        c.draw_centered_text(fonts, FontRole::Bold, 19.0, rx - 45.0, sy + 3.0, 42.0, 36.0, "+", th.ink);
        hits.push((HitRect { x: sx, y: sy - 4.0, w: 48.0, h: sh + 8.0 }, HitAction::OffsetMinus));
        hits.push((HitRect { x: rx - 48.0, y: sy - 4.0, w: 48.0, h: sh + 8.0 }, HitAction::OffsetPlus));
    }
    ry += row_h;

    // Row 2: 歌词字体
    c.stroke_line(px, ry, rx, ry, th.line, 1.0);
    c.draw_text(fonts, FontRole::Bold, lbl_sz, px, ry + (row_h - lbl_sz) * 0.5 - 1.0, "歌词字体", th.ink);
    {
        let font_lbl = fonts.lyric_font_label(&ui.lyric_font);
        let lbl_w = (c.measure(fonts, FontRole::Bold, 15.0, font_lbl) + 22.0).clamp(84.0, 134.0);
        let btn_w = 38.0;
        let sw = btn_w * 2.0 + lbl_w + 6.0;
        let sh = 42.0;
        let sx = rx - sw;
        let sy = ry + (row_h - sh) * 0.5;
        c.fill_round_rect(sx, sy, sw, sh, 21.0, Some(th.fill), None);
        c.fill_round_rect(sx + 3.0, sy + 3.0, btn_w, 36.0, 18.0, Some(th.bg), None);
        c.fill_round_rect(rx - 3.0 - btn_w, sy + 3.0, btn_w, 36.0, 18.0, Some(th.bg), None);
        c.draw_centered_text(fonts, FontRole::Bold, 18.0, sx + 3.0, sy + 3.0, btn_w, 36.0, "‹", th.ink);
        let clipped_lbl = c.truncate_ellipsis(fonts, FontRole::Bold, 14.5, font_lbl, lbl_w - 6.0);
        c.draw_centered_text(fonts, FontRole::Bold, 14.5, sx + 3.0 + btn_w, sy + 3.0, lbl_w, 36.0, &clipped_lbl, th.ink);
        c.draw_centered_text(fonts, FontRole::Bold, 18.0, rx - 3.0 - btn_w, sy + 3.0, btn_w, 36.0, "›", th.ink);
        hits.push((HitRect { x: sx, y: sy - 4.0, w: btn_w + 8.0, h: sh + 8.0 }, HitAction::PrevLyricFont));
        hits.push((HitRect { x: sx + btn_w, y: sy - 4.0, w: lbl_w + btn_w + 10.0, h: sh + 8.0 }, HitAction::NextLyricFont));
    }
    ry += row_h;

    // Row 3: 双语译文
    c.stroke_line(px, ry, rx, ry, th.line, 1.0);
    c.draw_text(fonts, FontRole::Bold, lbl_sz, px, ry + (row_h - lbl_sz) * 0.5 - 1.0, "双语译文", th.ink);
    draw_seg_pills(
        c,
        fonts,
        rx,
        ry + (row_h - 42.0) * 0.5,
        &[
            ("开", ui.show_sub, HitAction::SetShowSub(true)),
            ("关", !ui.show_sub, HitAction::SetShowSub(false)),
        ],
        th,
        hits,
    );
    ry += row_h;

    // Row 4: 显示方式
    c.stroke_line(px, ry, rx, ry, th.line, 1.0);
    c.draw_text(fonts, FontRole::Bold, lbl_sz, px, ry + (row_h - lbl_sz) * 0.5 - 1.0, "显示方式", th.ink);
    let show_cover = !st.has_lyrics || ui.cover_only;
    draw_seg_pills(
        c,
        fonts,
        rx,
        ry + (row_h - 42.0) * 0.5,
        &[
            ("歌词", !show_cover, HitAction::SetCoverOnly(false)),
            ("大封面", show_cover, HitAction::SetCoverOnly(true)),
        ],
        th,
        hits,
    );
    ry += row_h;

    // Row 5: 屏幕方向
    c.stroke_line(px, ry, rx, ry, th.line, 1.0);
    c.draw_text(fonts, FontRole::Bold, lbl_sz, px, ry + (row_h - lbl_sz) * 0.5 - 1.0, "屏幕方向", th.ink);
    draw_seg_pills(
        c,
        fonts,
        rx,
        ry + (row_h - 42.0) * 0.5,
        &[
            ("横屏", ui.orient_mode == OrientMode::Landscape, HitAction::SetOrientMode(OrientMode::Landscape)),
            ("竖屏", ui.orient_mode == OrientMode::Portrait, HitAction::SetOrientMode(OrientMode::Portrait)),
            ("自动", ui.orient_mode == OrientMode::Auto, HitAction::SetOrientMode(OrientMode::Auto)),
        ],
        th,
        hits,
    );
    ry += row_h;

    // Row 6: 墨水模式
    c.stroke_line(px, ry, rx, ry, th.line, 1.0);
    c.draw_text(fonts, FontRole::Bold, lbl_sz, px, ry + (row_h - lbl_sz) * 0.5 - 1.0, "墨水模式", th.ink);
    draw_seg_pills(
        c,
        fonts,
        rx,
        ry + (row_h - 42.0) * 0.5,
        &[
            ("彩墨", ui.display_mode == DisplayMode::Color, HitAction::SetDisplayMode(DisplayMode::Color)),
            ("黑白", ui.display_mode == DisplayMode::Bw, HitAction::SetDisplayMode(DisplayMode::Bw)),
            ("暗夜", ui.display_mode == DisplayMode::Dark, HitAction::SetDisplayMode(DisplayMode::Dark)),
        ],
        th,
        hits,
    );
    ry += row_h;

    // Row 7: 屏幕维护
    c.stroke_line(px, ry, rx, ry, th.line, 1.0);
    c.draw_text(fonts, FontRole::Bold, lbl_sz, px, ry + (row_h - lbl_sz) * 0.5 - 1.0, "屏幕维护", th.ink);
    {
        let bw = 128.0;
        let bh = 42.0;
        let bx = rx - bw;
        let by = ry + (row_h - bh) * 0.5;
        c.fill_round_rect(bx, by, bw, bh, 21.0, Some(th.fill), None);
        c.draw_centered_text(fonts, FontRole::Bold, 15.0, bx, by, bw, bh, "全刷去残影", th.ink);
        hits.push((HitRect { x: bx, y: by - 4.0, w: bw, h: bh + 8.0 }, HitAction::FullRefresh));
    }
    ry += row_h;

    // Row 9: PC 音乐服务
    c.stroke_line(px, ry, rx, ry, th.line, 1.0);
    c.draw_text(fonts, FontRole::Bold, lbl_sz, px, ry + 6.0, "PC 音乐服务", th.ink);
    let addr_disp = if pc_addr.is_empty() { "自动搜索" } else { pc_addr };
    let status_sub = if connected {
        format!("已连接 · {}", addr_disp)
    } else {
        format!("未连接 · {}", addr_disp)
    };
    let sub_clip = c.truncate_ellipsis(fonts, FontRole::Mono, 12.5, &status_sub, card_w - 176.0);
    c.draw_text(fonts, FontRole::Mono, 12.5, px, ry + 28.0, &sub_clip, th.ink3);
    {
        let bw = 112.0;
        let bh = 40.0;
        let bx = rx - bw;
        let by = ry + (row_h - bh) * 0.5;
        c.fill_round_rect(bx, by, bw, bh, 20.0, Some(th.fill), None);
        c.draw_centered_text(fonts, FontRole::Bold, 15.0, bx, by, bw, bh, "重新连接", th.ink);
        hits.push((HitRect { x: bx, y: by - 4.0, w: bw, h: bh + 8.0 }, HitAction::Reconnect));
    }
}

// =========================================================================
// Main Entry: render_screen
// =========================================================================

pub fn render_screen(
    fonts: &Fonts,
    st: &MusicState,
    ui: &UiState,
    cover: Option<&CoverImage>,
    connected: bool,
    pc_addr: &str,
    fb: &FbInfo,
) -> (Pixmap, ScreenLayout) {
    let eff_orient = match ui.orient_mode {
        OrientMode::Landscape => {
            if ui.screen_orient.is_landscape() {
                ui.screen_orient
            } else {
                ScreenOrient::LandscapeCw
            }
        }
        OrientMode::Portrait => {
            if !ui.screen_orient.is_landscape() {
                ui.screen_orient
            } else {
                ScreenOrient::PortraitUp
            }
        }
        OrientMode::Auto => ui.screen_orient,
    };
    let is_landscape = eff_orient.is_landscape();
    let mut ui_eff = ui.clone();
    ui_eff.landscape = is_landscape;
    ui_eff.screen_orient = eff_orient;

    let (render_w, render_h, rot_steps) = fb.render_target_size_orient(eff_orient);
    let ref_w = if is_landscape { REF_PORTRAIT_H } else { REF_PORTRAIT_W };
    let ref_h = if is_landscape { REF_PORTRAIT_W } else { REF_PORTRAIT_H };
    let scale = (render_w as f32 / ref_w).min(render_h as f32 / ref_h);
    let ox = ((render_w as f32) - ref_w * scale) * 0.5;
    let oy = ((render_h as f32) - ref_h * scale) * 0.5;

    let th = Theme::new(ui_eff.display_mode, &st.accent);
    let mut pm = Pixmap::new(render_w, render_h).unwrap();
    pm.fill(th.bg.to_tiny_color());

    let mut c = Canvas {
        pm: &mut pm,
        s: scale,
        ox,
        oy,
    };

    let mut hits = Vec::with_capacity(32);
    let effective_view = if !connected { ViewMode::Offline } else { ui_eff.view };

    if effective_view != ViewMode::Zen {
        draw_top_meta(&mut c, fonts, ref_w, is_landscape, connected, th, &mut hits);
    }

    let (lyrics_rect, progress_rect, play_btn_rect) = match effective_view {
        ViewMode::Main => render_main_view(&mut c, fonts, st, &ui_eff, cover, th, &mut hits),
        ViewMode::Zen => {
            let (lr, pr) = render_zen_view(&mut c, fonts, st, &ui_eff, ref_w, ref_h, th, &mut hits);
            (lr, pr, None)
        }
        ViewMode::Offline => {
            render_offline_view(&mut c, fonts, &ui_eff, ref_w, ref_h, pc_addr, th, &mut hits);
            (None, None, None)
        }
    };

    if ui_eff.sheet_open {
        render_sheet(&mut c, fonts, st, &ui_eff, ref_w, ref_h, connected, pc_addr, th, &mut hits);
    }

    if let Some(ref msg) = ui_eff.toast {
        if !msg.is_empty() {
            let tw = c.measure(fonts, FontRole::Bold, 14.5, msg) + 40.0;
            let th_box = 38.0;
            let tx = (ref_w - tw) * 0.5;
            let ty = 20.0;
            c.fill_round_rect(tx, ty, tw, th_box, 19.0, Some(th.ink), None);
            c.draw_centered_text(fonts, FontRole::Bold, 14.5, tx, ty, tw, th_box, msg, th.bg);
        }
    }

    let zen_time_rect = if effective_view == ViewMode::Zen {
        let pad_x = if is_landscape { 76.0 } else { 50.0 };
        Some(c.phys_rect(ref_w - pad_x - 180.0, 22.0, 186.0, 32.0))
    } else {
        None
    };

    let layout = ScreenLayout {
        hits,
        lyrics_rect,
        progress_rect,
        play_btn_rect,
        zen_time_rect,
        rot_steps,
        render_w,
        render_h,
        scale,
        ox,
        oy,
        ref_w,
        ref_h,
    };

    (pm, layout)
}

// =========================================================================
// Coordinate Transform & Multi-BPP Framebuffer Output
// =========================================================================

pub fn fb_to_logical(px: u32, py: u32, fb: &FbInfo, layout: &ScreenLayout) -> (u32, u32) {
    let (rx, ry) = match layout.rot_steps {
        0 => (px, py),
        1 => ((fb.height - 1).saturating_sub(py), px),
        2 => ((fb.width - 1).saturating_sub(px), (fb.height - 1).saturating_sub(py)),
        _ => (py, (fb.width - 1).saturating_sub(px)),
    };
    let rx = rx.min(layout.render_w - 1);
    let ry = ry.min(layout.render_h - 1);
    let lx = (((rx as f32) - layout.ox) / layout.scale)
        .round()
        .clamp(0.0, layout.ref_w - 1.0) as u32;
    let ly = (((ry as f32) - layout.oy) / layout.scale)
        .round()
        .clamp(0.0, layout.ref_h - 1.0) as u32;
    (lx, ly)
}

#[cfg(target_os = "linux")]
#[inline]
fn write_pixel_fb(dst: &mut [u8], src: &[u8], bpp: u32, is_bgra: bool) {
    match bpp {
        32 => {
            if is_bgra {
                dst[0] = src[2];
                dst[1] = src[1];
                dst[2] = src[0];
                dst[3] = src[3];
            } else {
                dst[..4].copy_from_slice(&src[..4]);
            }
        }
        16 => {
            let r = (src[0] as u16) >> 3;
            let g = (src[1] as u16) >> 2;
            let b = (src[2] as u16) >> 3;
            let rgb565 = (r << 11) | (g << 5) | b;
            let le = rgb565.to_le_bytes();
            dst[0] = le[0];
            dst[1] = le[1];
        }
        _ => {
            let luma = (0.299 * (src[0] as f32) + 0.587 * (src[1] as f32) + 0.114 * (src[2] as f32))
                .round()
                .clamp(0.0, 255.0) as u8;
            dst[0] = luma;
        }
    }
}

#[cfg(target_os = "linux")]
fn run_fbink(args: &[&str]) {
    if let Some(bin) = find_fbink_bin() {
        let _ = Command::new(bin).args(args).status();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum WaveMode {
    FullFlash,         // 全刷去残影（GC16 + -f + -w）
    Full,              // 常规全屏更新（GC16 + -w，无 -DORDERED）
    PartialLyric,      // 歌词区清晰灰阶局刷（GL16，全模式通用，无 -DORDERED）
    PartialLyricFlash, // 歌词区周期性局部闪刷清底（GC16 + -f + -w，不动封面）
    PartialColor,      // 彩墨控件局刷（GL16，进度条/播放键）
    PartialFast,       // 黑白/暗夜控件快刷（DU，仅用于进度条/播放键，不用于歌词）
}

#[cfg(target_os = "linux")]
pub fn write_framebuffer(pm: &Pixmap, fb: &FbInfo, rot_steps: u8, flash: bool) {
    let bytes_pp = (fb.bpp / 8).max(1) as usize;
    let mut full = vec![255u8; fb.stride_bytes * (fb.height as usize)];
    let src = pm.data();
    let w = fb.width as usize;
    let h = fb.height as usize;

    match rot_steps % 4 {
        0 => {
            for y in 0..h {
                let s_row = y * w * 4;
                let d_row = y * fb.stride_bytes;
                if fb.bpp == 32 && !fb.is_bgra {
                    full[d_row..d_row + w * 4].copy_from_slice(&src[s_row..s_row + w * 4]);
                } else {
                    for x in 0..w {
                        write_pixel_fb(&mut full[d_row + x * bytes_pp..], &src[s_row + x * 4..], fb.bpp, fb.is_bgra);
                    }
                }
            }
        }
        1 => {
            for ly in 0..w {
                let px = ly;
                for lx in 0..h {
                    let py = h - 1 - lx;
                    let s0 = (ly * h + lx) * 4;
                    let d0 = py * fb.stride_bytes + px * bytes_pp;
                    write_pixel_fb(&mut full[d0..], &src[s0..], fb.bpp, fb.is_bgra);
                }
            }
        }
        2 => {
            for ly in 0..h {
                let py = h - 1 - ly;
                for lx in 0..w {
                    let px = w - 1 - lx;
                    let s0 = (ly * w + lx) * 4;
                    let d0 = py * fb.stride_bytes + px * bytes_pp;
                    write_pixel_fb(&mut full[d0..], &src[s0..], fb.bpp, fb.is_bgra);
                }
            }
        }
        _ => {
            for ly in 0..w {
                let px = w - 1 - ly;
                for lx in 0..h {
                    let py = lx;
                    let s0 = (ly * h + lx) * 4;
                    let d0 = py * fb.stride_bytes + px * bytes_pp;
                    write_pixel_fb(&mut full[d0..], &src[s0..], fb.bpp, fb.is_bgra);
                }
            }
        }
    }

    let _guard = FB_LOCK.lock().unwrap();
    if let Ok(mut f) = OpenOptions::new().read(true).write(true).open(FB_PATH) {
        let _ = f.seek(SeekFrom::Start(0));
        let _ = f.write_all(&full);
    }

    if flash {
        run_fbink(&["-q", "-w", "-s", "-W", "GC16", "-f"]);
    } else {
        run_fbink(&["-q", "-w", "-s", "-W", "GC16"]);
    }
}

#[cfg(not(target_os = "linux"))]
pub fn write_framebuffer(_pm: &Pixmap, _fb: &FbInfo, _rot_steps: u8, _flash: bool) {}

#[cfg(target_os = "linux")]
pub fn write_framebuffer_rects(
    pm: &Pixmap,
    fb: &FbInfo,
    rot_steps: u8,
    rects: &[(u32, u32, u32, u32, WaveMode)],
) {
    if rects.is_empty() {
        return;
    }
    let bytes_pp = (fb.bpp / 8).max(1) as usize;
    let stride_bytes = fb.stride_bytes as u64;
    let src = pm.data();
    let rot = rot_steps % 4;
    let lw = if rot % 2 == 0 { fb.width } else { fb.height };
    let lh = if rot % 2 == 0 { fb.height } else { fb.width };

    let mut phys_cmds: Vec<(u32, u32, u32, u32, WaveMode)> = Vec::with_capacity(rects.len());
    let _guard = FB_LOCK.lock().unwrap();

    if let Ok(mut f) = OpenOptions::new().read(true).write(true).open(FB_PATH) {
        for &(top, left, width, height, wave) in rects {
            let top = top.min(lh - 1);
            let left = left.min(lw - 1);
            let width = width.min(lw - left);
            let height = height.min(lh - top);
            if width == 0 || height == 0 {
                continue;
            }
            let (p_top, p_left, p_width, p_height) = match rot {
                0 => (top, left, width, height),
                1 => (fb.height - (left + width), top, height, width),
                2 => (fb.height - (top + height), fb.width - (left + width), width, height),
                _ => (left, fb.width - (top + height), height, width),
            };

            let row_bytes = (p_width as usize) * bytes_pp;
            let mut row_buf = vec![0u8; row_bytes];
            for py in p_top..(p_top + p_height) {
                for i in 0..(p_width as usize) {
                    let px = p_left + (i as u32);
                    let (lx, ly) = match rot {
                        0 => (px as usize, py as usize),
                        1 => ((fb.height - 1 - py) as usize, px as usize),
                        2 => ((fb.width - 1 - px) as usize, (fb.height - 1 - py) as usize),
                        _ => (py as usize, (fb.width - 1 - px) as usize),
                    };
                    let s0 = (ly * (lw as usize) + lx) * 4;
                    write_pixel_fb(&mut row_buf[i * bytes_pp..], &src[s0..], fb.bpp, fb.is_bgra);
                }
                let off = (py as u64) * stride_bytes + (p_left as u64) * (bytes_pp as u64);
                let _ = f.seek(SeekFrom::Start(off));
                let _ = f.write_all(&row_buf);
            }
            phys_cmds.push((p_top, p_left, p_width, p_height, wave));
        }
    }

    // 统一提交局刷指令：全局去掉 -DORDERED 网点；末尾或闪刷区域带 -w 防止下一帧并发覆写 /dev/fb0
    let last_idx = phys_cmds.len().saturating_sub(1);
    for (idx, (p_top, p_left, p_width, p_height, wave)) in phys_cmds.into_iter().enumerate() {
        let s_arg = format!("-stop={},left={},width={},height={}", p_top, p_left, p_width, p_height);
        let wait_here =
            idx == last_idx || matches!(wave, WaveMode::FullFlash | WaveMode::PartialLyricFlash);
        match (wave, wait_here) {
            (WaveMode::FullFlash | WaveMode::PartialLyricFlash, _) => {
                run_fbink(&["-q", "-w", &s_arg, "-W", "GC16", "-f"]);
            }
            (WaveMode::Full, true) => run_fbink(&["-q", "-w", &s_arg, "-W", "GC16"]),
            (WaveMode::Full, false) => run_fbink(&["-q", &s_arg, "-W", "GC16"]),
            (WaveMode::PartialLyric | WaveMode::PartialColor, true) => {
                run_fbink(&["-q", "-w", &s_arg, "-W", "GL16"]);
            }
            (WaveMode::PartialLyric | WaveMode::PartialColor, false) => {
                run_fbink(&["-q", &s_arg, "-W", "GL16"]);
            }
            (WaveMode::PartialFast, true) => run_fbink(&["-q", "-w", &s_arg, "-W", "DU"]),
            (WaveMode::PartialFast, false) => run_fbink(&["-q", &s_arg, "-W", "DU"]),
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn write_framebuffer_rects(
    _pm: &Pixmap,
    _fb: &FbInfo,
    _rot_steps: u8,
    _rects: &[(u32, u32, u32, u32, WaveMode)],
) {
}
