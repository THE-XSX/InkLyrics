(() => {
  "use strict";

  const TOTAL_DURATION = 62.0;

  const CHAPTERS = [
    { start: 0.0,  end: 8.0,  id: "01", title: "01 · 灵魂发问" },
    { start: 8.0,  end: 17.5, id: "02", title: "02 · 桌面伴侣 · 专治切屏" },
    { start: 17.5, end: 26.5, id: "03", title: "03 · 指尖戳词 · 350ms 补偿" },
    { start: 26.5, end: 36.5, id: "04", title: "04 · 彩墨 / 黑白 / 暗夜 / Zen" },
    { start: 36.5, end: 45.0, id: "05", title: "05 · 重力旋转 · 翻页键切歌" },
    { start: 45.0, end: 53.5, id: "06", title: "06 · 工程过剩实录" },
    { start: 53.5, end: 62.0, id: "07", title: "07 · 没什么用，但就是喜欢" },
  ];

  const TRACKS = [
    {
      title: "晴天",
      artist: "周杰伦",
      album: "叶惠美",
      accent: "#C8461E",
      durSec: 269,
      posSec: 84,
      hasLyrics: true,
      prevLine: "故事的小黄花 从出生那年就飘着",
      currLine: "童年的荡秋千 随记忆一直晃到现在",
      currTrans: "Childhood swings swayed in memory until now",
      nextLine: "Re So So Si Do Si La So La Si Si Si Si La Si La So",
      coverSvg: `
        <svg viewBox="0 0 300 300" xmlns="http://www.w3.org/2000/svg">
          <rect width="300" height="300" fill="#F5E6CC"/>
          <rect y="205" width="300" height="95" fill="#C8461E"/>
          <rect y="232" width="300" height="14" fill="#E39B24"/>
          <circle cx="150" cy="145" r="96" fill="#1F1B18"/>
          <circle cx="150" cy="145" r="78" fill="none" stroke="#483E36" stroke-width="2"/>
          <circle cx="150" cy="145" r="60" fill="none" stroke="#483E36" stroke-width="2"/>
          <circle cx="150" cy="145" r="42" fill="none" stroke="#483E36" stroke-width="2"/>
          <circle cx="150" cy="145" r="30" fill="#C8461E"/>
          <circle cx="150" cy="145" r="7" fill="#1F1B18"/>
        </svg>`,
    },
    {
      title: "夜曲",
      artist: "周杰伦",
      album: "十一月的萧邦",
      accent: "#1B49A8",
      durSec: 226,
      posSec: 68,
      hasLyrics: true,
      prevLine: "一群嗜血的蚂蚁 被腐肉所吸引",
      currLine: "我面无表情 看孤独的风景",
      currTrans: "Expressionless, watching the solitary scenery",
      nextLine: "失去你 爱恨开始分明",
      coverSvg: `
        <svg viewBox="0 0 300 300" xmlns="http://www.w3.org/2000/svg">
          <defs>
            <linearGradient id="nocBg" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stop-color="#0E1D42"/>
              <stop offset="100%" stop-color="#1B49A8"/>
            </linearGradient>
          </defs>
          <rect width="300" height="300" fill="url(#nocBg)"/>
          <circle cx="222" cy="76" r="34" fill="#EAE6D9" opacity="0.92"/>
          <circle cx="209" cy="70" r="32" fill="#12275A"/>
          <path d="M0 215 Q85 182 155 215 T300 206 L300 300 L0 300 Z" fill="#091126"/>
          <g fill="#F4F1E8" opacity="0.88">
            <rect x="44" y="232" width="10" height="44" rx="2"/>
            <rect x="58" y="232" width="10" height="44" rx="2"/>
            <rect x="72" y="232" width="10" height="44" rx="2"/>
            <rect x="86" y="232" width="10" height="44" rx="2"/>
            <rect x="100" y="232" width="10" height="44" rx="2"/>
            <rect x="114" y="232" width="10" height="44" rx="2"/>
          </g>
          <g fill="#091126">
            <rect x="51" y="232" width="6" height="26"/>
            <rect x="65" y="232" width="6" height="26"/>
            <rect x="93" y="232" width="6" height="26"/>
            <rect x="107" y="232" width="6" height="26"/>
          </g>
        </svg>`,
    },
    {
      title: "River Flows in You",
      artist: "Yiruma",
      album: "First Love",
      accent: "#0D6E63",
      durSec: 188,
      posSec: 62,
      hasLyrics: false,
      prevLine: "",
      currLine: "纯音乐 / 暂无同步歌词",
      currTrans: "",
      nextLine: "",
      coverSvg: `
        <svg viewBox="0 0 300 300" xmlns="http://www.w3.org/2000/svg">
          <rect width="300" height="300" fill="#DCEAE6"/>
          <path d="M0 165 Q75 120 150 165 T300 165 L300 300 L0 300 Z" fill="#0D6E63" opacity="0.88"/>
          <path d="M0 205 Q80 170 160 205 T300 198 L300 300 L0 300 Z" fill="#084B43"/>
          <circle cx="96" cy="94" r="28" fill="#F8F6EE" stroke="#0D6E63" stroke-width="4"/>
          <path d="M40 245 L260 245" stroke="#A7D6CE" stroke-width="2" opacity="0.6"/>
        </svg>`,
    },
  ];

  // ==================== DOM REFERENCES ====================
  const el = {
    stage: document.getElementById("stage"),
    bgLayer: document.getElementById("bgLayer"),
    bgGlow1: document.getElementById("bgGlow1"),
    bgGlow2: document.getElementById("bgGlow2"),
    deskSurface: document.getElementById("deskSurface"),
    lampCone: document.getElementById("lampCone"),

    btnModeToggle: document.getElementById("btnModeToggle"),
    modeLabel: document.getElementById("modeLabel"),

    sceneIntro: document.getElementById("sceneIntro"),
    introEyebrow: document.getElementById("introEyebrow"),
    introL1: document.getElementById("introL1"),
    introL2: document.getElementById("introL2"),
    tag1: document.getElementById("tag1"),
    tag2: document.getElementById("tag2"),
    tag3: document.getElementById("tag3"),
    uselessStamp: document.getElementById("uselessStamp"),
    introSub: document.getElementById("introSub"),

    pcProp: document.getElementById("pcProp"),
    smtcTrackName: document.getElementById("smtcTrackName"),
    wifiBeam: document.getElementById("wifiBeam"),

    koboStage: document.getElementById("koboStage"),
    koboDevice: document.getElementById("koboDevice"),
    koboScreen: document.getElementById("koboScreen"),
    einkFlash: document.getElementById("einkFlash"),
    btnPhysPrev: document.getElementById("btnPhysPrev"),
    btnPhysNext: document.getElementById("btnPhysNext"),

    kModeChip: document.getElementById("kModeChip"),
    kSheetBtn: document.getElementById("kSheetBtn"),
    kCoverBox: document.getElementById("kCoverBox"),
    kCoverArt: document.getElementById("kCoverArt"),
    kTitle: document.getElementById("kTitle"),
    kArtist: document.getElementById("kArtist"),
    kLyricPrev: document.getElementById("kLyricPrev"),
    kPrevText: document.getElementById("kPrevText"),
    kCurrText: document.getElementById("kCurrText"),
    kCurrTrans: document.getElementById("kCurrTrans"),
    kLyricNext: document.getElementById("kLyricNext"),
    kNextText: document.getElementById("kNextText"),
    kCoverNoteText: document.getElementById("kCoverNoteText"),
    kTimePos: document.getElementById("kTimePos"),
    kTimeDur: document.getElementById("kTimeDur"),
    kProgressTrack: document.getElementById("kProgressTrack"),
    kProgressFill: document.getElementById("kProgressFill"),
    kProgressKnob: document.getElementById("kProgressKnob"),
    kBtnPrev: document.getElementById("kBtnPrev"),
    kBtnPlay: document.getElementById("kBtnPlay"),
    kPlayIcon: document.getElementById("kPlayIcon"),
    kBtnNext: document.getElementById("kBtnNext"),
    kBtnZen: document.getElementById("kBtnZen"),

    kZenMeta: document.getElementById("kZenMeta"),
    kZenTime: document.getElementById("kZenTime"),
    kZenPrev: document.getElementById("kZenPrev"),
    kZenCurr: document.getElementById("kZenCurr"),
    kZenTrans: document.getElementById("kZenTrans"),
    kZenNext: document.getElementById("kZenNext"),
    kZenBarFill: document.getElementById("kZenBarFill"),
    kZenPill: document.getElementById("kZenPill"),
    kZenPrevBtn: document.getElementById("kZenPrevBtn"),
    kZenPlayBtn: document.getElementById("kZenPlayBtn"),
    kZenNextBtn: document.getElementById("kZenNextBtn"),
    kZenModeBtn: document.getElementById("kZenModeBtn"),
    kZenSheetBtn: document.getElementById("kZenSheetBtn"),
    kZenExitBtn: document.getElementById("kZenExitBtn"),
    kZenView: document.getElementById("kZenView"),

    kSheet: document.getElementById("kSheet"),
    kSheetClose: document.getElementById("kSheetClose"),
    kOffsetMinus: document.getElementById("kOffsetMinus"),
    kOffsetPlus: document.getElementById("kOffsetPlus"),
    kOffsetVal: document.getElementById("kOffsetVal"),
    kFullRefreshBtn: document.getElementById("kFullRefreshBtn"),
    kReconnectBtn: document.getElementById("kReconnectBtn"),
    kToast: document.getElementById("kToast"),
    fingerTap: document.getElementById("fingerTap"),

    callout1: document.getElementById("callout1"),
    callout2: document.getElementById("callout2"),
    callout3: document.getElementById("callout3"),

    sceneSpecs: document.getElementById("sceneSpecs"),
    spec1: document.getElementById("spec1"),
    spec2: document.getElementById("spec2"),
    spec3: document.getElementById("spec3"),
    spec4: document.getElementById("spec4"),

    sceneOutro: document.getElementById("sceneOutro"),
    btnReplay: document.getElementById("btnReplay"),
    btnPlayInteractive: document.getElementById("btnPlayInteractive"),
    interactiveDock: document.getElementById("interactiveDock"),

    captionOverlay: document.getElementById("captionOverlay"),
    sceneBadge: document.getElementById("sceneBadge"),
    captionMain: document.getElementById("captionMain"),
    captionSub: document.getElementById("captionSub"),

    startOverlay: document.getElementById("startOverlay"),
    btnStartFilm: document.getElementById("btnStartFilm"),
    btnStartInteractive: document.getElementById("btnStartInteractive"),
    btnStartDownload: document.getElementById("btnStartDownload"),
    btnDownloadOpen: document.getElementById("btnDownloadOpen"),
    btnOutroDownload: document.getElementById("btnOutroDownload"),
    downloadOverlay: document.getElementById("downloadOverlay"),
    btnDownloadClose: document.getElementById("btnDownloadClose"),

    chaptersRow: document.getElementById("chaptersRow"),
    progressFill: document.getElementById("progressFill"),
    chapterTicks: document.getElementById("chapterTicks"),
    btnPlayPause: document.getElementById("btnPlayPause"),
    btnAudio: document.getElementById("btnAudio"),
    timecode: document.getElementById("timecode"),
    nowChapterName: document.getElementById("nowChapterName"),
    btnSpeed: document.getElementById("btnSpeed"),
    btnFullscreen: document.getElementById("btnFullscreen"),
  };

  // ==================== STAGE SCALING ====================
  function updateStageScale() {
    const rect = el.stage.getBoundingClientRect();
    const s = Math.min(rect.width / 1600, rect.height / 900);
    document.documentElement.style.setProperty("--stage-scale", String(s));
  }
  window.addEventListener("resize", updateStageScale);
  updateStageScale();

  // ==================== PROCEDURAL WEB AUDIO SYNTH & SFX ====================
  class SoundEngine {
    constructor() {
      this.ctx = null;
      this.enabled = true;
      this.musicTimer = null;
      this.step = 0;
    }

    ensureContext() {
      if (!this.ctx) {
        const AC = window.AudioContext || window.webkitAudioContext;
        if (!AC) return null;
        this.ctx = new AC();
      }
      if (this.ctx.state === "suspended") {
        this.ctx.resume().catch(() => {});
      }
      return this.ctx;
    }

    setEnabled(val) {
      this.enabled = val;
      if (!val) {
        this.stopMusic();
      }
    }

    startMusic() {
      if (!this.enabled) return;
      const ctx = this.ensureContext();
      if (!ctx || this.musicTimer) return;

      // Warm lo-fi Rhodes chord loop: Fmaj7 -> Em7 -> Dm7 -> Cmaj7
      const chords = [
        [174.61, 220.0, 261.63, 329.63],
        [164.81, 196.0, 246.94, 293.66],
        [146.83, 174.61, 220.0, 261.63],
        [130.81, 164.81, 196.0, 246.94],
      ];

      const playBeat = () => {
        if (!this.enabled || !this.ctx) return;
        const now = this.ctx.currentTime;
        const chord = chords[this.step % chords.length];
        this.step++;

        chord.forEach((freq, idx) => {
          const osc = this.ctx.createOscillator();
          const gain = this.ctx.createGain();
          const filter = this.ctx.createBiquadFilter();

          osc.type = idx === 0 ? "triangle" : "sine";
          osc.frequency.setValueAtTime(freq, now);

          filter.type = "lowpass";
          filter.frequency.setValueAtTime(950, now);

          gain.gain.setValueAtTime(0.0001, now);
          gain.gain.linearRampToValueAtTime(0.022, now + 0.08 + idx * 0.02);
          gain.gain.exponentialRampToValueAtTime(0.0008, now + 1.85);

          osc.connect(filter);
          filter.connect(gain);
          gain.connect(this.ctx.destination);

          osc.start(now + idx * 0.02);
          osc.stop(now + 1.9);
        });
      };

      playBeat();
      this.musicTimer = setInterval(playBeat, 2000);
    }

    stopMusic() {
      if (this.musicTimer) {
        clearInterval(this.musicTimer);
        this.musicTimer = null;
      }
    }

    playSfx(type) {
      if (!this.enabled) return;
      const ctx = this.ensureContext();
      if (!ctx) return;
      const now = ctx.currentTime;

      if (type === "stamp") {
        const osc = ctx.createOscillator();
        const g = ctx.createGain();
        osc.type = "sine";
        osc.frequency.setValueAtTime(140, now);
        osc.frequency.exponentialRampToValueAtTime(42, now + 0.18);
        g.gain.setValueAtTime(0.22, now);
        g.gain.exponentialRampToValueAtTime(0.001, now + 0.22);
        osc.connect(g);
        g.connect(ctx.destination);
        osc.start(now);
        osc.stop(now + 0.23);
      } else if (type === "eink") {
        // Subtle crisp e-ink tick
        const osc = ctx.createOscillator();
        const g = ctx.createGain();
        osc.type = "triangle";
        osc.frequency.setValueAtTime(680, now);
        osc.frequency.exponentialRampToValueAtTime(220, now + 0.045);
        g.gain.setValueAtTime(0.06, now);
        g.gain.exponentialRampToValueAtTime(0.001, now + 0.05);
        osc.connect(g);
        g.connect(ctx.destination);
        osc.start(now);
        osc.stop(now + 0.06);
      } else if (type === "tap") {
        const osc = ctx.createOscillator();
        const g = ctx.createGain();
        osc.type = "sine";
        osc.frequency.setValueAtTime(520, now);
        osc.frequency.exponentialRampToValueAtTime(860, now + 0.06);
        g.gain.setValueAtTime(0.07, now);
        g.gain.exponentialRampToValueAtTime(0.001, now + 0.08);
        osc.connect(g);
        g.connect(ctx.destination);
        osc.start(now);
        osc.stop(now + 0.09);
      } else if (type === "switch") {
        // Mechanical tactile click
        const osc = ctx.createOscillator();
        const g = ctx.createGain();
        osc.type = "square";
        osc.frequency.setValueAtTime(320, now);
        osc.frequency.exponentialRampToValueAtTime(120, now + 0.035);
        g.gain.setValueAtTime(0.055, now);
        g.gain.exponentialRampToValueAtTime(0.001, now + 0.045);
        osc.connect(g);
        g.connect(ctx.destination);
        osc.start(now);
        osc.stop(now + 0.05);
      }
    }
  }

  const audio = new SoundEngine();

  // ==================== KOBO DEVICE STATE ====================
  const koboState = {
    trackIdx: 0,
    theme: "color",     // color | bw | dark
    view: "lyrics",     // lyrics | cover | zen
    orient: "landscape",// landscape | portrait
    playing: true,
    showSub: true,
    offsetMs: 500,
    zenPill: false,
    posSec: 84,
    sheetOpen: false,
    toastTimer: null,
  };

  function hexToRgb(hex) {
    const h = hex.replace("#", "");
    return [
      parseInt(h.slice(0, 2), 16),
      parseInt(h.slice(2, 4), 16),
      parseInt(h.slice(4, 6), 16),
    ];
  }

  function mixRgbCss(hexA, rgbB, weightA) {
    const [r1, g1, b1] = hexToRgb(hexA);
    const [r2, g2, b2] = rgbB;
    const r = Math.round(r1 * weightA + r2 * (1 - weightA));
    const g = Math.round(g1 * weightA + g2 * (1 - weightA));
    const b = Math.round(b1 * weightA + b2 * (1 - weightA));
    return `rgb(${r}, ${g}, ${b})`;
  }

  function formatMMSS(sec) {
    const s = Math.max(0, Math.floor(sec));
    const m = Math.floor(s / 60);
    const r = s % 60;
    return `${String(m).padStart(2, "0")}:${String(r).padStart(2, "0")}`;
  }

  function triggerEinkFlash() {
    el.einkFlash.classList.remove("blink");
    void el.einkFlash.offsetWidth;
    el.einkFlash.classList.add("blink");
    audio.playSfx("eink");
  }

  function showKoboToast(msg) {
    el.kToast.textContent = msg;
    el.kToast.classList.add("show");
    if (koboState.toastTimer) clearTimeout(koboState.toastTimer);
    koboState.toastTimer = setTimeout(() => {
      el.kToast.classList.remove("show");
    }, 1700);
  }

  function renderKoboDevice() {
    const tr = TRACKS[koboState.trackIdx];

    // Accent & tinted pill colors matching render.rs Theme::new + draw_top_meta
    const accentColor = koboState.theme === "color" ? tr.accent : (koboState.theme === "bw" ? "#000000" : "#FFFFFF");
    el.koboScreen.style.setProperty("--k-accent", accentColor);
    if (koboState.theme === "color") {
      el.koboScreen.style.setProperty("--k-pill-bg", mixRgbCss(tr.accent, [228, 226, 218], 0.13));
      el.koboScreen.style.setProperty("--k-pill-fg", tr.accent);
    } else {
      el.koboScreen.style.removeProperty("--k-pill-bg");
      el.koboScreen.style.removeProperty("--k-pill-fg");
    }

    // Theme class & exact DisplayMode::tag_label()
    el.koboScreen.classList.remove("theme-color", "theme-bw", "theme-dark");
    el.koboScreen.classList.add(`theme-${koboState.theme}`);
    const themeLabels = {
      color: "Kaleido 3",
      bw: "Carta 300",
      dark: "暗夜",
    };
    el.kModeChip.textContent = themeLabels[koboState.theme];

    // View mode
    const effectiveCoverOnly = !tr.hasLyrics || koboState.view === "cover";
    el.koboScreen.classList.toggle("mode-cover", effectiveCoverOnly && koboState.view !== "zen");
    el.koboScreen.classList.toggle("mode-zen", koboState.view === "zen" && tr.hasLyrics);
    el.kBtnZen.classList.toggle("hidden", !tr.hasLyrics);
    el.kZenPill.classList.toggle("open", koboState.zenPill && koboState.view === "zen");

    // Orientation
    el.koboDevice.classList.toggle("portrait", koboState.orient === "portrait");

    // Sheet
    el.kSheet.classList.toggle("open", koboState.sheetOpen);
    document.querySelectorAll(".k-seg button[data-theme]").forEach((b) => {
      b.classList.toggle("active", b.dataset.theme === koboState.theme);
    });
    document.querySelectorAll(".k-seg button[data-view]").forEach((b) => {
      const want = effectiveCoverOnly ? "cover" : "lyrics";
      b.classList.toggle("active", b.dataset.view === want);
    });
    document.querySelectorAll(".k-seg button[data-orient]").forEach((b) => {
      b.classList.toggle("active", b.dataset.orient === koboState.orient);
    });
    document.querySelectorAll(".k-seg button[data-sub]").forEach((b) => {
      b.classList.toggle("active", b.dataset.sub === (koboState.showSub ? "on" : "off"));
    });
    const offSec = koboState.offsetMs / 1000;
    el.kOffsetVal.textContent = `${offSec >= 0 ? "+" : ""}${offSec.toFixed(1)}s`;

    // Track content
    el.kTitle.textContent = tr.title;
    el.kArtist.textContent = tr.album ? `${tr.artist} · ${tr.album}` : tr.artist;
    if (el.kCoverArt.dataset.trackIdx !== String(koboState.trackIdx)) {
      el.kCoverArt.innerHTML = tr.coverSvg;
      el.kCoverArt.dataset.trackIdx = String(koboState.trackIdx);
    }

    el.kPrevText.textContent = tr.prevLine;
    el.kCurrText.textContent = tr.currLine;
    const showTransNow = koboState.showSub && Boolean(tr.currTrans);
    el.kCurrTrans.textContent = tr.currTrans;
    el.kCurrTrans.style.display = showTransNow ? "block" : "none";
    el.kNextText.textContent = tr.nextLine;
    el.kCoverNoteText.textContent = tr.hasLyrics
      ? "轻触封面或 ··· 切回歌词"
      : "纯音乐 · 沉浸聆听";

    el.kZenMeta.textContent = `${tr.title} · ${tr.artist}`;
    el.kZenTime.textContent = `${formatMMSS(koboState.posSec)} / ${formatMMSS(tr.durSec)}`;
    el.kZenPrev.textContent = tr.prevLine;
    el.kZenCurr.textContent = tr.currLine;
    el.kZenTrans.textContent = tr.currTrans;
    el.kZenTrans.style.display = showTransNow ? "block" : "none";
    el.kZenNext.textContent = tr.nextLine;

    // Progress & remaining time ("-MM:SS") matching render.rs draw_progress_and_times
    const ratio = Math.min(100, Math.max(0, (koboState.posSec / tr.durSec) * 100));
    const remSec = Math.max(0, tr.durSec - koboState.posSec);
    el.kTimePos.textContent = formatMMSS(koboState.posSec);
    el.kTimeDur.textContent = `-${formatMMSS(remSec)}`;
    el.kProgressFill.style.width = `${ratio.toFixed(1)}%`;
    el.kProgressKnob.style.left = `${ratio.toFixed(1)}%`;
    el.kZenBarFill.style.width = `${ratio.toFixed(1)}%`;

    el.kPlayIcon.innerHTML = koboState.playing
      ? '<rect x="6" y="5" width="4" height="14" rx="1.2" fill="currentColor"/><rect x="14" y="5" width="4" height="14" rx="1.2" fill="currentColor"/>'
      : '<polygon points="7,4 20,12 7,20" fill="currentColor"/>';
    el.kZenPlayBtn.textContent = koboState.playing ? "❚❚" : "▶";
  }

  // ==================== TIMELINE & FILM ENGINE ====================
  const film = {
    playing: false,
    startedOnce: false,
    interactiveMode: false,
    t: 0.0,
    speed: 1.0,
    lastRaf: 0,
    firedTriggers: new Set(),
    lastEinkStep: -1,
    lastThemeKey: "",
    lastTrackIdx: -1,
  };

  // Build chapter ticks on scrubber
  CHAPTERS.forEach((ch, idx) => {
    if (idx > 0) {
      const tick = document.createElement("div");
      tick.className = "chapter-tick";
      tick.style.left = `${(ch.start / TOTAL_DURATION) * 100}%`;
      el.chapterTicks.appendChild(tick);
    }
  });

  function getChapterAt(t) {
    for (let i = CHAPTERS.length - 1; i >= 0; i--) {
      if (t >= CHAPTERS[i].start) return CHAPTERS[i];
    }
    return CHAPTERS[0];
  }

  function fireOnce(key, fn) {
    if (!film.firedTriggers.has(key)) {
      film.firedTriggers.add(key);
      if (film.playing) fn();
    }
  }

  function setInteractiveMode(on) {
    film.interactiveMode = on;
    el.btnModeToggle.classList.toggle("interactive", on);
    el.modeLabel.textContent = on ? "自由交互中" : "影片模式";
    if (on) {
      film.playing = false;
      el.btnPlayPause.textContent = "▶";
      audio.stopMusic();
      el.captionOverlay.classList.add("hidden");
    }
  }

  function renderAtTime(t) {
    // If user entered manual interactive mode, keep device under manual control
    if (film.interactiveMode) {
      renderKoboDevice();
      return;
    }

    const ch = getChapterAt(t);
    el.nowChapterName.textContent = ch.title;
    el.timecode.textContent = `${formatMMSS(t)} / ${formatMMSS(TOTAL_DURATION)}`;
    el.progressFill.style.width = `${Math.min(100, (t / TOTAL_DURATION) * 100).toFixed(2)}%`;

    // Clear one-shot triggers if scrubbed backward
    if (t < 4.2) film.firedTriggers.delete("stamp");
    if (t < 11.2) film.firedTriggers.delete("s2_flash");
    if (t < 20.6) film.firedTriggers.delete("s3_tap");
    if (t < 29.0) film.firedTriggers.delete("s4_bw");
    if (t < 31.6) film.firedTriggers.delete("s4_dark");
    if (t < 34.0) film.firedTriggers.delete("s4_zen");
    if (t < 37.2) film.firedTriggers.delete("s5_rot");
    if (t < 40.5) film.firedTriggers.delete("s5_btn");

    // 1. Background Mood
    el.bgLayer.classList.remove("mood-warm", "mood-studio", "mood-paper", "mood-midnight");
    if (t < 8.0) {
      el.bgLayer.classList.add("mood-studio");
    } else if (t < 26.5) {
      el.bgLayer.classList.add("mood-warm");
    } else if (t < 31.6) {
      el.bgLayer.classList.add("mood-paper");
    } else if (t < 36.5) {
      el.bgLayer.classList.add("mood-midnight");
    } else if (t < 53.5) {
      el.bgLayer.classList.add("mood-studio");
    } else {
      el.bgLayer.classList.add("mood-warm");
    }

    el.deskSurface.classList.toggle("visible", (t >= 8.0 && t < 17.5) || (t >= 26.5 && t < 36.5) || t >= 53.5);
    el.lampCone.classList.toggle("visible", t >= 31.6 && t < 36.5);

    // 2. Scene 1: Intro (0 - 8.0s)
    const inIntro = t < 8.0;
    el.sceneIntro.classList.toggle("active", inIntro);
    el.introEyebrow.classList.toggle("show", t >= 0.3);
    el.introL1.classList.toggle("show", t >= 0.8);
    el.introL2.classList.toggle("show", t >= 1.5);
    el.tag1.classList.toggle("show", t >= 2.1);
    el.tag2.classList.toggle("show", t >= 2.5);
    el.tag3.classList.toggle("show", t >= 2.9);
    const struck = t >= 3.7;
    el.tag1.classList.toggle("struck", struck);
    el.tag2.classList.toggle("struck", struck);
    el.tag3.classList.toggle("struck", struck);
    el.uselessStamp.classList.toggle("slam", t >= 4.2);
    if (t >= 4.2) fireOnce("stamp", () => audio.playSfx("stamp"));
    el.introSub.classList.toggle("show", t >= 5.3);

    // 3. Scene 2: PC Prop & Wi-Fi Beam (8.0 - 17.5s)
    const inScene2 = t >= 8.0 && t < 17.5;
    el.pcProp.classList.toggle("visible", inScene2);
    el.wifiBeam.classList.toggle("active", t >= 9.6 && t < 14.5);
    el.smtcTrackName.textContent = t < 11.2 ? "等待播放器..." : "晴天 - 周杰伦 · UDP:18924";

    // 4. Kobo Stage Visibility & Camera Framing
    const showKobo = (t >= 8.0 && t < 45.0) || t >= 53.5;
    el.koboStage.classList.toggle("hidden", !showKobo);
    el.koboStage.classList.remove("pos-right", "pos-closeup", "pos-center", "pos-outro");
    if (t >= 8.0 && t < 17.5) {
      el.koboStage.classList.add("pos-right");
    } else if (t >= 17.5 && t < 26.5) {
      el.koboStage.classList.add("pos-closeup");
    } else if (t >= 26.5 && t < 45.0) {
      el.koboStage.classList.add("pos-center");
    } else if (t >= 53.5) {
      el.koboStage.classList.add("pos-outro");
    }

    // 5. Kobo State Choreography across Scenes 2-5 & 7
    koboState.sheetOpen = false;
    koboState.zenPill = false;
    koboState.playing = true;

    if (t >= 8.0 && t < 17.5) {
      koboState.trackIdx = 0; // 晴天
      koboState.theme = "color";
      koboState.view = "lyrics";
      koboState.orient = "landscape";
      koboState.posSec = 84 + Math.max(0, t - 11.2);
      if (t >= 11.2) fireOnce("s2_flash", () => triggerEinkFlash());
    } else if (t >= 17.5 && t < 26.5) {
      koboState.trackIdx = 1; // 夜曲
      koboState.theme = "color";
      koboState.view = "lyrics";
      koboState.orient = "landscape";
      // Before finger tap (20.6s), advancing; after tap, jumped back to previous lyric!
      if (t < 20.6) {
        koboState.posSec = 68 + (t - 17.5);
      } else {
        koboState.posSec = 58 + (t - 20.6);
      }
      if (t >= 20.6) fireOnce("s3_tap", () => audio.playSfx("tap"));
    } else if (t >= 26.5 && t < 36.5) {
      koboState.trackIdx = 0; // 晴天
      koboState.orient = "landscape";
      koboState.posSec = 92 + (t - 26.5);
      if (t < 29.0) {
        koboState.theme = "color";
        koboState.view = "lyrics";
      } else if (t < 31.6) {
        koboState.theme = "bw";
        koboState.view = "lyrics";
        fireOnce("s4_bw", () => triggerEinkFlash());
      } else if (t < 34.0) {
        koboState.theme = "dark";
        koboState.view = "lyrics";
        fireOnce("s4_dark", () => triggerEinkFlash());
      } else {
        koboState.theme = "dark";
        koboState.view = "zen";
        fireOnce("s4_zen", () => triggerEinkFlash());
      }
    } else if (t >= 36.5 && t < 45.0) {
      koboState.theme = "color";
      koboState.view = "lyrics";
      koboState.orient = t >= 37.2 ? "portrait" : "landscape";
      if (t >= 37.2) fireOnce("s5_rot", () => audio.playSfx("eink"));
      if (t < 40.5) {
        koboState.trackIdx = 1;
        koboState.posSec = 71 + (t - 36.5);
      } else {
        koboState.trackIdx = 2; // River Flows in You (cover-only pure instrumental)
        koboState.posSec = 62 + (t - 40.5);
        fireOnce("s5_btn", () => {
          audio.playSfx("switch");
          triggerEinkFlash();
        });
      }
    } else if (t >= 53.5) {
      koboState.trackIdx = 0;
      koboState.theme = "color";
      koboState.view = t >= 57.5 ? "zen" : "lyrics";
      koboState.orient = "landscape";
      koboState.posSec = 104 + (t - 53.5);
    }

    // Simulated finger tap indicator in Scene 3
    const showTap = t >= 19.6 && t <= 22.0;
    el.fingerTap.classList.toggle("active", showTap);
    if (t >= 20.6 && t < 22.4) {
      el.kToast.textContent = "已跳转至该句歌词 (-10s)";
      el.kToast.classList.add("show");
    } else if (t >= 29.0 && t < 30.2) {
      el.kToast.textContent = "黑白 · Carta 300";
      el.kToast.classList.add("show");
    } else if (t >= 31.6 && t < 32.8) {
      el.kToast.textContent = "暗夜 · 黑底反色";
      el.kToast.classList.add("show");
    } else if (t >= 40.5 && t < 42.3) {
      el.kToast.textContent = "翻页键：下一首 · 纯封面模式";
      el.kToast.classList.add("show");
    } else if (!koboState.toastTimer) {
      el.kToast.classList.remove("show");
    }

    // Physical page-down button press highlight in Scene 5
    el.btnPhysNext.classList.toggle("pressed", t >= 40.35 && t <= 40.95);

    // Technical Callouts
    el.callout1.classList.toggle("show", t >= 18.6 && t < 26.2);
    el.callout2.classList.toggle("show", t >= 22.2 && t < 26.2);
    el.callout3.classList.toggle("show", t >= 37.6 && t < 44.6);

    // 6. Scene 6: Specs Montage (45.0 - 53.5s)
    const inSpecs = t >= 45.0 && t < 53.5;
    el.sceneSpecs.classList.toggle("active", inSpecs);
    el.spec1.classList.toggle("show", t >= 45.4);
    el.spec2.classList.toggle("show", t >= 46.2);
    el.spec3.classList.toggle("show", t >= 47.0);
    el.spec4.classList.toggle("show", t >= 47.8);

    // 7. Scene 7: Outro (53.5 - 62.0s)
    el.sceneOutro.classList.toggle("active", t >= 53.5);

    // 8. Subtitles & Deadpan Captions
    updateCaption(t);

    // 9. Update Kobo DOM
    renderKoboDevice();
  }

  function updateCaption(t) {
    if (t < 8.0 || (t >= 45.0 && t < 53.5) || t >= 53.5) {
      el.captionOverlay.classList.add("hidden");
      return;
    }
    el.captionOverlay.classList.remove("hidden");

    if (t < 12.2) {
      el.sceneBadge.textContent = "SCENE 01 · 工位摸鱼伴侣";
      el.captionMain.textContent = "电脑屏幕留给代码和文档，歌词留给一张电子纸。";
      el.captionSub.textContent = "Windows SMTC 自动抓歌 + 局域网 UDP 秒连，无需输 IP。";
    } else if (t < 17.5) {
      el.sceneBadge.textContent = "SCENE 01 · 专治 Alt-Tab";
      el.captionMain.textContent = "工作效率提升 0%。桌面顺眼程度提升 300%。";
      el.captionSub.textContent = "网易云 / QQ音乐 / Spotify 切歌，Kobo 同步闪刷跟上。";
    } else if (t < 22.2) {
      el.sceneBadge.textContent = "SCENE 02 · 指尖戳词跳转";
      el.captionMain.textContent = "听漏了一句词？直接在纸上点一下上一句。";
      el.captionSub.textContent = "鼠标明明就在手边——但戳墨水屏回放，就是比较解压。";
    } else if (t < 26.5) {
      el.sceneBadge.textContent = "SCENE 02 · 350ms 提前量";
      el.captionMain.textContent = "双语歌词提前 350ms 触发，正好抵消墨水屏刷新延迟。";
      el.captionSub.textContent = "网易云 / QQ音乐 / LRCLIB 三引擎自动匹配翻译。";
    } else if (t < 31.6) {
      el.sceneBadge.textContent = "SCENE 03 · 彩墨与黑白";
      el.captionMain.textContent = "Kaleido 3 暖纸彩墨，或 Carta 300 纯粹黑白。";
      el.captionSub.textContent = "自动提取专辑封面主题色，假装桌上有张迷你黑胶海报。";
    } else if (t < 36.5) {
      el.sceneBadge.textContent = "SCENE 03 · 暗夜 & 禅意模式";
      el.captionMain.textContent = "半夜关灯听歌怕刺眼？切到暗夜反色，或者 Zen 大字。";
      el.captionSub.textContent = "不会让你多背一个单词，但台灯下真的很好看。";
    } else if (t < 40.5) {
      el.sceneBadge.textContent = "SCENE 04 · 重力感应";
      el.captionMain.textContent = "横着放桌面，竖着拿手里，G-Sensor 自动跟转。";
      el.captionSub.textContent = "支持横屏锁定、竖屏锁定与重力自动旋转。";
    } else {
      el.sceneBadge.textContent = "SCENE 04 · 物理键盲操";
      el.captionMain.textContent = "把电子书的翻页键，强行征用成切歌键。";
      el.captionSub.textContent = "按下电源键直接关 Wi-Fi 回到 Nickel 阅读，不留一丝痕迹。";
    }
  }

  // ==================== ANIMATION LOOP ====================
  function tick(now) {
    if (!film.lastRaf) film.lastRaf = now;
    const dt = Math.min(0.1, (now - film.lastRaf) / 1000);
    film.lastRaf = now;

    if (film.playing && !film.interactiveMode) {
      film.t += dt * film.speed;
      if (film.t >= TOTAL_DURATION) {
        film.t = TOTAL_DURATION;
        film.playing = false;
        el.btnPlayPause.textContent = "↻";
        audio.stopMusic();
        // Keep outro active and let user interact freely on the end slate!
        renderAtTime(film.t);
        setInteractiveMode(true);
        return;
      }
      renderAtTime(film.t);
    } else if (film.interactiveMode && koboState.playing) {
      // Gentle real-time progress tick in interactive playground
      const tr = TRACKS[koboState.trackIdx];
      koboState.posSec = (koboState.posSec + dt) % tr.durSec;
      renderKoboDevice();
    }

    requestAnimationFrame(tick);
  }
  requestAnimationFrame(tick);

  // ==================== PLAYBACK CONTROLS ====================
  function startPlayback(fromZero = false) {
    if (fromZero) {
      film.t = 0;
      film.firedTriggers.clear();
    }
    setInteractiveMode(false);
    film.startedOnce = true;
    film.playing = true;
    el.startOverlay.classList.add("hidden");
    el.btnPlayPause.textContent = "❚❚";
    audio.startMusic();
    renderAtTime(film.t);
  }

  function togglePlayPause() {
    if (!film.startedOnce) {
      startPlayback(true);
      return;
    }
    if (film.interactiveMode) {
      startPlayback(film.t >= TOTAL_DURATION - 0.5);
      return;
    }
    if (film.t >= TOTAL_DURATION - 0.05) {
      startPlayback(true);
      return;
    }
    film.playing = !film.playing;
    el.btnPlayPause.textContent = film.playing ? "❚❚" : "▶";
    if (film.playing) {
      audio.startMusic();
    } else {
      audio.stopMusic();
    }
  }

  function enterInteractivePlayground(toastMsg) {
    el.startOverlay.classList.add("hidden");
    film.startedOnce = true;
    const koboVisible = (film.t >= 8.0 && film.t < 45.0) || film.t >= 53.5;
    if (!koboVisible) {
      film.interactiveMode = false;
      film.t = TOTAL_DURATION;
      renderAtTime(TOTAL_DURATION);
    }
    setInteractiveMode(true);
    renderKoboDevice();
    if (toastMsg) showKoboToast(toastMsg);
  }

  el.btnStartFilm.addEventListener("click", () => startPlayback(true));
  el.btnStartInteractive?.addEventListener("click", () => {
    enterInteractivePlayground("已进入自由交互 · 随便点这台 Kobo！");
  });

  function setDownloadModal(open) {
    if (!el.downloadOverlay) return;
    el.downloadOverlay.classList.toggle("open", open);
    el.downloadOverlay.setAttribute("aria-hidden", open ? "false" : "true");
  }
  el.btnDownloadOpen?.addEventListener("click", () => setDownloadModal(true));
  el.btnStartDownload?.addEventListener("click", () => setDownloadModal(true));
  el.btnOutroDownload?.addEventListener("click", () => setDownloadModal(true));
  el.btnDownloadClose?.addEventListener("click", () => setDownloadModal(false));
  el.downloadOverlay?.addEventListener("click", (e) => {
    if (e.target === el.downloadOverlay) setDownloadModal(false);
  });

  el.btnPlayPause.addEventListener("click", togglePlayPause);
  el.btnReplay.addEventListener("click", () => startPlayback(true));

  el.btnAudio.addEventListener("click", () => {
    const next = !audio.enabled;
    audio.setEnabled(next);
    el.btnAudio.textContent = next ? "🔊 声效开" : "🔇 静音";
    if (next && film.playing) audio.startMusic();
  });

  const speeds = [1.0, 1.25, 1.5];
  let speedIdx = 0;
  el.btnSpeed.addEventListener("click", () => {
    speedIdx = (speedIdx + 1) % speeds.length;
    film.speed = speeds[speedIdx];
    el.btnSpeed.textContent = `${film.speed.toFixed(film.speed === 1 ? 1 : 2).replace(/0$/, "")}x`;
  });

  el.btnFullscreen.addEventListener("click", () => {
    if (!document.fullscreenElement) {
      document.documentElement.requestFullscreen?.().catch(() => {});
    } else {
      document.exitFullscreen?.().catch(() => {});
    }
  });

  el.btnModeToggle.addEventListener("click", () => {
    if (film.interactiveMode) {
      startPlayback(film.t >= TOTAL_DURATION - 0.5);
    } else {
      enterInteractivePlayground("已进入自由交互 · 随便点！");
    }
  });

  el.btnPlayInteractive.addEventListener("click", () => {
    setInteractiveMode(true);
    showKoboToast("试试点封面、歌词或物理翻页键！");
  });

  // Timeline Scrubbing
  let scrubbing = false;
  function scrubFromPointer(clientX) {
    const rect = el.chaptersRow.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    el.startOverlay.classList.add("hidden");
    film.startedOnce = true;
    setInteractiveMode(false);
    film.t = ratio * TOTAL_DURATION;
    film.firedTriggers.clear();
    renderAtTime(film.t);
  }

  el.chaptersRow.addEventListener("pointerdown", (e) => {
    scrubbing = true;
    scrubFromPointer(e.clientX);
  });
  window.addEventListener("pointermove", (e) => {
    if (scrubbing) scrubFromPointer(e.clientX);
  });
  window.addEventListener("pointerup", () => {
    scrubbing = false;
  });

  // Keyboard shortcuts
  window.addEventListener("keydown", (e) => {
    if (e.code === "Escape" && el.downloadOverlay?.classList.contains("open")) {
      setDownloadModal(false);
      return;
    }
    if (e.code === "Space") {
      e.preventDefault();
      togglePlayPause();
    } else if (e.key === "f" || e.key === "F") {
      el.btnFullscreen.click();
    } else if (e.code === "ArrowRight") {
      setInteractiveMode(false);
      film.t = Math.min(TOTAL_DURATION, film.t + 3);
      renderAtTime(film.t);
    } else if (e.code === "ArrowLeft") {
      setInteractiveMode(false);
      film.t = Math.max(0, film.t - 3);
      film.firedTriggers.clear();
      renderAtTime(film.t);
    }
  });

  // ==================== DIRECT KOBO INTERACTIVE CONTROLS ====================
  function ensureInteractive(toastMsg) {
    if (!film.interactiveMode) {
      el.startOverlay.classList.add("hidden");
      film.startedOnce = true;
      setInteractiveMode(true);
    }
    if (toastMsg) showKoboToast(toastMsg);
  }

  function stepTheme() {
    const order = ["color", "bw", "dark"];
    const next = order[(order.indexOf(koboState.theme) + 1) % order.length];
    koboState.theme = next;
    triggerEinkFlash();
    const msg = next === "color" ? "彩墨 · Kaleido 3" : next === "bw" ? "黑白 · Carta 300" : "暗夜 · 黑底反色";
    ensureInteractive(msg);
    renderKoboDevice();
  }

  function stepTrack(delta) {
    koboState.trackIdx = (koboState.trackIdx + delta + TRACKS.length) % TRACKS.length;
    koboState.posSec = TRACKS[koboState.trackIdx].posSec;
    if (!TRACKS[koboState.trackIdx].hasLyrics && koboState.view === "zen") {
      koboState.view = "lyrics";
    }
    triggerEinkFlash();
    audio.playSfx("switch");
    ensureInteractive(`切歌：${TRACKS[koboState.trackIdx].title}`);
    renderKoboDevice();
  }

  el.kModeChip.addEventListener("click", stepTheme);
  el.kSheetBtn.addEventListener("click", () => {
    koboState.sheetOpen = true;
    ensureInteractive();
    renderKoboDevice();
  });
  el.kSheetClose.addEventListener("click", () => {
    koboState.sheetOpen = false;
    renderKoboDevice();
  });
  el.kSheet.addEventListener("click", (e) => {
    if (e.target === el.kSheet) {
      koboState.sheetOpen = false;
      renderKoboDevice();
    }
  });

  document.querySelectorAll(".k-seg button[data-theme]").forEach((btn) => {
    btn.addEventListener("click", () => {
      koboState.theme = btn.dataset.theme;
      triggerEinkFlash();
      renderKoboDevice();
    });
  });
  document.querySelectorAll(".k-seg button[data-view]").forEach((btn) => {
    btn.addEventListener("click", () => {
      koboState.view = btn.dataset.view;
      triggerEinkFlash();
      renderKoboDevice();
    });
  });
  document.querySelectorAll(".k-seg button[data-orient]").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (btn.dataset.orient === "auto") {
        koboState.orient = koboState.orient === "landscape" ? "portrait" : "landscape";
      } else {
        koboState.orient = btn.dataset.orient;
      }
      audio.playSfx("eink");
      renderKoboDevice();
    });
  });

  document.querySelectorAll(".k-seg button[data-sub]").forEach((btn) => {
    btn.addEventListener("click", () => {
      koboState.showSub = btn.dataset.sub === "on";
      renderKoboDevice();
    });
  });

  el.kOffsetMinus.addEventListener("click", () => {
    koboState.offsetMs -= 500;
    audio.playSfx("tap");
    renderKoboDevice();
  });
  el.kOffsetPlus.addEventListener("click", () => {
    koboState.offsetMs += 500;
    audio.playSfx("tap");
    renderKoboDevice();
  });
  el.kFullRefreshBtn.addEventListener("click", () => {
    koboState.sheetOpen = false;
    triggerEinkFlash();
    showKoboToast("已完成墨水屏全刷去残影");
    renderKoboDevice();
  });
  el.kReconnectBtn.addEventListener("click", () => {
    koboState.sheetOpen = false;
    showKoboToast("正在重新连接电脑...");
    renderKoboDevice();
  });

  el.kCoverBox.addEventListener("click", () => {
    if (!TRACKS[koboState.trackIdx].hasLyrics) {
      ensureInteractive("当前为纯音乐，仅展示封面");
      return;
    }
    koboState.view = koboState.view === "cover" ? "lyrics" : "cover";
    triggerEinkFlash();
    ensureInteractive(koboState.view === "cover" ? "纯封面模式" : "歌词模式");
    renderKoboDevice();
  });

  el.kBtnZen.addEventListener("click", () => {
    if (!TRACKS[koboState.trackIdx].hasLyrics) {
      ensureInteractive("纯音乐暂不支持 Zen 歌词模式");
      return;
    }
    koboState.view = "zen";
    koboState.zenPill = false;
    triggerEinkFlash();
    ensureInteractive("进入 Zen 禅意模式");
    renderKoboDevice();
  });

  el.kZenView.addEventListener("click", (e) => {
    if (e.target.closest(".k-zen-pill")) return;
    koboState.zenPill = !koboState.zenPill;
    ensureInteractive();
    renderKoboDevice();
  });

  el.kZenPrevBtn.addEventListener("click", () => stepTrack(-1));
  el.kZenNextBtn.addEventListener("click", () => stepTrack(1));
  el.kZenPlayBtn.addEventListener("click", () => {
    koboState.playing = !koboState.playing;
    audio.playSfx("tap");
    renderKoboDevice();
  });
  el.kZenModeBtn.addEventListener("click", stepTheme);
  el.kZenSheetBtn.addEventListener("click", () => {
    koboState.sheetOpen = true;
    renderKoboDevice();
  });
  el.kZenExitBtn.addEventListener("click", () => {
    koboState.view = "lyrics";
    koboState.zenPill = false;
    triggerEinkFlash();
    ensureInteractive("退出 Zen 模式");
    renderKoboDevice();
  });

  el.kLyricPrev.addEventListener("click", () => {
    koboState.posSec = Math.max(0, koboState.posSec - 10);
    audio.playSfx("tap");
    ensureInteractive("已跳转至上一句歌词");
    renderKoboDevice();
  });

  el.kLyricNext.addEventListener("click", () => {
    const tr = TRACKS[koboState.trackIdx];
    koboState.posSec = Math.min(tr.durSec - 5, koboState.posSec + 10);
    audio.playSfx("tap");
    ensureInteractive("已跳转至下一句歌词");
    renderKoboDevice();
  });

  el.kProgressTrack.addEventListener("click", (e) => {
    const rect = el.kProgressTrack.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    koboState.posSec = ratio * TRACKS[koboState.trackIdx].durSec;
    audio.playSfx("tap");
    ensureInteractive(`跳转进度至 ${formatMMSS(koboState.posSec)}`);
    renderKoboDevice();
  });

  el.kBtnPlay.addEventListener("click", () => {
    koboState.playing = !koboState.playing;
    audio.playSfx("tap");
    ensureInteractive(koboState.playing ? "继续播放" : "已暂停");
    renderKoboDevice();
  });

  el.kBtnPrev.addEventListener("click", () => stepTrack(-1));
  el.kBtnNext.addEventListener("click", () => stepTrack(1));
  el.btnPhysPrev.addEventListener("click", () => stepTrack(-1));
  el.btnPhysNext.addEventListener("click", () => stepTrack(1));

  // Quick interactive dock buttons in Scene 7
  el.interactiveDock.addEventListener("click", (e) => {
    const btn = e.target.closest("button[data-act]");
    if (!btn) return;
    const act = btn.dataset.act;
    if (act === "theme") {
      stepTheme();
    } else if (act === "zen") {
      if (!TRACKS[koboState.trackIdx].hasLyrics) koboState.trackIdx = 0;
      koboState.view = koboState.view === "zen" ? "lyrics" : "zen";
      triggerEinkFlash();
      ensureInteractive(koboState.view === "zen" ? "Zen 禅意大字模式" : "退出 Zen 模式");
    } else if (act === "cover") {
      koboState.view = koboState.view === "cover" ? "lyrics" : "cover";
      triggerEinkFlash();
      ensureInteractive(koboState.view === "cover" ? "纯封面黑胶模式" : "歌词模式");
    } else if (act === "orient") {
      koboState.orient = koboState.orient === "landscape" ? "portrait" : "landscape";
      audio.playSfx("eink");
      ensureInteractive(koboState.orient === "portrait" ? "竖屏模式" : "横屏模式");
    } else if (act === "next") {
      stepTrack(1);
    } else if (act === "sheet") {
      koboState.sheetOpen = !koboState.sheetOpen;
      ensureInteractive();
    }
    renderKoboDevice();
  });

  // Export mode (?export=1), timeline jump (?t=13.5), & direct interactive playground (?interactive=1)
  const params = new URLSearchParams(window.location.search);
  const isExportMode = params.get("export") === "1";
  if (isExportMode) {
    document.body.classList.add("export-mode");
  }
  window.__PROMO__ = {
    TOTAL_DURATION,
    startPlayback,
    renderAtTime,
    enterInteractivePlayground,
    film,
  };

  const tParam = params.get("t");
  const isInteractiveParam = params.get("interactive") === "1";
  if (isInteractiveParam) {
    enterInteractivePlayground("已进入自由交互 · 随便点这台 Kobo！");
    koboState.view = "lyrics";
    renderKoboDevice();
  } else if (tParam !== null && !Number.isNaN(parseFloat(tParam))) {
    const tVal = Math.min(TOTAL_DURATION, Math.max(0, parseFloat(tParam)));
    el.startOverlay.classList.add("hidden");
    film.startedOnce = true;
    film.t = tVal;
    renderAtTime(tVal);
  } else {
    // Initial render at t = 0
    renderAtTime(0);
  }
})();
