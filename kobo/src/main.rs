#[cfg(target_os = "linux")]
mod input;
mod net;
mod render;

#[cfg(target_os = "linux")]
use input::{has_gsensor, run_event_loop, InputMsg, TouchCalib};
#[cfg(target_os = "linux")]
use net::{
    build_agent, discover_pc, fetch_cover, fetch_state, read_config, save_config, send_cmd,
    send_seek, wait_state, MusicConfig,
};
use net::{CoverImage, MusicState};
#[cfg(target_os = "linux")]
use render::{
    fb_to_logical, write_framebuffer, write_framebuffer_rects, HitAction, ScreenLayout, WaveMode,
};
use render::{
    render_screen, DisplayMode, FbInfo, Fonts, OrientMode, ScreenOrient, UiState, ViewMode,
};
#[cfg(target_os = "linux")]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Condvar, Mutex,
};
#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

fn sample_color_cover_410() -> CoverImage {
    let size = 410u32;
    let mut data = vec![0u8; (size * size * 3) as usize];
    let c = (size as f32) * 0.5;
    for r in 0..size {
        for col in 0..size {
            let dx = col as f32 - c;
            let dy = r as f32 - c;
            let dist = (dx * dx + dy * dy).sqrt();
            let (cr, cg, cb) = if dist < 10.0 {
                (31, 27, 24)
            } else if dist < 44.0 {
                (200, 70, 30) // #C8461E center label
            } else if dist < 138.0 {
                let ring = ((dist * 1.1) as i32) % 14;
                if ring < 2 { (72, 62, 54) } else { (31, 27, 24) }
            } else if r > 280 {
                if r > 316 && r < 332 {
                    (227, 155, 36)
                } else {
                    (200, 70, 30)
                }
            } else {
                (245, 230, 204)
            };
            let idx = ((r * size + col) * 3) as usize;
            data[idx] = cr;
            data[idx + 1] = cg;
            data[idx + 2] = cb;
        }
    }
    CoverImage {
        size,
        is_rgb: true,
        data,
    }
}

fn dump_ui_screens(out_dir: &str) {
    let _ = std::fs::create_dir_all(out_dir);
    let fonts = Fonts::load().expect("Font load error");
    let cov = sample_color_cover_410();

    let st_sunny = MusicState {
        seq: 10,
        track_seq: 2,
        lyric_seq: 8,
        has_session: true,
        has_lyrics: true,
        title: "晴天".to_string(),
        artist: "周杰伦".to_string(),
        album: "叶惠美".to_string(),
        playing: true,
        pos_ms: 84_000,
        dur_ms: 269_000,
        offset_ms: 500,
        cover_id: 1,
        accent: "#C8461E".to_string(),
        prev_line: "故事的小黄花 从出生那年就飘着".to_string(),
        prev_time_ms: Some(74_000),
        curr_line: "童年的荡秋千 随记忆一直晃到现在".to_string(),
        curr_trans: "Childhood swings swayed in memory until now".to_string(),
        next_lines: vec!["Re So So Si Do Si La So La Si Si Si Si La Si La So".to_string()],
        next_time_ms: Some(92_000),
        lyric_status: "网易云歌词 (46 句)".to_string(),
    };

    let st_nocturne = MusicState {
        seq: 12,
        track_seq: 3,
        lyric_seq: 10,
        has_session: true,
        has_lyrics: true,
        title: "夜曲".to_string(),
        artist: "周杰伦".to_string(),
        album: "十一月的萧邦".to_string(),
        playing: true,
        pos_ms: 68_000,
        dur_ms: 226_000,
        offset_ms: 0,
        cover_id: 2,
        accent: "#1B49A8".to_string(),
        prev_line: "I'm wide awake, I'm wide awake".to_string(),
        prev_time_ms: Some(58_000),
        curr_line: "Falling from cloud nine, crashing from the high".to_string(),
        curr_trans: "从九霄云外坠落，自高空重重跌下".to_string(),
        next_lines: vec!["I'm letting go tonight, yeah I'm falling from cloud nine".to_string()],
        next_time_ms: Some(76_000),
        lyric_status: "网易云歌词 (38 句)".to_string(),
    };

    let st_cover = MusicState {
        seq: 15,
        track_seq: 4,
        lyric_seq: 11,
        has_session: true,
        has_lyrics: false,
        title: "River Flows in You".to_string(),
        artist: "Yiruma".to_string(),
        album: "First Love".to_string(),
        playing: false,
        pos_ms: 62_000,
        dur_ms: 188_000,
        offset_ms: 0,
        cover_id: 0,
        accent: "#0D6E63".to_string(),
        prev_line: String::new(),
        prev_time_ms: None,
        curr_line: "纯音乐 / 暂无同步歌词".to_string(),
        curr_trans: String::new(),
        next_lines: Vec::new(),
        next_time_ms: None,
        lyric_status: "纯音乐 / 暂无同步歌词".to_string(),
    };

    let fb_clara = FbInfo::default();
    let fb_libra = FbInfo {
        width: 1264,
        height: 1680,
        stride_bytes: 1264 * 4,
        bpp: 32,
        is_bgra: true,
    };

    let custom_font_id = fonts
        .lyric_fonts
        .iter()
        .find(|f| f.id != "default")
        .map(|f| f.id.clone())
        .unwrap_or_else(|| "default".to_string());

    let cases: [(&str, &MusicState, UiState, Option<&CoverImage>, bool, FbInfo); 11] = [
        (
            "1_color_landscape_sunny.png",
            &st_sunny,
            UiState::default(),
            Some(&cov),
            true,
            fb_clara,
        ),
        (
            "2_color_portrait_nocturne.png",
            &st_nocturne,
            UiState {
                orient_mode: OrientMode::Portrait,
                screen_orient: ScreenOrient::PortraitUp,
                landscape: false,
                ..UiState::default()
            },
            None,
            true,
            fb_clara,
        ),
        (
            "3_bw_landscape_sunny.png",
            &st_sunny,
            UiState {
                display_mode: DisplayMode::Bw,
                ..UiState::default()
            },
            Some(&cov),
            true,
            fb_clara,
        ),
        (
            "4_zen_color_portrait_pill.png",
            &st_sunny,
            UiState {
                view: ViewMode::Zen,
                orient_mode: OrientMode::Portrait,
                screen_orient: ScreenOrient::PortraitUp,
                landscape: false,
                zen_pill: true,
                ..UiState::default()
            },
            Some(&cov),
            true,
            fb_clara,
        ),
        (
            "5_cover_color_landscape.png",
            &st_cover,
            UiState::default(),
            None,
            true,
            fb_clara,
        ),
        (
            "6_cover_color_portrait.png",
            &st_cover,
            UiState {
                orient_mode: OrientMode::Portrait,
                screen_orient: ScreenOrient::PortraitUp,
                landscape: false,
                ..UiState::default()
            },
            Some(&cov),
            true,
            fb_clara,
        ),
        (
            "7_sheet_color_landscape.png",
            &st_sunny,
            UiState {
                sheet_open: true,
                lyric_font: custom_font_id.clone(),
                ..UiState::default()
            },
            Some(&cov),
            true,
            fb_clara,
        ),
        (
            "8_offline_color_landscape.png",
            &MusicState::default(),
            UiState::default(),
            None,
            false,
            fb_clara,
        ),
        (
            "9_libra_1264x1680_landscape_customfont.png",
            &st_sunny,
            UiState {
                lyric_font: custom_font_id,
                ..UiState::default()
            },
            Some(&cov),
            true,
            fb_libra,
        ),
        (
            "10_libra_1264x1680_portrait.png",
            &st_sunny,
            UiState {
                orient_mode: OrientMode::Portrait,
                screen_orient: ScreenOrient::PortraitUp,
                landscape: false,
                ..UiState::default()
            },
            Some(&cov),
            true,
            fb_libra,
        ),
        (
            "11_sheet_color_portrait.png",
            &st_sunny,
            UiState {
                orient_mode: OrientMode::Auto,
                screen_orient: ScreenOrient::PortraitUp,
                landscape: false,
                sheet_open: true,
                ..UiState::default()
            },
            Some(&cov),
            true,
            fb_clara,
        ),
    ];

    for (name, st, ui, c, conn, fb) in cases {
        let (pm, _) = render_screen(&fonts, st, &ui, c, conn, "192.168.1.104:18923", &fb);
        let path = format!("{}/{}", out_dir, name);
        let _ = pm.save_png(&path);
    }
    println!(
        "Dumped 11 UI PNGs (fonts loaded: {}) to {}",
        fonts.lyric_fonts.len(),
        out_dir
    );
}

#[cfg(target_os = "linux")]
#[derive(Default, Clone, Copy)]
struct DirtyFlags {
    full: bool,
    flash: bool,
    lyrics: bool,
    progress: bool,
    play_btn: bool,
}

#[cfg(target_os = "linux")]
impl DirtyFlags {
    fn full(flash: bool) -> Self {
        Self { full: true, flash, ..Self::default() }
    }
    fn any(&self) -> bool {
        self.full || self.lyrics || self.progress || self.play_btn
    }
    fn merge(&mut self, other: Self) {
        self.full |= other.full;
        self.flash |= other.flash;
        self.lyrics |= other.lyrics;
        self.progress |= other.progress;
        self.play_btn |= other.play_btn;
    }
}

#[cfg(target_os = "linux")]
fn request_render(sig: &Arc<(Mutex<DirtyFlags>, Condvar)>, flags: DirtyFlags) {
    let (lock, cv) = &**sig;
    let mut g = lock.lock().unwrap();
    g.merge(flags);
    cv.notify_one();
}

#[cfg(target_os = "linux")]
struct AppCtx {
    st: MusicState,
    ui: UiState,
    fb: FbInfo,
    cover: Option<Arc<CoverImage>>,
    connected: bool,
    pc_addr: String,
    touch_swap: Option<bool>,
    touch_flip_x: Option<bool>,
    touch_flip_y: Option<bool>,
    layout: Option<ScreenLayout>,
    last_sync_instant: Instant,
    toast_until: Option<Instant>,
    optimistic_playing: Option<(bool, Instant)>,
    settled_flash_track: u64,
}

#[cfg(target_os = "linux")]
impl AppCtx {
    fn save_prefs(&self) {
        save_config(&MusicConfig {
            pc_addr: self.pc_addr.clone(),
            display_mode: self.ui.display_mode.as_str().to_string(),
            dark: self.ui.display_mode == DisplayMode::Dark,
            landscape: self.ui.landscape,
            orient_mode: self.ui.orient_mode.as_str().to_string(),
            show_sub: self.ui.show_sub,
            cover_only: self.ui.cover_only,
            lyric_font: self.ui.lyric_font.clone(),
            touch_swap: self.touch_swap,
            touch_flip_x: self.touch_flip_x,
            touch_flip_y: self.touch_flip_y,
        });
    }

    fn set_toast(&mut self, msg: &str) {
        self.ui.toast = Some(msg.to_string());
        self.toast_until = Some(Instant::now() + Duration::from_millis(1600));
    }

    /// 歌曲封面与歌词均就绪后返回 true（每首曲目仅触发一次全刷去残影）
    fn try_mark_track_settled_flash(&mut self) -> bool {
        if !self.connected || !self.st.has_session || self.ui.sheet_open || self.ui.toast.is_some() {
            return false;
        }
        if self.settled_flash_track == self.st.track_seq {
            return false;
        }
        let lyrics_settled = self.st.lyric_status != "正在匹配歌词...";
        let cover_settled =
            self.ui.view == ViewMode::Zen || self.st.cover_id == 0 || self.cover.is_some();
        if lyrics_settled && cover_settled {
            self.settled_flash_track = self.st.track_seq;
            true
        } else {
            false
        }
    }
}

#[cfg(target_os = "linux")]
fn run_device_app(fonts: Arc<Fonts>) {
    let fb = FbInfo::detect();
    let mut cfg = read_config();
    if cfg.pc_addr.trim().is_empty() {
        if let Some(found) = discover_pc() {
            cfg.pc_addr = found;
            save_config(&cfg);
        }
    }

    let mode = if cfg.dark && cfg.display_mode == "color" {
        DisplayMode::Dark
    } else {
        DisplayMode::from_str(&cfg.display_mode)
    };

    let orient_mode = OrientMode::from_config(&cfg.orient_mode, cfg.landscape);
    let init_landscape = match orient_mode {
        OrientMode::Landscape => true,
        OrientMode::Portrait => false,
        OrientMode::Auto => cfg.landscape,
    };
    let screen_orient = if init_landscape {
        ScreenOrient::LandscapeCw
    } else {
        ScreenOrient::PortraitUp
    };
    let gsensor_ok = has_gsensor();

    let ui_init = UiState {
        view: ViewMode::Main,
        cover_only: cfg.cover_only,
        show_sub: cfg.show_sub,
        display_mode: mode,
        landscape: init_landscape,
        orient_mode,
        screen_orient,
        zen_pill: false,
        sheet_open: false,
        lyric_font: cfg.lyric_font.clone(),
        toast: None,
    };

    let calib = TouchCalib {
        fb_w: fb.width,
        fb_h: fb.height,
        swap: cfg.touch_swap,
        flip_x: cfg.touch_flip_x,
        flip_y: cfg.touch_flip_y,
    };

    let ctx = Arc::new(Mutex::new(AppCtx {
        st: MusicState::default(),
        ui: ui_init,
        fb,
        cover: None,
        connected: false,
        pc_addr: cfg.pc_addr.clone(),
        touch_swap: cfg.touch_swap,
        touch_flip_x: cfg.touch_flip_x,
        touch_flip_y: cfg.touch_flip_y,
        layout: None,
        last_sync_instant: Instant::now(),
        toast_until: None,
        optimistic_playing: None,
        settled_flash_track: 0,
    }));

    let stop = Arc::new(AtomicBool::new(false));
    let reconnect_req = Arc::new(AtomicBool::new(false));
    let render_signal = Arc::new((Mutex::new(DirtyFlags::full(true)), Condvar::new()));

    // 0. 独立渲染与刷屏线程（全程在 ctx 锁外绘图和调 fbink）
    {
        let stop_r = stop.clone();
        let sig_r = render_signal.clone();
        let fonts_r = fonts.clone();
        let ctx_r = ctx.clone();

        std::thread::spawn(move || {
            let (lock, cv) = &*sig_r;
            let mut lyric_partial_count: u32 = 0;
            loop {
                let flags = {
                    let mut fg = lock.lock().unwrap();
                    while !fg.any() && !stop_r.load(Ordering::Relaxed) {
                        fg = cv.wait(fg).unwrap();
                    }
                    if stop_r.load(Ordering::Relaxed) {
                        break;
                    }
                    std::mem::take(&mut *fg)
                };

                // 微秒级拿一份状态快照，立刻释放 ctx 锁
                let (st, ui, cover, connected, pc_addr, fb) = {
                    let g = ctx_r.lock().unwrap();
                    (
                        g.st.clone(),
                        g.ui.clone(),
                        g.cover.clone(),
                        g.connected,
                        g.pc_addr.clone(),
                        g.fb,
                    )
                };

                let (pm, layout) = render_screen(
                    &fonts_r,
                    &st,
                    &ui,
                    cover.as_deref(),
                    connected,
                    &pc_addr,
                    &fb,
                );
                let rot_steps = layout.rot_steps;
                let lyrics_rect = layout.lyrics_rect;
                let progress_rect = layout.progress_rect;
                let play_btn_rect = layout.play_btn_rect;
                let zen_time_rect = layout.zen_time_rect;

                {
                    let mut g = ctx_r.lock().unwrap();
                    g.layout = Some(layout);
                }

                if flags.full {
                    write_framebuffer(&pm, &fb, rot_steps, flags.flash);
                    if flags.flash {
                        lyric_partial_count = 0;
                    }
                } else {
                    let ctrl_wave = if ui.display_mode == DisplayMode::Color {
                        WaveMode::PartialColor
                    } else {
                        WaveMode::PartialFast
                    };
                    let mut rects = Vec::with_capacity(4);
                    if flags.lyrics {
                        if let Some((t, l, w, h)) = lyrics_rect {
                            let flash_every = match ui.display_mode {
                                DisplayMode::Dark => 6,
                                DisplayMode::Color => 8,
                                DisplayMode::Bw => 12,
                            };
                            lyric_partial_count = lyric_partial_count.saturating_add(1);
                            let lyric_wave = if lyric_partial_count >= flash_every {
                                lyric_partial_count = 0;
                                WaveMode::PartialLyricFlash
                            } else {
                                WaveMode::PartialLyric
                            };
                            rects.push((t, l, w, h, lyric_wave));
                        }
                    }
                    if flags.progress {
                        if let Some((t, l, w, h)) = progress_rect {
                            rects.push((t, l, w, h, ctrl_wave));
                        }
                        if let Some((t, l, w, h)) = zen_time_rect {
                            rects.push((t, l, w, h, ctrl_wave));
                        }
                    }
                    if flags.play_btn {
                        if let Some((t, l, w, h)) = play_btn_rect {
                            rects.push((t, l, w, h, ctrl_wave));
                        }
                    }
                    if !rects.is_empty() {
                        write_framebuffer_rects(&pm, &fb, rot_steps, &rects);
                    } else {
                        write_framebuffer(&pm, &fb, rot_steps, false);
                    }
                }
            }
        });
    }

    // 1. Background long-poll sync thread
    {
        let stop_w = stop.clone();
        let rec_w = reconnect_req.clone();
        let render_signal_w = render_signal.clone();
        let ctx_w = ctx.clone();

        std::thread::spawn(move || {
            let agent_short = build_agent(4);
            let agent_wait = build_agent(16);

            let mut last_seq: u64 = 0;
            let mut last_track_seq: u64 = 0;
            let mut last_lyric_seq: u64 = 0;
            let mut last_offset: i64 = 0;
            let mut last_has_lyrics = false;
            let mut last_accent = String::new();
            let mut last_cover_id: u64 = 0;
            let mut was_connected = false;

            while !stop_w.load(Ordering::Relaxed) {
                if rec_w.swap(false, Ordering::Relaxed) {
                    if let Some(found) = discover_pc() {
                        let mut g = ctx_w.lock().unwrap();
                        g.pc_addr = found;
                        g.save_prefs();
                    }
                    last_seq = 0;
                }

                let cur_addr = ctx_w.lock().unwrap().pc_addr.clone();
                if cur_addr.is_empty() {
                    if let Some(found) = discover_pc() {
                        let mut g = ctx_w.lock().unwrap();
                        g.pc_addr = found;
                        g.save_prefs();
                    } else {
                        std::thread::sleep(Duration::from_secs(2));
                    }
                    continue;
                }

                let res = if last_seq == 0 {
                    fetch_state(&agent_short, &cur_addr)
                } else {
                    wait_state(&agent_wait, &cur_addr, last_seq)
                };

                if stop_w.load(Ordering::Relaxed) {
                    break;
                }

                match res {
                    Ok(mut st) => {
                        let track_changed = st.track_seq != last_track_seq;
                        let accent_changed = st.accent != last_accent;
                        let mut cover_cleared = false;
                        let mut cover_changed = false;

                        if st.cover_id == 0 {
                            if last_cover_id != 0 {
                                cover_cleared = true;
                            }
                            last_cover_id = 0;
                        } else if st.cover_id != last_cover_id {
                            // 后台异步拉取封面，绝不阻塞新歌名和歌词上屏
                            let target_id = st.cover_id;
                            last_cover_id = target_id;
                            cover_changed = true;
                            let a_cov = agent_short.clone();
                            let addr_cov = cur_addr.clone();
                            let ctx_cov = ctx_w.clone();
                            let sig_cov = render_signal_w.clone();
                            std::thread::spawn(move || {
                                if let Some(cov) = fetch_cover(&a_cov, &addr_cov) {
                                    let mut g = ctx_cov.lock().unwrap();
                                    if g.st.cover_id == target_id {
                                        g.cover = Some(Arc::new(cov));
                                        let flash = g.try_mark_track_settled_flash();
                                        let should_render =
                                            g.ui.view != ViewMode::Zen && !g.ui.sheet_open;
                                        drop(g);
                                        if should_render {
                                            request_render(&sig_cov, DirtyFlags::full(flash));
                                        }
                                    }
                                }
                            });
                        }

                        let mut g = ctx_w.lock().unwrap();

                        // 协调乐观 PlayPause 状态：确认后清除；600ms 内的滞后旧包不回弹
                        if let Some((opt_val, ts)) = g.optimistic_playing {
                            if st.playing == opt_val {
                                g.optimistic_playing = None;
                            } else if ts.elapsed() < Duration::from_millis(600) {
                                st.playing = opt_val;
                            } else {
                                g.optimistic_playing = None;
                            }
                        }

                        let playing_actually_changed = g.st.playing != st.playing;
                        let need_full = !was_connected
                            || track_changed
                            || accent_changed
                            || cover_cleared
                            || st.seq < last_seq
                            || st.has_lyrics != last_has_lyrics
                            || st.offset_ms != last_offset;
                        let only_lyric = !need_full && st.lyric_seq != last_lyric_seq;
                        let any_change = st.seq != last_seq;

                        last_seq = st.seq;
                        last_track_seq = st.track_seq;
                        last_lyric_seq = st.lyric_seq;
                        last_offset = st.offset_ms;
                        last_has_lyrics = st.has_lyrics;
                        last_accent = st.accent.clone();

                        was_connected = true;
                        g.connected = true;
                        if st.cover_id == 0 || cover_changed {
                            g.cover = None;
                        }
                        g.st = st;
                        g.last_sync_instant = Instant::now();
                        let flash = g.try_mark_track_settled_flash();

                        let flags = if flash || need_full {
                            Some(DirtyFlags::full(flash))
                        } else if playing_actually_changed && !g.ui.sheet_open && g.ui.toast.is_none() {
                            if g.ui.view == ViewMode::Zen {
                                Some(DirtyFlags::full(false))
                            } else {
                                Some(DirtyFlags { play_btn: true, progress: true, lyrics: only_lyric, ..DirtyFlags::default() })
                            }
                        } else if only_lyric && !g.ui.sheet_open && g.ui.toast.is_none() {
                            Some(DirtyFlags { lyrics: true, progress: true, ..DirtyFlags::default() })
                        } else if any_change && !g.ui.sheet_open && g.ui.toast.is_none() {
                            Some(DirtyFlags { progress: true, ..DirtyFlags::default() })
                        } else {
                            None
                        };
                        drop(g);

                        if let Some(f) = flags {
                            request_render(&render_signal_w, f);
                        }
                    }
                    Err(_) => {
                        if was_connected {
                            was_connected = false;
                            last_seq = 0;
                            last_cover_id = 0;
                            let mut g = ctx_w.lock().unwrap();
                            g.connected = false;
                            g.cover = None;
                            g.settled_flash_track = 0;
                            g.ui.sheet_open = false;
                            g.ui.zen_pill = false;
                            g.st = MusicState::default();
                            drop(g);
                            request_render(&render_signal_w, DirtyFlags::full(false));
                        } else {
                            if let Some(found) = discover_pc() {
                                if found != cur_addr {
                                    let mut g = ctx_w.lock().unwrap();
                                    g.pc_addr = found;
                                    g.save_prefs();
                                }
                            }
                            std::thread::sleep(Duration::from_secs(2));
                        }
                    }
                }
            }
        });
    }

    // 2. Smooth 3s progress bar & toast auto-dismiss thread
    {
        let stop_t = stop.clone();
        let render_signal_t = render_signal.clone();
        let ctx_t = ctx.clone();
        std::thread::spawn(move || {
            while !stop_t.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(250));
                if stop_t.load(Ordering::Relaxed) {
                    break;
                }
                let mut g = ctx_t.lock().unwrap();

                if let Some(until) = g.toast_until {
                    if Instant::now() >= until {
                        g.ui.toast = None;
                        g.toast_until = None;
                        drop(g);
                        request_render(&render_signal_t, DirtyFlags::full(false));
                        continue;
                    }
                }

                if g.connected
                    && g.st.has_session
                    && g.st.playing
                    && !g.ui.sheet_open
                    && g.ui.toast.is_none()
                    && g.st.dur_ms > 0
                {
                    let elapsed = g.last_sync_instant.elapsed().as_millis() as i64;
                    if elapsed >= 3000 {
                        g.st.pos_ms = (g.st.pos_ms + elapsed).min(g.st.dur_ms);
                        g.last_sync_instant = Instant::now();
                        drop(g);
                        request_render(&render_signal_t, DirtyFlags { progress: true, ..DirtyFlags::default() });
                    }
                }
            }
        });
    }

    // 3. Touch & Key event loop
    let cmd_agent = build_agent(3);
    run_event_loop(calib, |msg| match msg {
        InputMsg::PowerKey => {
            stop.store(true, Ordering::Relaxed);
            render_signal.1.notify_all();
            false
        }
        InputMsg::PagePrev => {
            let g = ctx.lock().unwrap();
            let addr = g.pc_addr.clone();
            if !addr.is_empty() && g.connected {
                let a = cmd_agent.clone();
                std::thread::spawn(move || { let _ = send_cmd(&a, &addr, "prev"); });
            }
            true
        }
        InputMsg::PageNext => {
            let g = ctx.lock().unwrap();
            let addr = g.pc_addr.clone();
            if !addr.is_empty() && g.connected {
                let a = cmd_agent.clone();
                std::thread::spawn(move || { let _ = send_cmd(&a, &addr, "next"); });
            }
            true
        }
        InputMsg::Rotate(raw_orient) => {
            let mut g = ctx.lock().unwrap();
            if g.ui.orient_mode == OrientMode::Auto {
                let next_orient = ScreenOrient::from_u8(raw_orient);
                if g.ui.screen_orient != next_orient {
                    g.ui.screen_orient = next_orient;
                    g.ui.landscape = next_orient.is_landscape();
                    g.save_prefs();
                    drop(g);
                    request_render(&render_signal, DirtyFlags::full(false));
                }
            }
            true
        }
        InputMsg::Tap(px, py) => {
            let mut g = ctx.lock().unwrap();
            let Some((lx, ly)) = g.layout.as_ref().map(|l| fb_to_logical(px, py, &g.fb, l)) else {
                return true;
            };
            let Some((act, rect)) = g.layout.as_ref().and_then(|l| l.hit_test(lx, ly)) else {
                return true;
            };
            let addr = g.pc_addr.clone();

            match act {
                HitAction::Exit => {
                    stop.store(true, Ordering::Relaxed);
                    render_signal.1.notify_all();
                    return false;
                }
                HitAction::CycleDisplayMode => {
                    let next = g.ui.display_mode.next();
                    g.ui.display_mode = next;
                    g.save_prefs();
                    g.set_toast(next.toast_label());
                    request_render(&render_signal, DirtyFlags::full(true));
                }
                HitAction::SetDisplayMode(m) => {
                    if g.ui.display_mode != m {
                        g.ui.display_mode = m;
                        g.save_prefs();
                        g.set_toast(m.toast_label());
                        request_render(&render_signal, DirtyFlags::full(true));
                    }
                }
                HitAction::ToggleCover => {
                    if g.st.has_lyrics {
                        g.ui.cover_only = !g.ui.cover_only;
                        g.save_prefs();
                        request_render(&render_signal, DirtyFlags::full(false));
                    }
                }
                HitAction::EnterZen => {
                    if g.st.has_lyrics {
                        g.ui.view = ViewMode::Zen;
                        g.ui.zen_pill = false;
                        g.set_toast("轻触屏幕唤出控制");
                        request_render(&render_signal, DirtyFlags::full(false));
                    } else {
                        g.set_toast("纯音乐暂无同步歌词");
                        request_render(&render_signal, DirtyFlags::full(false));
                    }
                }
                HitAction::ExitZen => {
                    g.ui.view = ViewMode::Main;
                    g.ui.zen_pill = false;
                    request_render(&render_signal, DirtyFlags::full(false));
                }
                HitAction::ToggleZenPill => {
                    g.ui.zen_pill = !g.ui.zen_pill;
                    request_render(&render_signal, DirtyFlags::full(false));
                }
                HitAction::OpenSheet => {
                    g.ui.sheet_open = true;
                    request_render(&render_signal, DirtyFlags::full(false));
                }
                HitAction::CloseSheet => {
                    g.ui.sheet_open = false;
                    request_render(&render_signal, DirtyFlags::full(false));
                }
                HitAction::Prev => {
                    if !addr.is_empty() && g.connected {
                        let a = cmd_agent.clone();
                        std::thread::spawn(move || { let _ = send_cmd(&a, &addr, "prev"); });
                    }
                }
                HitAction::PlayPause => {
                    if !addr.is_empty() && g.connected {
                        let a = cmd_agent.clone();
                        let addr_c = addr.clone();
                        std::thread::spawn(move || { let _ = send_cmd(&a, &addr_c, "play_pause"); });

                        let next_playing = !g.st.playing;
                        g.st.playing = next_playing;
                        g.optimistic_playing = Some((next_playing, Instant::now()));
                        g.last_sync_instant = Instant::now();
                        let flags = if g.ui.view == ViewMode::Zen {
                            DirtyFlags::full(false)
                        } else {
                            DirtyFlags { play_btn: true, progress: true, ..DirtyFlags::default() }
                        };
                        request_render(&render_signal, flags);
                    }
                }
                HitAction::Next => {
                    if !addr.is_empty() && g.connected {
                        let a = cmd_agent.clone();
                        std::thread::spawn(move || { let _ = send_cmd(&a, &addr, "next"); });
                    }
                }
                HitAction::SeekBar => {
                    if !addr.is_empty() && g.connected && g.st.dur_ms > 0 {
                        let ratio = (((lx as f32) - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0);
                        let target_ms = ((g.st.dur_ms as f32) * ratio) as i64;
                        let a = cmd_agent.clone();
                        let addr_c = addr.clone();
                        std::thread::spawn(move || { let _ = send_seek(&a, &addr_c, target_ms); });

                        g.st.pos_ms = target_ms;
                        g.last_sync_instant = Instant::now();
                        request_render(&render_signal, DirtyFlags { progress: true, ..DirtyFlags::default() });
                    }
                }
                HitAction::JumpPrevLyric => {
                    if !addr.is_empty() && g.connected {
                        if let Some(ms) = g.st.prev_time_ms {
                            let target_ms = (ms - g.st.offset_ms).max(0);
                            g.st.pos_ms = target_ms;
                            g.last_sync_instant = Instant::now();
                            let a = cmd_agent.clone();
                            std::thread::spawn(move || { let _ = send_seek(&a, &addr, target_ms); });
                        }
                    }
                }
                HitAction::JumpNextLyric => {
                    if !addr.is_empty() && g.connected {
                        if let Some(ms) = g.st.next_time_ms {
                            let target_ms = (ms - g.st.offset_ms).max(0);
                            g.st.pos_ms = target_ms;
                            g.last_sync_instant = Instant::now();
                            let a = cmd_agent.clone();
                            std::thread::spawn(move || { let _ = send_seek(&a, &addr, target_ms); });
                        }
                    }
                }
                HitAction::OffsetMinus => {
                    if !addr.is_empty() && g.connected {
                        let a = cmd_agent.clone();
                        let addr_c = addr.clone();
                        std::thread::spawn(move || { let _ = send_cmd(&a, &addr_c, "offset_minus"); });

                        g.st.offset_ms = (g.st.offset_ms - 500).clamp(-15_000, 15_000);
                        request_render(&render_signal, DirtyFlags::full(false));
                    }
                }
                HitAction::OffsetPlus => {
                    if !addr.is_empty() && g.connected {
                        let a = cmd_agent.clone();
                        let addr_c = addr.clone();
                        std::thread::spawn(move || { let _ = send_cmd(&a, &addr_c, "offset_plus"); });

                        g.st.offset_ms = (g.st.offset_ms + 500).clamp(-15_000, 15_000);
                        request_render(&render_signal, DirtyFlags::full(false));
                    }
                }
                HitAction::PrevLyricFont | HitAction::NextLyricFont => {
                    if fonts.lyric_fonts.len() <= 1 {
                        g.set_toast("未检测到其他字体，可将 .ttf/.otf 放入 .adds/alpine/fonts 或 Kobo fonts/");
                        request_render(&render_signal, DirtyFlags::full(false));
                    } else {
                        let delta = if matches!(act, HitAction::PrevLyricFont) { -1 } else { 1 };
                        let next_id = fonts.step_lyric_font(&g.ui.lyric_font, delta);
                        g.ui.lyric_font = next_id;
                        g.save_prefs();
                        request_render(&render_signal, DirtyFlags::full(false));
                    }
                }
                HitAction::SetCoverOnly(v) => {
                    if !v && !g.st.has_lyrics {
                        g.set_toast("当前为纯音乐，无同步歌词");
                        request_render(&render_signal, DirtyFlags::full(false));
                    } else {
                        g.ui.cover_only = v;
                        g.ui.sheet_open = false;
                        g.save_prefs();
                        request_render(&render_signal, DirtyFlags::full(false));
                    }
                }
                HitAction::SetShowSub(v) => {
                    if g.ui.show_sub != v {
                        g.ui.show_sub = v;
                        g.save_prefs();
                        request_render(&render_signal, DirtyFlags::full(false));
                    }
                }
                HitAction::SetOrientMode(mode) => {
                    if g.ui.orient_mode != mode {
                        g.ui.orient_mode = mode;
                        match mode {
                            OrientMode::Landscape => {
                                g.ui.screen_orient = ScreenOrient::LandscapeCw;
                                g.ui.landscape = true;
                            }
                            OrientMode::Portrait => {
                                g.ui.screen_orient = ScreenOrient::PortraitUp;
                                g.ui.landscape = false;
                            }
                            OrientMode::Auto => {
                                if !gsensor_ok {
                                    g.set_toast("已开启自动旋转（当前设备无重力传感器）");
                                } else {
                                    g.set_toast("已开启重力感应自动旋转");
                                }
                            }
                        }
                        g.save_prefs();
                        if !g.ui.sheet_open && mode != OrientMode::Auto {
                            let (_, _, rot) = g.fb.render_target_size_orient(g.ui.screen_orient);
                            let (rw, rh) = if rot % 2 == 0 {
                                (g.fb.width, g.fb.height)
                            } else {
                                (g.fb.height, g.fb.width)
                            };
                            let msg = if g.ui.landscape {
                                format!("已切换横屏 · {}×{}", rw, rh)
                            } else {
                                format!("已切换竖屏 · {}×{}", rw, rh)
                            };
                            g.set_toast(&msg);
                        }
                        request_render(&render_signal, DirtyFlags::full(false));
                    }
                }
                HitAction::FullRefresh => {
                    g.ui.sheet_open = false;
                    g.set_toast("已完成墨水屏全刷去残影");
                    request_render(&render_signal, DirtyFlags::full(true));
                }
                HitAction::Reconnect => {
                    g.ui.sheet_open = false;
                    g.set_toast("正在重新连接电脑...");
                    request_render(&render_signal, DirtyFlags::full(false));
                    reconnect_req.store(true, Ordering::Relaxed);
                }
                HitAction::Noop => {}
            }
            true
        }
    });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--dump-ui") {
        let out_dir = args.get(pos + 1).map(|s| s.as_str()).unwrap_or("/tmp/ui_shots");
        dump_ui_screens(out_dir);
        return;
    }

    #[cfg(target_os = "linux")]
    {
        let fonts = match Fonts::load() {
            Ok(f) => Arc::new(f),
            Err(e) => {
                eprintln!("Font load error: {}", e);
                return;
            }
        };
        run_device_app(fonts);
    }

    #[cfg(not(target_os = "linux"))]
    {
        eprintln!("Run with --dump-ui <dir> on desktop to preview screens.");
    }
}
