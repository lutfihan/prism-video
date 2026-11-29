(() => {
  'use strict';

  // ==========================================================
  // IPC Bridge (Rust <-> WebView2)
  // ==========================================================
  function send(cmd, payload = {}) {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(JSON.stringify({ cmd, ...payload }));
    }
  }

  function safeGetTheme() {
    try { return localStorage.getItem('prism-theme') || 'light'; } catch { return 'light'; }
  }
  function safeSetTheme(t) {
    try { localStorage.setItem('prism-theme', t); } catch {}
  }
  function safeGetLang() {
    try {
      const saved = localStorage.getItem('prism-lang');
      if (saved === 'tr' || saved === 'en') return saved;
    } catch {}
    return (navigator.language || 'tr').toLowerCase().startsWith('tr') ? 'tr' : 'en';
  }
  function safeSetLang(l) {
    try { localStorage.setItem('prism-lang', l); } catch {}
  }

  // ==========================================================
  // Application State
  // ==========================================================
  const state = {
    theme: safeGetTheme(),
    lang: safeGetLang(),
    system: {
      gpu_name: null,
      encoders: [],
      best_encoder: 'cpu',
      has_ffmpeg: true,
    },
    items: [],
    animatedIds: new Set(),
    queueFilter: '',
    queueSort: 'added',
    selectedId: null,
    playerSourceMode: 'original',
    loadedPlayerUrl: '',
    isSeeking: false,
    inTheater: false,
    theaterAnimating: false,
    trimOpen: false,
    converting: false,
    batchTotal: 0,
    batchDone: 0,
    batchWorkers: 1,
    activeWorkers: new Map(),
    lastCompletedId: null,
    lastCompletedPath: null,
    lastDstW: 1920,
    lastDstH: 1080,
    settings: {
      resolution: '1080',
      custom_width: 1920,
      custom_height: 1080,
      speed: 'turbo',
      format: 'mp4',
      codec: 'h264',
      fps: 'original',
      encoder: 'auto',
      output_dir: null,
      output_mode: 'copy',
      target_size_mb: null,
      mute_audio: false,
      skip_lower_or_equal: false,
      parallel_jobs: 2,
    },
  };

  // ==========================================================
  // DOM References
  // ==========================================================
  const $ = (id) => document.getElementById(id);

  const el = {
    titlebar: $('titlebar'),
    btnClose: $('btnClose'),
    btnMin: $('btnMin'),
    btnMax: $('btnMax'),
    btnAddTop: $('btnAddTop'),
    btnAddFolderTop: $('btnAddFolderTop'),
    btnSettings: $('btnSettings'),
    btnTheme: $('btnTheme'),
    settingsPopover: $('settingsPopover'),
    langSeg: $('langSeg'),
    swDesktopShortcut: $('swDesktopShortcut'),
    swContextMenu: $('swContextMenu'),
    popFfmpegBox: $('popFfmpegBox'),
    btnInstallFfmpegPop: $('btnInstallFfmpegPop'),
    ffmpegOnboard: $('ffmpegOnboard'),
    btnInstallFfmpegMain: $('btnInstallFfmpegMain'),
    hwDot: $('hwDot'),
    hwText: $('hwText'),
    dragOverlay: $('dragOverlay'),
    ambientAura: $('ambientAura'),

    theaterBackdrop: $('theaterBackdrop'),
    theaterChrome: $('theaterChrome'),
    theaterTitle: $('theaterTitle'),
    theaterSub: $('theaterSub'),
    btnTheaterOsFs: $('btnTheaterOsFs'),
    btnTheaterClose: $('btnTheaterClose'),
    btnTheaterPrev: $('btnTheaterPrev'),
    btnTheaterNext: $('btnTheaterNext'),

    dropzone: $('dropzone'),
    btnPickEmpty: $('btnPickEmpty'),
    btnPickFolderEmpty: $('btnPickFolderEmpty'),
    mediaView: $('mediaView'),

    playerSlot: $('playerSlot'),
    heroPlayerWrap: $('heroPlayerWrap'),
    heroVideo: $('heroVideo'),
    heroThumb: $('heroThumb'),
    heroSrcResBadge: $('heroSrcResBadge'),
    heroTrimBadge: $('heroTrimBadge'),
    heroDurationBadge: $('heroDurationBadge'),
    sourceSwitch: $('sourceSwitch'),
    btnBigPlay: $('btnBigPlay'),
    playerFallback: $('playerFallback'),
    btnOpenExternalPreview: $('btnOpenExternalPreview'),
    heroFilename: $('heroFilename'),
    heroMetaLine: $('heroMetaLine'),

    qtControls: $('qtControls'),
    btnPlayPause: $('btnPlayPause'),
    qtCurrent: $('qtCurrent'),
    qtTotal: $('qtTotal'),
    qtSeek: $('qtSeek'),
    btnMute: $('btnMute'),
    qtVol: $('qtVol'),
    btnTrimToggle: $('btnTrimToggle'),
    btnFullscreen: $('btnFullscreen'),

    trimDrawer: $('trimDrawer'),
    trimRangeText: $('trimRangeText'),
    btnTrimSetIn: $('btnTrimSetIn'),
    btnTrimSetOut: $('btnTrimSetOut'),
    btnTrimReset: $('btnTrimReset'),
    trimActiveBar: $('trimActiveBar'),
    trimPlayhead: $('trimPlayhead'),
    trimInRange: $('trimInRange'),
    trimOutRange: $('trimOutRange'),

    srcDimVal: $('srcDimVal'),
    dstDimVal: $('dstDimVal'),
    targetTag: $('targetTag'),
    transformArrow: $('transformArrow'),
    estSrcSize: $('estSrcSize'),
    estDstSize: $('estDstSize'),
    savingsBadge: $('savingsBadge'),
    savingsFill: $('savingsFill'),

    queueCount: $('queueCount'),
    queueTotalSize: $('queueTotalSize'),
    queueTools: $('queueTools'),
    queueSearch: $('queueSearch'),
    queueSort: $('queueSort'),
    queueList: $('queueList'),
    batchSummaryGroup: $('batchSummaryGroup'),
    bsCount: $('bsCount'),
    bsOrig: $('bsOrig'),
    bsEst: $('bsEst'),
    bsSaved: $('bsSaved'),
    btnAddMore: $('btnAddMore'),
    btnAddFolderMore: $('btnAddFolderMore'),
    btnClearQueue: $('btnClearQueue'),
    probingToast: $('probingToast'),
    probingText: $('probingText'),

    resGrid: $('resGrid'),
    resGlider: $('resGlider'),
    resHint: $('resHint'),
    customResRow: $('customResRow'),
    customW: $('customW'),
    customH: $('customH'),
    smartSkipBar: $('smartSkipBar'),
    swSmartSkip: $('swSmartSkip'),
    smartSkipLabel: $('smartSkipLabel'),
    btnPruneSkipped: $('btnPruneSkipped'),
    skipCountLabel: $('skipCountLabel'),

    speedSeg: $('speedSeg'),
    speedHint: $('speedHint'),
    formatSeg: $('formatSeg'),
    codecSeg: $('codecSeg'),
    codecSub: $('codecSub'),
    targetSizeSeg: $('targetSizeSeg'),
    targetSizeSub: $('targetSizeSub'),
    fpsSelect: $('fpsSelect'),
    btnMuteToggle: $('btnMuteToggle'),
    audioToggleLabel: $('audioToggleLabel'),
    encoderSelect: $('encoderSelect'),
    encoderSub: $('encoderSub'),
    parallelSeg: $('parallelSeg'),

    outputModeSeg: $('outputModeSeg'),
    outputModeSub: $('outputModeSub'),
    outputDirDivider: $('outputDirDivider'),
    outputDirRow: $('outputDirRow'),
    outputDirLabel: $('outputDirLabel'),
    btnPickDir: $('btnPickDir'),
    btnResetDir: $('btnResetDir'),

    dockIdle: $('dockIdle'),
    dockRunning: $('dockRunning'),
    dockDone: $('dockDone'),
    btnConvert: $('btnConvert'),
    btnConvertLabel: $('btnConvertLabel'),
    btnCancel: $('btnCancel'),
    progTitle: $('progTitle'),
    progPct: $('progPct'),
    progFill: $('progFill'),
    progSpeed: $('progSpeed'),
    progFps: $('progFps'),
    progEta: $('progEta'),
    doneCheck: $('doneCheck'),
    sparkleBurst: $('sparkleBurst'),
    doneTitle: $('doneTitle'),
    doneSub: $('doneSub'),
    btnRevealDone: $('btnRevealDone'),
    btnWatchDone: $('btnWatchDone'),
    floatingToast: $('floatingToast'),
  };

  // ==========================================================
  // Formatting & Math Helpers
  // ==========================================================
  function formatBytes(bytes) {
    if (!bytes || bytes <= 0) return '0 B';
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    let i = 0;
    let v = bytes;
    while (v >= 1024 && i < units.length - 1) {
      v /= 1024;
      i++;
    }
    return `${v >= 100 || i <= 1 ? v.toFixed(0) : v.toFixed(1)} ${units[i]}`;
  }

  function formatDuration(sec) {
    if (!sec || !isFinite(sec) || sec < 0) return '00:00';
    const s = Math.round(sec);
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    const r = s % 60;
    const pad = (n) => String(n).padStart(2, '0');
    return h > 0 ? `${h}:${pad(m)}:${pad(r)}` : `${pad(m)}:${pad(r)}`;
  }

  function formatEta(sec) {
    if (sec === null || sec === undefined || !isFinite(sec) || sec < 0) return 'Hesaplanıyor…';
    if (sec < 1) return '<1 sn kaldı';
    if (sec < 60) return `~${Math.ceil(sec)} sn kaldı`;
    const m = Math.floor(sec / 60);
    const s = Math.ceil(sec % 60);
    return `~${m} dk ${s} sn kaldı`;
  }

  function evenDim(v) {
    const n = Math.max(2, Math.round(v));
    return n % 2 === 0 ? n : n - 1;
  }

  function computeTargetDimsForRes(item, resKey) {
    if (!item || !item.width || !item.height) {
      return { w: 1920, h: 1080, label: '1080p' };
    }
    const { custom_width, custom_height } = state.settings;
    if (resKey === 'custom') {
      const w = evenDim(Number(custom_width) || 1920);
      const h = evenDim(Number(custom_height) || 1080);
      return { w, h, label: `${w}×${h}` };
    }
    const targetShort = Number(resKey);
    const isPortrait = item.height > item.width;
    const srcShort = Math.min(item.width, item.height);
    const ratio = item.width / item.height;

    let w, h;
    if (isPortrait) {
      w = evenDim(targetShort);
      h = evenDim(targetShort / ratio);
    } else {
      h = evenDim(targetShort);
      w = evenDim(targetShort * ratio);
    }

    const labelMap = {
      2160: '4K',
      1440: '2K',
      1080: '1080p',
      720: '720p',
      480: '480p',
    };
    return {
      w,
      h,
      label: labelMap[targetShort] || `${targetShort}p`,
      isUpscale: targetShort > srcShort,
      isSame: targetShort === srcShort,
    };
  }

  function computeTargetDims(item) {
    return computeTargetDimsForRes(item, state.settings.resolution);
  }

  function itemHasTrim(item) {
    if (!item || !item.duration_sec || item.duration_sec <= 0.5) return false;
    const s = item.trim_start || 0;
    const e = item.trim_end != null ? item.trim_end : item.duration_sec;
    return s > 0.1 || e < item.duration_sec - 0.15;
  }

  function itemEffectiveDuration(item) {
    if (!item) return 0;
    const total = item.duration_sec || 0;
    if (!itemHasTrim(item)) return total;
    const s = item.trim_start || 0;
    const e = item.trim_end != null ? item.trim_end : total;
    return Math.max(0.2, e - s);
  }

  /**
   * Calibrated pre-conversion output byte estimator using source visual complexity (bpp),
   * target resolution pixels, FPS ratio, codec efficiency (H.264 / HEVC / AV1),
   * NVENC CQ preset, trim window, mute audio, and Discord target size cap.
   */
  function estimateOutputBytes(item, overrideRes = null) {
    if (!item || !item.size_bytes) return 0;

    const totalDur = Math.max(0.5, item.duration_sec || 1);
    const effDur = Math.max(0.2, itemEffectiveDuration(item));
    const trimRatio = Math.min(1, effDur / totalDur);
    const resKey = overrideRes || state.settings.resolution;
    const target = computeTargetDimsForRes(item, resKey);

    // 1. Source video bitrate & complexity calibration
    const hasAudio = Boolean(item.audio_codec);
    const srcTotalBps = (item.size_bytes * 8) / totalDur;
    const srcAudioBps = hasAudio ? Math.min(192_000, srcTotalBps * 0.12) : 0;
    const srcVideoBps = Math.max(120_000, srcTotalBps - srcAudioBps);

    const srcFps = item.fps > 1 ? item.fps : 30;
    const dstFps =
      state.settings.fps !== 'original' && Number(state.settings.fps) > 0
        ? Math.min(srcFps, Number(state.settings.fps))
        : srcFps;

    const srcPixels = Math.max(1, item.width * item.height);
    const dstPixels = Math.max(1, target.w * target.h);

    // Expected H.264 baseline bitrate at CQ ~21-24 for dstPixels @ 30fps (in bps)
    // 1080p30 (~2.07M px) -> ~4.4 Mbps, 720p30 (~0.92M px) -> ~2.1 Mbps, 2K30 -> ~8.2 Mbps
    const ref1080Pixels = 1920 * 1080;
    const dstFpsScale = Math.pow(dstFps / 30, 0.56);
    const baseDstH264Bps = 4_400_000 * Math.pow(dstPixels / ref1080Pixels, 0.86) * dstFpsScale;

    // Infer source visual complexity relative to a typical encode of its resolution & codec
    const srcCodecEff =
      /av1/i.test(item.video_codec) ? 0.58 :
      /hevc|h265/i.test(item.video_codec) ? 0.72 : 1.0;
    const typicalSrcBps = 4_800_000 * Math.pow(srcPixels / ref1080Pixels, 0.86) * Math.pow(srcFps / 30, 0.56) * srcCodecEff;
    const complexity = Math.max(0.45, Math.min(1.65, Math.pow(srcVideoBps / Math.max(1, typicalSrcBps), 0.55)));

    // Codec & quality preset multipliers
    const dstCodecMult =
      state.settings.codec === 'av1' ? 0.56 :
      state.settings.codec === 'hevc' ? 0.68 : 1.0;
    const speedMult =
      state.settings.speed === 'turbo' ? 0.86 :
      state.settings.speed === 'quality' ? 1.32 : 1.05;

    let estVideoBps = baseDstH264Bps * complexity * dstCodecMult * speedMult;

    // Also anchor to pixel-scaled source bitrate so ultra-low-bitrate sources don't wildly overestimate
    const pixelRatioBps = srcVideoBps * Math.pow(dstPixels / srcPixels, 0.84) * Math.pow(dstFps / srcFps, 0.55) * (dstCodecMult / srcCodecEff) * speedMult;
    estVideoBps = estVideoBps * 0.58 + pixelRatioBps * 0.42;

    const estAudioBps = state.settings.mute_audio || !hasAudio ? 0 : (srcAudioBps || 160_000);
    let estBytes = ((estVideoBps + estAudioBps) * effDur) / 8;

    // Container overhead (~1.5%)
    estBytes *= 1.015;

    // Respect Discord / Target Size cap when active
    if (state.settings.target_size_mb) {
      const capBytes = state.settings.target_size_mb * 0.94 * 1024 * 1024;
      estBytes = Math.min(estBytes, capBytes);
    }

    // Never drop below realistic minimum
    return Math.max(80 * 1024, Math.min(estBytes, item.size_bytes * trimRatio * 2.2));
  }

  let toastTimer = null;
  function showToast(msg, ms = 3400) {
    el.floatingToast.textContent = msg;
    el.floatingToast.classList.remove('hidden');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      el.floatingToast.classList.add('hidden');
    }, ms);
  }

  // ==========================================================
  // Theme Switch with Circular Iris View-Transition Reveal
  // ==========================================================
  function applyTheme(theme) {
    state.theme = theme;
    document.documentElement.setAttribute('data-theme', theme);
    safeSetTheme(theme);
  }
  applyTheme(state.theme);

  function toggleThemeWithIris(clickEvent) {
    const nextTheme = state.theme === 'light' ? 'dark' : 'light';
    if (!document.startViewTransition) {
      applyTheme(nextTheme);
      return;
    }
    const rect = el.btnTheme.getBoundingClientRect();
    const x = clickEvent ? rect.left + rect.width / 2 : window.innerWidth - 28;
    const y = clickEvent ? rect.top + rect.height / 2 : 25;
    const maxR = Math.hypot(
      Math.max(x, window.innerWidth - x),
      Math.max(y, window.innerHeight - y)
    );

    const vt = document.startViewTransition(() => {
      applyTheme(nextTheme);
    });
    vt.ready.then(() => {
      document.documentElement.animate(
        {
          clipPath: [
            `circle(0px at ${x}px ${y}px)`,
            `circle(${maxR}px at ${x}px ${y}px)`,
          ],
        },
        {
          duration: 520,
          easing: 'cubic-bezier(0.22, 1, 0.36, 1)',
          pseudoElement: '::view-transition-new(root)',
        }
      );
    }).catch(() => {});
  }

  // ==========================================================
  // Liquid-Glass Spring Gliders (2D Grid + 1D Segmented Controls)
  // ==========================================================
  function moveSegGlider(container, animate = true) {
    if (!container) return;
    const glider = container.querySelector('.seg-glider');
    const active = container.querySelector('.active');
    if (!glider || !active) return;

    if (!animate) {
      glider.style.transition = 'none';
    } else {
      glider.style.transition = '';
    }
    glider.style.width = `${active.offsetWidth}px`;
    glider.style.transform = `translate3d(${active.offsetLeft}px, 0, 0)`;
    glider.style.opacity = '1';
    if (!animate) {
      void glider.offsetWidth;
      glider.style.transition = '';
    }
  }

  function moveResGlider(animate = true) {
    const active = el.resGrid.querySelector('.res-card.active');
    if (!active || !el.resGlider) return;
    if (!animate) el.resGlider.style.transition = 'none';
    else el.resGlider.style.transition = '';

    el.resGlider.style.width = `${active.offsetWidth}px`;
    el.resGlider.style.height = `${active.offsetHeight}px`;
    el.resGlider.style.transform = `translate3d(${active.offsetLeft}px, ${active.offsetTop}px, 0)`;
    el.resGlider.style.opacity = '1';
    if (!animate) {
      void el.resGlider.offsetWidth;
      el.resGlider.style.transition = '';
    }
  }

  function syncAllGliders(animate = false) {
    moveResGlider(animate);
    moveSegGlider(el.speedSeg, animate);
    moveSegGlider(el.formatSeg, animate);
    moveSegGlider(el.codecSeg, animate);
    moveSegGlider(el.targetSizeSeg, animate);
    moveSegGlider(el.parallelSeg, animate);
    moveSegGlider(el.outputModeSeg, animate);
    if (!el.settingsPopover.classList.contains('hidden')) {
      moveSegGlider(el.langSeg, animate);
    }
  }

  let resizeGliderTimer = null;
  window.addEventListener('resize', () => {
    requestAnimationFrame(() => syncAllGliders(false));
    clearTimeout(resizeGliderTimer);
    resizeGliderTimer = setTimeout(() => syncAllGliders(false), 140);
  });

  // ==========================================================
  // Real-Time Ambient Cinema Aura (Offscreen Canvas Color Sampler)
  // ==========================================================
  const auraCanvas = document.createElement('canvas');
  auraCanvas.width = 12;
  auraCanvas.height = 8;
  const auraCtx = auraCanvas.getContext('2d', { willReadFrequently: true });
  let lastAuraSampleAt = 0;

  function applyAmbientFromSource(source) {
    if (!auraCtx || !source) return;
    try {
      auraCtx.drawImage(source, 0, 0, 12, 8);
      const data = auraCtx.getImageData(0, 0, 12, 8).data;
      let lr = 0, lg = 0, lb = 0, lc = 0;
      let rr = 0, rg = 0, rb = 0, rc = 0;
      for (let y = 0; y < 8; y++) {
        for (let x = 0; x < 12; x++) {
          const i = (y * 12 + x) * 4;
          const r = data[i], g = data[i + 1], b = data[i + 2];
          if (x < 6) { lr += r; lg += g; lb += b; lc++; }
          else { rr += r; rg += g; rb += b; rc++; }
        }
      }
      const boost = (r, g, b) => {
        const avg = (r + g + b) / 3;
        const sat = 1.45;
        return [
          Math.max(20, Math.min(255, Math.round(avg + (r - avg) * sat))),
          Math.max(20, Math.min(255, Math.round(avg + (g - avg) * sat))),
          Math.max(20, Math.min(255, Math.round(avg + (b - avg) * sat))),
        ];
      };
      const [r1, g1, b1] = boost(lr / lc, lg / lc, lb / lc);
      const [r2, g2, b2] = boost(rr / rc, rg / rc, rb / rc);
      el.ambientAura.style.background =
        `radial-gradient(circle at 28% 38%, rgb(${r1},${g1},${b1}), transparent 62%), ` +
        `radial-gradient(circle at 74% 46%, rgb(${r2},${g2},${b2}), transparent 64%)`;
      el.ambientAura.classList.add('active');
    } catch {}
  }

  function sampleAmbientFromThumb(dataUrl) {
    if (!dataUrl) {
      el.ambientAura.classList.remove('active');
      return;
    }
    const img = new Image();
    img.onload = () => applyAmbientFromSource(img);
    img.src = dataUrl;
  }

  // ==========================================================
  // Rolling Numeric Dimension Odometer + Beam Impulse
  // ==========================================================
  let dimAnimRaf = 0;
  function animateTargetDims(newW, newH) {
    const startW = state.lastDstW || newW;
    const startH = state.lastDstH || newH;
    state.lastDstW = newW;
    state.lastDstH = newH;

    if (startW === newW && startH === newH) {
      el.dstDimVal.textContent = `${newW} × ${newH}`;
      return;
    }

    // Pulse arrow beam
    el.transformArrow.classList.remove('pulse');
    void el.transformArrow.offsetWidth;
    el.transformArrow.classList.add('pulse');

    cancelAnimationFrame(dimAnimRaf);
    const startTime = performance.now();
    const dur = 260;

    function tick(now) {
      const t = Math.min(1, (now - startTime) / dur);
      const ease = 1 - Math.pow(1 - t, 3);
      const cw = evenDim(startW + (newW - startW) * ease);
      const ch = evenDim(startH + (newH - startH) * ease);
      el.dstDimVal.textContent = t < 1 ? `${cw} × ${ch}` : `${newW} × ${newH}`;
      if (t < 1) {
        dimAnimRaf = requestAnimationFrame(tick);
      }
    }
    dimAnimRaf = requestAnimationFrame(tick);
  }

  // ==========================================================
  // Completion Sparkle Burst
  // ==========================================================
  function triggerCompletionCelebration() {
    el.doneCheck.classList.remove('pop');
    void el.doneCheck.offsetWidth;
    el.doneCheck.classList.add('pop');

    el.sparkleBurst.innerHTML = '';
    const colors = ['#34C759', '#0A84FF', '#5E5CE6', '#FFD60A', '#30D158', '#BF5AF2'];
    const count = 12;
    for (let i = 0; i < count; i++) {
      const dot = document.createElement('span');
      dot.className = 'sparkle-dot';
      const angle = (i / count) * Math.PI * 2 + (Math.random() - 0.5) * 0.25;
      const dist = 24 + Math.random() * 18;
      dot.style.setProperty('--tx', `${Math.cos(angle) * dist}px`);
      dot.style.setProperty('--ty', `${Math.sin(angle) * dist}px`);
      dot.style.background = colors[i % colors.length];
      dot.style.animationDelay = `${Math.random() * 0.08}s`;
      el.sparkleBurst.appendChild(dot);
    }
  }

  // ==========================================================
  // Cinematic FLIP Theater Expansion & Collapse
  // ==========================================================
  function updateTheaterMeta() {
    const item = getSelectedItem();
    if (!item) return;
    el.theaterTitle.textContent = item.name;
    const fpsStr = item.fps ? `${Math.round(item.fps)} fps` : '';
    const parts = [`${item.width} × ${item.height}`, fpsStr, formatBytes(item.size_bytes)].filter(Boolean);
    el.theaterSub.textContent = parts.join('  •  ');

    const multi = state.items.length > 1;
    el.btnTheaterPrev.classList.toggle('hidden', !multi);
    el.btnTheaterNext.classList.toggle('hidden', !multi);
  }

  function enterTheater() {
    if (state.inTheater || state.theaterAnimating || !getSelectedItem()) return;
    state.theaterAnimating = true;

    const first = el.heroPlayerWrap.getBoundingClientRect();
    el.playerSlot.style.height = `${first.height}px`;

    // Move live player to fixed cinema stage WITHOUT detaching from DOM (zero playback interruption!)
    document.body.classList.add('theater-open');
    el.heroPlayerWrap.classList.add('in-theater');
    const last = el.heroPlayerWrap.getBoundingClientRect();

    const dx = first.left - last.left;
    const dy = first.top - last.top;
    const sx = first.width / last.width;
    const sy = first.height / last.height;

    el.heroPlayerWrap.style.transition = 'none';
    el.heroPlayerWrap.style.transformOrigin = 'top left';
    el.heroPlayerWrap.style.transform = `translate3d(${dx}px, ${dy}px, 0) scale(${sx}, ${sy})`;
    void el.heroPlayerWrap.offsetWidth;

    el.theaterBackdrop.classList.add('active');
    el.theaterChrome.classList.add('active');
    updateTheaterMeta();
    el.btnFullscreen.querySelector('.ico-expand').classList.add('hidden');
    el.btnFullscreen.querySelector('.ico-shrink').classList.remove('hidden');

    el.heroPlayerWrap.style.transition = 'transform 0.48s cubic-bezier(0.16, 1, 0.3, 1), border-radius 0.45s ease';
    el.heroPlayerWrap.style.transform = 'translate3d(0, 0, 0) scale(1, 1)';

    state.inTheater = true;
    setTimeout(() => {
      el.heroPlayerWrap.style.transition = '';
      el.heroPlayerWrap.style.transform = '';
      el.heroPlayerWrap.style.transformOrigin = '';
      state.theaterAnimating = false;
    }, 490);
  }

  function exitTheater() {
    if (!state.inTheater || state.theaterAnimating) return;
    if (document.fullscreenElement) {
      document.exitFullscreen().catch(() => {});
    }
    state.theaterAnimating = true;

    const current = el.heroPlayerWrap.getBoundingClientRect();
    const target = el.playerSlot.getBoundingClientRect();

    const dx = target.left - current.left;
    const dy = target.top - current.top;
    const sx = target.width / current.width;
    const sy = target.height / current.height;

    el.theaterBackdrop.classList.remove('active');
    el.theaterChrome.classList.remove('active');
    el.heroPlayerWrap.style.transformOrigin = 'top left';
    el.heroPlayerWrap.style.transition = 'transform 0.38s cubic-bezier(0.22, 1, 0.36, 1), border-radius 0.35s ease, box-shadow 0.3s ease';
    el.heroPlayerWrap.style.transform = `translate3d(${dx}px, ${dy}px, 0) scale(${sx}, ${sy})`;
    el.heroPlayerWrap.style.boxShadow = 'none';

    el.btnFullscreen.querySelector('.ico-expand').classList.remove('hidden');
    el.btnFullscreen.querySelector('.ico-shrink').classList.add('hidden');

    setTimeout(() => {
      el.heroPlayerWrap.classList.remove('in-theater');
      document.body.classList.remove('theater-open');
      el.heroPlayerWrap.style.transition = '';
      el.heroPlayerWrap.style.transform = '';
      el.heroPlayerWrap.style.transformOrigin = '';
      el.heroPlayerWrap.style.boxShadow = '';
      el.playerSlot.style.height = '';
      state.inTheater = false;
      state.theaterAnimating = false;
    }, 390);
  }

  function stepTheaterQueue(delta) {
    if (state.items.length <= 1) return;
    const idx = state.items.findIndex((it) => it.id === state.selectedId);
    const nextIdx = (idx + delta + state.items.length) % state.items.length;
    const wasPlaying = !el.heroVideo.paused;
    el.heroVideo.classList.add('switching');
    state.selectedId = state.items[nextIdx].id;
    state.playerSourceMode = 'original';
    renderHero();
    renderQueue();
    updateTheaterMeta();
    if (wasPlaying) {
      el.heroVideo.play().catch(() => {});
    }
    setTimeout(() => el.heroVideo.classList.remove('switching'), 160);
  }

  // ==========================================================
  // Inline Apple QuickTime Video Player & Quick Trim
  // ==========================================================
  function getSelectedItem() {
    return state.items.find((it) => it.id === state.selectedId) || state.items[0] || null;
  }

  function updateSeekVisual(pct) {
    const clamped = Math.max(0, Math.min(100, pct));
    el.qtSeek.style.background = `linear-gradient(90deg, #ffffff ${clamped}%, rgba(255,255,255,0.28) ${clamped}%)`;
    el.trimPlayhead.style.left = `${clamped}%`;
  }

  function updateVolumeVisual() {
    const v = el.heroVideo.muted ? 0 : el.heroVideo.volume;
    const pct = Math.round(v * 100);
    el.qtVol.value = String(v);
    el.qtVol.style.background = `linear-gradient(90deg, #ffffff ${pct}%, rgba(255,255,255,0.28) ${pct}%)`;
    const isMuted = el.heroVideo.muted || v === 0;
    el.btnMute.querySelector('.ico-vol').classList.toggle('hidden', isMuted);
    el.btnMute.querySelector('.ico-mute').classList.toggle('hidden', !isMuted);
  }

  function syncPlayButtons() {
    const playing = !el.heroVideo.paused && !el.heroVideo.ended;
    el.heroPlayerWrap.classList.toggle('is-playing', playing);
    el.btnPlayPause.querySelector('.ico-play').classList.toggle('hidden', playing);
    el.btnPlayPause.querySelector('.ico-pause').classList.toggle('hidden', !playing);
  }

  function syncTrimUI() {
    const item = getSelectedItem();
    if (!item || !item.duration_sec || item.duration_sec <= 0.5) {
      el.trimDrawer.classList.remove('open');
      el.btnTrimToggle.classList.remove('active-trim');
      el.heroTrimBadge.classList.add('hidden');
      return;
    }
    const dur = item.duration_sec;
    const s = item.trim_start != null ? item.trim_start : 0;
    const e = item.trim_end != null ? item.trim_end : dur;
    const sPct = (s / dur) * 100;
    const ePct = (e / dur) * 100;

    el.trimInRange.value = String(Math.round((s / dur) * 1000));
    el.trimOutRange.value = String(Math.round((e / dur) * 1000));
    el.trimActiveBar.style.left = `${sPct}%`;
    el.trimActiveBar.style.width = `${Math.max(1, ePct - sPct)}%`;

    const span = Math.max(0.1, e - s);
    el.trimRangeText.textContent = `${formatDuration(s)} – ${formatDuration(e)} (${span.toFixed(1)} sn)`;

    const trimmed = itemHasTrim(item);
    el.heroTrimBadge.classList.toggle('hidden', !trimmed);
    if (trimmed) {
      el.heroTrimBadge.textContent = `✂ ${formatDuration(s)}–${formatDuration(e)}`;
    }
    el.btnTrimToggle.classList.toggle('active-trim', state.trimOpen || trimmed);
    el.trimDrawer.classList.toggle('open', state.trimOpen);
  }

  function loadPlayerForItem(item, autoplay = false) {
    if (!item) {
      el.heroVideo.pause();
      el.heroVideo.removeAttribute('src');
      el.heroVideo.removeAttribute('poster');
      el.heroVideo.load();
      state.loadedPlayerUrl = '';
      el.playerFallback.classList.add('hidden');
      el.ambientAura.classList.remove('active');
      syncPlayButtons();
      return;
    }

    const canShowConverted = Boolean(item.output_media_url);
    if (!canShowConverted) {
      state.playerSourceMode = 'original';
    }
    el.sourceSwitch.classList.toggle('hidden', !canShowConverted);
    el.sourceSwitch.querySelectorAll('.src-sw-btn').forEach((b) => {
      b.classList.toggle('active', b.dataset.src === state.playerSourceMode);
    });

    const targetUrl =
      state.playerSourceMode === 'converted' && item.output_media_url
        ? item.output_media_url
        : item.media_url;

    if (item.thumbnail_data_url) {
      el.heroVideo.poster = item.thumbnail_data_url;
      el.heroThumb.src = item.thumbnail_data_url;
      sampleAmbientFromThumb(item.thumbnail_data_url);
    } else {
      el.heroVideo.removeAttribute('poster');
    }

    if (targetUrl && targetUrl !== state.loadedPlayerUrl) {
      state.loadedPlayerUrl = targetUrl;
      el.playerFallback.classList.add('hidden');
      el.heroVideo.pause();
      el.heroVideo.src = targetUrl;
      el.heroVideo.load();
      el.qtCurrent.textContent = '00:00';
      el.qtTotal.textContent = formatDuration(item.duration_sec);
      el.qtSeek.value = '0';
      updateSeekVisual(0);
      syncPlayButtons();
    }

    if (autoplay && targetUrl) {
      el.heroVideo.play().catch(() => {});
    }
  }

  function togglePlayPause() {
    if (!state.loadedPlayerUrl || !el.playerFallback.classList.contains('hidden')) return;
    if (el.heroVideo.paused || el.heroVideo.ended) {
      const item = getSelectedItem();
      if (item && itemHasTrim(item)) {
        const s = item.trim_start || 0;
        const e = item.trim_end != null ? item.trim_end : item.duration_sec;
        if (el.heroVideo.currentTime < s || el.heroVideo.currentTime >= e - 0.08) {
          el.heroVideo.currentTime = s;
        }
      }
      el.heroVideo.play().catch(() => {});
    } else {
      el.heroVideo.pause();
    }
  }

  el.heroVideo.addEventListener('play', syncPlayButtons);
  el.heroVideo.addEventListener('pause', syncPlayButtons);
  el.heroVideo.addEventListener('ended', syncPlayButtons);

  el.heroVideo.addEventListener('loadedmetadata', () => {
    const dur = el.heroVideo.duration;
    if (isFinite(dur) && dur > 0) {
      el.qtTotal.textContent = formatDuration(dur);
    }
  });

  el.heroVideo.addEventListener('timeupdate', () => {
    const item = getSelectedItem();
    const cur = el.heroVideo.currentTime || 0;
    const dur = el.heroVideo.duration || (item?.duration_sec || 0);

    // Respect Quick Trim window during playback preview
    if (item && itemHasTrim(item) && !el.heroVideo.paused) {
      const e = item.trim_end != null ? item.trim_end : dur;
      if (cur >= e) {
        el.heroVideo.pause();
        el.heroVideo.currentTime = item.trim_start || 0;
      }
    }

    // Gently update real-time ambient color aura while playing
    const now = performance.now();
    if (!el.heroVideo.paused && now - lastAuraSampleAt > 800 && el.heroVideo.readyState >= 2) {
      lastAuraSampleAt = now;
      applyAmbientFromSource(el.heroVideo);
    }

    if (state.isSeeking) return;
    el.qtCurrent.textContent = formatDuration(cur);
    if (dur > 0 && isFinite(dur)) {
      const ratio = cur / dur;
      el.qtSeek.value = String(Math.round(ratio * 1000));
      updateSeekVisual(ratio * 100);
    }
  });

  el.heroVideo.addEventListener('error', () => {
    if (!state.loadedPlayerUrl) return;
    el.playerFallback.classList.remove('hidden');
    syncPlayButtons();
  });

  el.btnBigPlay.addEventListener('click', (e) => {
    e.stopPropagation();
    togglePlayPause();
  });

  el.heroPlayerWrap.addEventListener('click', (e) => {
    if (e.target.closest('.qt-controls') || e.target.closest('.source-switch') || e.target.closest('.player-fallback')) {
      return;
    }
    togglePlayPause();
  });

  el.heroPlayerWrap.addEventListener('dblclick', (e) => {
    if (e.target.closest('.qt-controls') || e.target.closest('.source-switch')) return;
    if (state.inTheater) exitTheater();
    else enterTheater();
  });

  el.btnPlayPause.addEventListener('click', (e) => {
    e.stopPropagation();
    togglePlayPause();
  });

  el.qtSeek.addEventListener('input', () => {
    state.isSeeking = true;
    const dur = el.heroVideo.duration || (getSelectedItem()?.duration_sec || 0);
    const ratio = Number(el.qtSeek.value) / 1000;
    updateSeekVisual(ratio * 100);
    if (dur > 0 && isFinite(dur)) {
      el.qtCurrent.textContent = formatDuration(dur * ratio);
      el.heroVideo.currentTime = dur * ratio;
    }
  });
  el.qtSeek.addEventListener('change', () => { state.isSeeking = false; });

  el.btnMute.addEventListener('click', (e) => {
    e.stopPropagation();
    el.heroVideo.muted = !el.heroVideo.muted;
    updateVolumeVisual();
  });

  el.qtVol.addEventListener('input', () => {
    const v = Number(el.qtVol.value);
    el.heroVideo.volume = v;
    el.heroVideo.muted = v === 0;
    updateVolumeVisual();
  });

  el.btnTrimToggle.addEventListener('click', (e) => {
    e.stopPropagation();
    if (state.inTheater) exitTheater();
    state.trimOpen = !state.trimOpen;
    syncTrimUI();
  });

  el.btnFullscreen.addEventListener('click', (e) => {
    e.stopPropagation();
    if (state.inTheater) exitTheater();
    else enterTheater();
  });

  el.btnTheaterClose.addEventListener('click', () => exitTheater());
  el.theaterBackdrop.addEventListener('click', (e) => {
    if (e.target === el.theaterBackdrop) exitTheater();
  });
  el.btnTheaterOsFs.addEventListener('click', () => {
    if (document.fullscreenElement) {
      document.exitFullscreen().catch(() => {});
    } else {
      el.heroPlayerWrap.requestFullscreen().catch(() => {});
    }
  });
  el.btnTheaterPrev.addEventListener('click', (e) => {
    e.stopPropagation();
    stepTheaterQueue(-1);
  });
  el.btnTheaterNext.addEventListener('click', (e) => {
    e.stopPropagation();
    stepTheaterQueue(1);
  });

  // Visual Trim Sliders
  el.trimInRange.addEventListener('input', () => {
    const item = getSelectedItem();
    if (!item || !item.duration_sec) return;
    const dur = item.duration_sec;
    const outVal = Number(el.trimOutRange.value);
    let inVal = Math.min(Number(el.trimInRange.value), outVal - 15);
    inVal = Math.max(0, inVal);
    el.trimInRange.value = String(inVal);
    item.trim_start = (inVal / 1000) * dur;
    if (item.trim_end == null) item.trim_end = dur;
    el.heroVideo.currentTime = item.trim_start;
    syncTrimUI();
    updateEstimatesOnly();
    renderQueue();
  });

  el.trimOutRange.addEventListener('input', () => {
    const item = getSelectedItem();
    if (!item || !item.duration_sec) return;
    const dur = item.duration_sec;
    const inVal = Number(el.trimInRange.value);
    let outVal = Math.max(Number(el.trimOutRange.value), inVal + 15);
    outVal = Math.min(1000, outVal);
    el.trimOutRange.value = String(outVal);
    item.trim_end = (outVal / 1000) * dur;
    if (item.trim_start == null) item.trim_start = 0;
    el.heroVideo.currentTime = item.trim_end;
    syncTrimUI();
    updateEstimatesOnly();
    renderQueue();
  });

  el.btnTrimSetIn.addEventListener('click', () => {
    const item = getSelectedItem();
    if (!item || !item.duration_sec) return;
    const cur = el.heroVideo.currentTime || 0;
    const end = item.trim_end != null ? item.trim_end : item.duration_sec;
    item.trim_start = Math.min(cur, Math.max(0, end - 0.5));
    syncTrimUI();
    updateEstimatesOnly();
    renderQueue();
  });

  el.btnTrimSetOut.addEventListener('click', () => {
    const item = getSelectedItem();
    if (!item || !item.duration_sec) return;
    const cur = el.heroVideo.currentTime || item.duration_sec;
    const start = item.trim_start || 0;
    item.trim_end = Math.max(cur, Math.min(item.duration_sec, start + 0.5));
    syncTrimUI();
    updateEstimatesOnly();
    renderQueue();
  });

  el.btnTrimReset.addEventListener('click', () => {
    const item = getSelectedItem();
    if (!item) return;
    item.trim_start = null;
    item.trim_end = null;
    syncTrimUI();
    updateEstimatesOnly();
    renderQueue();
  });

  el.sourceSwitch.addEventListener('click', (e) => {
    e.stopPropagation();
    const btn = e.target.closest('.src-sw-btn');
    if (!btn) return;
    const mode = btn.dataset.src;
    if (mode === state.playerSourceMode) return;
    const wasPlaying = !el.heroVideo.paused;
    state.playerSourceMode = mode;
    loadPlayerForItem(getSelectedItem(), wasPlaying);
  });

  el.btnOpenExternalPreview.addEventListener('click', (e) => {
    e.stopPropagation();
    const item = getSelectedItem();
    if (!item) return;
    const p =
      state.playerSourceMode === 'converted' && item.output_path
        ? item.output_path
        : item.path;
    send('open_file', { path: p });
  });

  // Keyboard shortcuts
  window.addEventListener('keydown', (e) => {
    if (e.target && ['INPUT', 'SELECT', 'TEXTAREA'].includes(e.target.tagName)) return;
    if (e.code === 'Escape' && state.inTheater) {
      e.preventDefault();
      exitTheater();
      return;
    }
    if (state.items.length === 0) return;
    if (e.code === 'Space') {
      e.preventDefault();
      togglePlayPause();
    } else if (e.code === 'KeyF') {
      e.preventDefault();
      if (state.inTheater) exitTheater();
      else enterTheater();
    } else if (e.shiftKey && e.code === 'ArrowRight') {
      e.preventDefault();
      stepTheaterQueue(1);
    } else if (e.shiftKey && e.code === 'ArrowLeft') {
      e.preventDefault();
      stepTheaterQueue(-1);
    } else if (e.code === 'ArrowRight' && isFinite(el.heroVideo.duration)) {
      e.preventDefault();
      el.heroVideo.currentTime = Math.min(el.heroVideo.duration, el.heroVideo.currentTime + 5);
    } else if (e.code === 'ArrowLeft' && isFinite(el.heroVideo.duration)) {
      e.preventDefault();
      el.heroVideo.currentTime = Math.max(0, el.heroVideo.currentTime - 5);
    }
  });

  updateVolumeVisual();
  updateSeekVisual(0);

  // ==========================================================
  // UI Rendering
  // ==========================================================
  const DEFAULT_RES_SUBS = {
    '2160': '2160p',
    '1440': '1440p',
    '1080': 'Full HD',
    '720': 'HD',
    '480': 'SD',
    custom: 'Boyut',
  };

  function updateResCardEstimates() {
    const item = getSelectedItem();
    el.resGrid.querySelectorAll('.res-card').forEach((btn) => {
      const key = btn.dataset.res;
      const subEl = btn.querySelector('.res-sub');
      if (!subEl) return;
      if (!item || key === 'custom') {
        subEl.textContent = DEFAULT_RES_SUBS[key] || '';
        return;
      }
      const est = estimateOutputBytes(item, key);
      subEl.textContent = `~${formatBytes(est)}`;
    });
  }

  function itemWillBeSkipped(item) {
    if (!item || !state.settings.skip_lower_or_equal || state.settings.resolution === 'custom') {
      return false;
    }
    const targetShort = Number(state.settings.resolution);
    const srcShort = Math.min(item.width || 0, item.height || 0);
    return srcShort > 0 && srcShort <= targetShort;
  }

  function syncSmartSkipUI() {
    const isCustom = state.settings.resolution === 'custom';
    el.smartSkipBar.classList.toggle('hidden', isCustom);
    el.smartSkipBar.classList.toggle('active', state.settings.skip_lower_or_equal);
    el.swSmartSkip.checked = state.settings.skip_lower_or_equal;

    const labelMap = { '2160': '4K', '1440': '2K', '1080': '1080p', '720': '720p', '480': '480p' };
    const rLbl = labelMap[state.settings.resolution] || `${state.settings.resolution}p`;
    el.smartSkipLabel.textContent =
      state.lang === 'en'
        ? `Auto-skip ${rLbl} and lower`
        : `${rLbl} ve altını otomatik atla`;

    const skippedCount = state.items.filter((it) => itemWillBeSkipped(it)).length;
    el.btnPruneSkipped.classList.toggle('hidden', !state.settings.skip_lower_or_equal || skippedCount === 0);
    el.skipCountLabel.textContent =
      state.lang === 'en'
        ? `${skippedCount} skipped ×`
        : `${skippedCount} atlanacak ×`;
  }

  function updateQueueTotalHeader() {
    syncSmartSkipUI();
    if (state.items.length === 0) {
      el.queueTotalSize.innerHTML = '';
      el.batchSummaryGroup.classList.add('hidden');
      return;
    }
    const totalOrig = state.items.reduce((acc, it) => acc + (it.size_bytes || 0), 0);
    const totalEst = state.items.reduce((acc, it) => {
      if (it.status === 'done' && it.output_size_bytes) return acc + it.output_size_bytes;
      if (itemWillBeSkipped(it)) return acc + (it.size_bytes || 0);
      return acc + estimateOutputBytes(it);
    }, 0);
    const diff = totalOrig - totalEst;

    el.batchSummaryGroup.classList.remove('hidden');
    const skipCnt = state.items.filter((it) => itemWillBeSkipped(it)).length;
    const activeCnt = state.items.length - skipCnt;
    el.bsCount.textContent =
      skipCnt > 0
        ? (state.lang === 'en' ? `${activeCnt} convert · ${skipCnt} skip` : `${activeCnt} iş · ${skipCnt} atla`)
        : `${state.items.length} video`;
    el.bsOrig.textContent = formatBytes(totalOrig);
    el.bsEst.textContent = `~${formatBytes(totalEst)}`;
    if (diff > 256 * 1024) {
      const pct = totalOrig > 0 ? Math.round((diff / totalOrig) * 100) : 0;
      el.bsSaved.textContent = `~${formatBytes(diff)} (%${pct})`;
      el.queueTotalSize.innerHTML =
        ` • ${formatBytes(totalOrig)} → ~${formatBytes(totalEst)}` +
        `<span class="queue-saved-badge">(-${formatBytes(diff)})</span>`;
    } else {
      el.bsSaved.textContent = '—';
      el.queueTotalSize.textContent = ` • ${formatBytes(totalOrig)}`;
    }
  }

  function updateEstimatesOnly() {
    updateResCardEstimates();
    updateQueueTotalHeader();

    const item = getSelectedItem();
    if (!item || !item.size_bytes) return;

    const orig = item.size_bytes;
    const est = estimateOutputBytes(item);
    const diff = orig - est;
    const pct = Math.round((diff / orig) * 100);
    const fillRatio = Math.max(4, Math.min(100, Math.round((est / orig) * 100)));

    el.estSrcSize.textContent = formatBytes(orig);
    el.estDstSize.textContent = state.settings.target_size_mb
      ? `≤ ${formatBytes(est)}`
      : `~${formatBytes(est)}`;

    el.savingsBadge.classList.remove('neutral', 'grow');
    el.savingsFill.classList.remove('grow');

    if (pct >= 3) {
      el.savingsBadge.textContent = `-${formatBytes(diff)} • %${pct} düşer`;
    } else if (pct <= -5) {
      el.savingsBadge.textContent = `+${formatBytes(-diff)} (%${-pct} artar)`;
      el.savingsBadge.classList.add('grow');
      el.savingsFill.classList.add('grow');
    } else {
      el.savingsBadge.textContent = 'Yaklaşık aynı boyut';
      el.savingsBadge.classList.add('neutral');
    }
    el.savingsFill.style.width = `${fillRatio}%`;
  }

  function updateResolutionHints(animateGlider = true) {
    const item = getSelectedItem();
    const srcShort = item ? Math.min(item.width, item.height) : null;

    el.resGrid.querySelectorAll('.res-card').forEach((btn) => {
      const val = btn.dataset.res;
      btn.classList.toggle('active', val === state.settings.resolution);
      if (val !== 'custom' && srcShort) {
        const target = Number(val);
        btn.classList.toggle('upscale-dim', target >= srcShort);
      } else {
        btn.classList.remove('upscale-dim');
      }
    });

    el.customResRow.classList.toggle('hidden', state.settings.resolution !== 'custom');
    moveResGlider(animateGlider);

    if (item) {
      const t = computeTargetDims(item);
      if (t.isUpscale) {
        el.resHint.textContent = 'Yükseltme (kaynaktan büyük)';
      } else if (t.isSame) {
        el.resHint.textContent = 'Kaynakla aynı çözünürlük';
      } else {
        el.resHint.textContent = 'En boy oranı otomatik korunur';
      }
    } else {
      el.resHint.textContent = 'En boy oranı korunur';
    }
  }

  function renderHero(animateDims = true) {
    const item = getSelectedItem();
    const hasItems = state.items.length > 0;
    el.dropzone.classList.toggle('hidden', hasItems);
    el.mediaView.classList.toggle('hidden', !hasItems);

    if (!item) {
      if (state.inTheater) exitTheater();
      loadPlayerForItem(null);
      syncTrimUI();
      updateResCardEstimates();
      updateResolutionHints(false);
      updateDock();
      return;
    }

    loadPlayerForItem(item, false);
    syncTrimUI();

    el.heroSrcResBadge.textContent = item.res_label || `${item.height}p`;
    el.heroDurationBadge.textContent = formatDuration(item.duration_sec);
    el.heroFilename.textContent = item.name;
    const fpsStr = item.fps ? `${Math.round(item.fps)} fps` : '';
    const codecStr = (item.video_codec || '').toUpperCase();
    const parts = [
      `${item.width} × ${item.height}`,
      fpsStr,
      codecStr,
      formatBytes(item.size_bytes),
    ].filter(Boolean);
    el.heroMetaLine.textContent = parts.join('  •  ');

    el.srcDimVal.textContent = `${item.width} × ${item.height}`;
    const target = computeTargetDims(item);
    el.targetTag.textContent = target.label;
    if (animateDims) {
      animateTargetDims(target.w, target.h);
    } else {
      state.lastDstW = target.w;
      state.lastDstH = target.h;
      el.dstDimVal.textContent = `${target.w} × ${target.h}`;
    }

    updateEstimatesOnly();
    updateResolutionHints(animateDims);
  }

  function getVisibleQueueItems() {
    const q = (state.queueFilter || '').trim().toLowerCase();
    let list = q
      ? state.items.filter((it) => it.name.toLowerCase().includes(q))
      : state.items.slice();
    if (state.queueSort === 'size_desc') {
      list.sort((a, b) => (b.size_bytes || 0) - (a.size_bytes || 0));
    } else if (state.queueSort === 'dur_desc') {
      list.sort((a, b) => (b.duration_sec || 0) - (a.duration_sec || 0));
    } else if (state.queueSort === 'name_asc') {
      list.sort((a, b) => a.name.localeCompare(b.name, 'tr'));
    }
    return list;
  }

  function renderQueue() {
    el.queueCount.textContent = String(state.items.length);
    updateQueueTotalHeader();
    el.queueTools.classList.toggle('hidden', state.items.length < 4);
    el.queueList.innerHTML = '';

    const visibleItems = getVisibleQueueItems();
    let newCount = 0;
    for (const item of visibleItems) {
      const row = document.createElement('div');
      const isNew = !state.animatedIds.has(item.id);
      const willSkip = item.status === 'skipped' || (item.status === 'queued' && itemWillBeSkipped(item));
      row.className =
        'queue-item' +
        (item.id === state.selectedId ? ' selected' : '') +
        (willSkip ? ' is-skipped' : '') +
        (isNew ? ' animate-in' : '');
      if (isNew) {
        state.animatedIds.add(item.id);
        row.style.animationDelay = `${Math.min(newCount * 28, 280)}ms`;
        newCount++;
      }
      row.dataset.id = item.id;

      const progBg = document.createElement('div');
      progBg.className = 'queue-item-progress-bg';
      progBg.style.width = item.status === 'running' ? `${Math.min(100, item.progress || 0)}%` : '0%';
      row.appendChild(progBg);

      if (item.thumbnail_data_url) {
        const img = document.createElement('img');
        img.className = 'queue-thumb';
        img.src = item.thumbnail_data_url;
        img.alt = '';
        row.appendChild(img);
      } else {
        const ph = document.createElement('div');
        ph.className = 'queue-thumb';
        row.appendChild(ph);
      }

      const info = document.createElement('div');
      info.className = 'queue-info';

      const nameRow = document.createElement('div');
      nameRow.className = 'queue-name-row';
      const name = document.createElement('div');
      name.className = 'queue-name';
      name.textContent = item.name;
      nameRow.appendChild(name);

      if (itemHasTrim(item)) {
        const trimTag = document.createElement('span');
        trimTag.className = 'queue-trim-tag';
        trimTag.textContent = `✂ ${Math.round(itemEffectiveDuration(item))}sn`;
        nameRow.appendChild(trimTag);
      }

      const sub = document.createElement('div');
      sub.className = 'queue-sub';
      if (item.status === 'done' && item.output_size_bytes) {
        const saved = item.size_bytes > 0
          ? Math.round((1 - item.output_size_bytes / item.size_bytes) * 100)
          : 0;
        const savedTxt = saved > 0 ? ` • %${saved} daha küçük` : '';
        sub.textContent = `${formatBytes(item.size_bytes)} → ${formatBytes(item.output_size_bytes)}${savedTxt}`;
      } else if (item.status === 'error' && item.error) {
        sub.textContent = item.error;
      } else {
        const t = computeTargetDims(item);
        const est = estimateOutputBytes(item);
        const pct = item.size_bytes > 0 ? Math.round(((item.size_bytes - est) / item.size_bytes) * 100) : 0;
        const dropTxt = pct >= 3 ? ` (-%${pct})` : '';
        sub.textContent = `${item.width}×${item.height} → ${t.w}×${t.h}  •  ${formatBytes(item.size_bytes)} → ~${formatBytes(est)}${dropTxt}`;
      }
      info.appendChild(nameRow);
      info.appendChild(sub);
      row.appendChild(info);

      const statusWrap = document.createElement('div');
      statusWrap.className = 'queue-status';

      const pill = document.createElement('span');
      const pillStatus =
        item.status === 'queued' && itemWillBeSkipped(item) ? 'skipped' : item.status;
      pill.className = `status-pill ${pillStatus}`;
      if (pillStatus === 'skipped') {
        pill.textContent =
          item.status === 'skipped'
            ? (state.lang === 'en' ? 'Skipped' : 'Atlandı')
            : (state.lang === 'en' ? 'Skip' : 'Atlanacak');
      } else if (item.status === 'queued') pill.textContent = state.lang === 'en' ? 'Ready' : 'Hazır';
      else if (item.status === 'running') pill.textContent = `%${Math.round(item.progress || 0)}`;
      else if (item.status === 'done') pill.textContent = `${(item.elapsed_sec || 0).toFixed(1)}s ✓`;
      else if (item.status === 'error') pill.textContent = state.lang === 'en' ? 'Error' : 'Hata';
      statusWrap.appendChild(pill);

      if (item.status === 'done' && item.output_path) {
        const revealBtn = document.createElement('button');
        revealBtn.className = 'queue-item-btn';
        revealBtn.title = 'Klasörde Göster';
        revealBtn.innerHTML = `<svg viewBox="0 0 18 18" fill="none"><path d="M2.5 5.2C2.5 4.4 3.1 3.8 3.9 3.8H6.9L8.3 5.2H14.1C14.9 5.2 15.5 5.8 15.5 6.6V12.9C15.5 13.7 14.9 14.3 14.1 14.3H3.9C3.1 14.3 2.5 13.7 2.5 12.9V5.2Z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>`;
        revealBtn.addEventListener('click', (e) => {
          e.stopPropagation();
          send('reveal_file', { path: item.output_path });
        });
        statusWrap.appendChild(revealBtn);
      }

      if (!state.converting) {
        const rmBtn = document.createElement('button');
        rmBtn.className = 'queue-item-btn remove';
        rmBtn.title = 'Kuyruktan Kaldır';
        rmBtn.innerHTML = `<svg viewBox="0 0 16 16" fill="none"><path d="M4.5 4.5L11.5 11.5M11.5 4.5L4.5 11.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>`;
        rmBtn.addEventListener('click', (e) => {
          e.stopPropagation();
          removeItemAnimated(item.id, row);
        });
        statusWrap.appendChild(rmBtn);
      }

      row.appendChild(statusWrap);
      row.addEventListener('click', () => {
        if (state.selectedId !== item.id) {
          state.selectedId = item.id;
          state.playerSourceMode = 'original';
          renderHero(true);
          renderQueue();
        }
      });

      el.queueList.appendChild(row);
    }

    if (!state.converting) {
      const addRow = document.createElement('button');
      addRow.className = 'queue-drop-row';
      addRow.innerHTML = `<svg viewBox="0 0 18 18" fill="none"><path d="M9 3.5V14.5M3.5 9H14.5" stroke="currentColor" stroke-width="1.75" stroke-linecap="round"/></svg><span>Daha fazla video ekle veya buraya sürükle</span>`;
      addRow.addEventListener('click', () => send('pick_files'));
      el.queueList.appendChild(addRow);
    }

    updateDock();
  }

  function updateDock() {
    const totalCount = state.items.length;
    if (state.converting) {
      el.dockIdle.classList.add('hidden');
      el.dockRunning.classList.remove('hidden');
      el.dockDone.classList.add('hidden');
      return;
    }

    const queuedItems = state.items.filter(
      (it) => it.status !== 'done' && it.status !== 'skipped' && !itemWillBeSkipped(it)
    );
    const allDone =
      totalCount > 0 &&
      queuedItems.length === 0 &&
      state.items.some((it) => it.status === 'done') &&
      state.lastCompletedPath;

    if (allDone) {
      el.dockIdle.classList.add('hidden');
      el.dockRunning.classList.add('hidden');
      el.dockDone.classList.remove('hidden');
      return;
    }

    el.dockIdle.classList.remove('hidden');
    el.dockRunning.classList.add('hidden');
    el.dockDone.classList.add('hidden');

    const countToRun = queuedItems.length;
    el.btnConvert.disabled = countToRun === 0 || !state.system.has_ffmpeg;
    const isEn = state.lang === 'en';
    const verb =
      state.settings.output_mode === 'replace'
        ? (isEn ? 'Replace' : 'Değiştir')
        : (isEn ? 'Convert' : 'Dönüştür');
    if (totalCount === 0) {
      el.btnConvertLabel.textContent = verb;
    } else if (countToRun === 0) {
      el.btnConvertLabel.textContent = isEn ? 'All videos skipped' : 'Tümü atlandı (≤ hedef)';
    } else if (countToRun === 1) {
      const t = computeTargetDims(queuedItems[0]);
      el.btnConvertLabel.textContent = isEn
        ? `${verb} to ${t.label}`
        : `${t.label} Olarak ${verb}`;
    } else {
      const t = computeTargetDims(queuedItems[0]);
      const pTag = state.settings.parallel_jobs > 1 ? ` (${state.settings.parallel_jobs}x)` : '';
      el.btnConvertLabel.textContent = isEn
        ? `${verb} ${countToRun} Videos → ${t.label}${pTag}`
        : `${countToRun} Videoyu ${t.label} ${verb}${pTag}`;
    }
  }

  function resetDoneStateOnSettingChange() {
    if (state.converting) return;
    let changed = false;
    for (const item of state.items) {
      if (item.status === 'done' || item.status === 'error' || item.status === 'skipped') {
        item.status = 'queued';
        item.progress = 0;
        item.error = null;
        changed = true;
      }
    }
    if (changed) {
      state.lastCompletedPath = null;
      state.lastCompletedId = null;
      renderQueue();
    } else {
      updateDock();
    }
  }

  function removeItemAnimated(id, rowEl) {
    if (rowEl) {
      rowEl.classList.add('removing');
      setTimeout(() => finalizeRemoveItem(id), 210);
    } else {
      finalizeRemoveItem(id);
    }
  }

  function finalizeRemoveItem(id) {
    state.items = state.items.filter((it) => it.id !== id);
    state.animatedIds.delete(id);
    if (state.selectedId === id) {
      state.selectedId = state.items[0] ? state.items[0].id : null;
      state.playerSourceMode = 'original';
    }
    if (state.items.length === 0) {
      state.lastCompletedPath = null;
      state.lastCompletedId = null;
      state.trimOpen = false;
    }
    send('remove_item', { id });
    renderHero(false);
    renderQueue();
  }

  // ==========================================================
  // Event Listeners
  // ==========================================================

  el.titlebar.addEventListener('mousedown', (e) => {
    if (e.button !== 0) return;
    if (e.target.closest('button')) return;
    if (e.detail === 2) send('win_toggle_maximize');
    else send('win_drag');
  });

  el.btnClose.addEventListener('click', () => send('win_close'));
  el.btnMin.addEventListener('click', () => send('win_minimize'));
  el.btnMax.addEventListener('click', () => send('win_toggle_maximize'));
  el.btnAddTop.addEventListener('click', () => send('pick_files'));
  el.btnAddFolderTop.addEventListener('click', () => send('pick_folder'));
  el.btnPickEmpty.addEventListener('click', (e) => { e.stopPropagation(); send('pick_files'); });
  el.btnPickFolderEmpty.addEventListener('click', (e) => { e.stopPropagation(); send('pick_folder'); });
  el.dropzone.addEventListener('click', () => send('pick_files'));
  el.btnAddMore.addEventListener('click', () => send('pick_files'));
  el.btnAddFolderMore.addEventListener('click', () => send('pick_folder'));

  el.queueSearch.addEventListener('input', () => {
    state.queueFilter = el.queueSearch.value;
    renderQueue();
  });

  el.queueSort.addEventListener('change', () => {
    state.queueSort = el.queueSort.value;
    renderQueue();
  });

  el.btnClearQueue.addEventListener('click', () => {
    if (state.converting) return;
    state.items = [];
    state.animatedIds.clear();
    state.queueFilter = '';
    el.queueSearch.value = '';
    state.selectedId = null;
    state.lastCompletedPath = null;
    state.lastCompletedId = null;
    state.playerSourceMode = 'original';
    state.trimOpen = false;
    send('clear_queue');
    renderHero(false);
    renderQueue();
  });

  el.btnTheme.addEventListener('click', (e) => toggleThemeWithIris(e));

  // Resolution cards (2D Spring Glider)
  el.resGrid.addEventListener('click', (e) => {
    const btn = e.target.closest('.res-card');
    if (!btn || state.converting) return;
    state.settings.resolution = btn.dataset.res;
    resetDoneStateOnSettingChange();
    renderHero(true);
    renderQueue();
  });

  [el.customW, el.customH].forEach((inp) => {
    inp.addEventListener('input', () => {
      state.settings.custom_width = Number(el.customW.value) || 1920;
      state.settings.custom_height = Number(el.customH.value) || 1080;
      resetDoneStateOnSettingChange();
      renderHero(true);
      renderQueue();
    });
  });

  // Speed segmented control
  const speedHints = {
    turbo: 'GPU ile maksimum hız (NVENC Turbo)',
    balanced: 'Hız ve netlik arasında ideal denge',
    quality: 'En keskin detay ve verimli sıkıştırma',
  };
  el.speedSeg.addEventListener('click', (e) => {
    const btn = e.target.closest('.seg-btn');
    if (!btn || state.converting) return;
    state.settings.speed = btn.dataset.val;
    el.speedSeg.querySelectorAll('.seg-btn').forEach((b) => b.classList.toggle('active', b === btn));
    moveSegGlider(el.speedSeg, true);
    el.speedHint.textContent = speedHints[state.settings.speed] || '';
    updateEstimatesOnly();
    resetDoneStateOnSettingChange();
    renderQueue();
  });

  // Format segmented control
  el.formatSeg.addEventListener('click', (e) => {
    const btn = e.target.closest('.mini-seg-btn');
    if (!btn || state.converting) return;
    state.settings.format = btn.dataset.val;
    el.formatSeg.querySelectorAll('.mini-seg-btn').forEach((b) => b.classList.toggle('active', b === btn));
    moveSegGlider(el.formatSeg, true);
    resetDoneStateOnSettingChange();
  });

  // Codec segmented control
  const codecSubs = {
    h264: 'En hızlı & tüm cihazlarda açılır',
    hevc: 'Apple uyumlu, %40 daha küçük dosya',
    av1: 'Yeni nesil maksimum sıkıştırma',
  };
  el.codecSeg.addEventListener('click', (e) => {
    const btn = e.target.closest('.mini-seg-btn');
    if (!btn || state.converting) return;
    state.settings.codec = btn.dataset.val;
    el.codecSeg.querySelectorAll('.mini-seg-btn').forEach((b) => b.classList.toggle('active', b === btn));
    moveSegGlider(el.codecSeg, true);
    el.codecSub.textContent = codecSubs[state.settings.codec] || '';
    updateEstimatesOnly();
    resetDoneStateOnSettingChange();
    renderQueue();
  });

  // Target File Size (Discord / WhatsApp) segmented control
  const targetSizeSubs = {
    auto: 'Otomatik kalite',
    '10': 'Discord ücretsiz 10 MB sınırı',
    '25': 'Discord / e-posta 25 MB',
    '50': 'Discord Nitro / paylaşım 50 MB',
  };
  el.targetSizeSeg.addEventListener('click', (e) => {
    const btn = e.target.closest('.mini-seg-btn');
    if (!btn || state.converting) return;
    const val = btn.dataset.val;
    state.settings.target_size_mb = val === 'auto' ? null : Number(val);
    el.targetSizeSeg.querySelectorAll('.mini-seg-btn').forEach((b) => b.classList.toggle('active', b === btn));
    moveSegGlider(el.targetSizeSeg, true);
    el.targetSizeSub.textContent = targetSizeSubs[val] || '';
    updateEstimatesOnly();
    resetDoneStateOnSettingChange();
    renderQueue();
  });

  el.fpsSelect.addEventListener('change', () => {
    state.settings.fps = el.fpsSelect.value;
    updateEstimatesOnly();
    resetDoneStateOnSettingChange();
    renderQueue();
  });

  el.btnMuteToggle.addEventListener('click', () => {
    if (state.converting) return;
    state.settings.mute_audio = !state.settings.mute_audio;
    const m = state.settings.mute_audio;
    el.btnMuteToggle.classList.toggle('muted', m);
    el.btnMuteToggle.querySelector('.aud-on').classList.toggle('hidden', m);
    el.btnMuteToggle.querySelector('.aud-off').classList.toggle('hidden', !m);
    el.audioToggleLabel.textContent = m ? 'Sessiz' : 'Sesli';
    updateEstimatesOnly();
    resetDoneStateOnSettingChange();
    renderQueue();
  });

  el.encoderSelect.addEventListener('change', () => {
    state.settings.encoder = el.encoderSelect.value;
    resetDoneStateOnSettingChange();
  });

  // Smart Skip Toggle & Prune Skipped
  el.swSmartSkip.addEventListener('change', () => {
    if (state.converting) {
      el.swSmartSkip.checked = state.settings.skip_lower_or_equal;
      return;
    }
    state.settings.skip_lower_or_equal = el.swSmartSkip.checked;
    resetDoneStateOnSettingChange();
    updateEstimatesOnly();
    renderQueue();
  });

  el.btnPruneSkipped.addEventListener('click', () => {
    if (state.converting) return;
    const toRemove = state.items.filter((it) => itemWillBeSkipped(it));
    if (toRemove.length === 0) return;
    for (const it of toRemove) {
      send('remove_item', { id: it.id });
      state.animatedIds.delete(it.id);
    }
    state.items = state.items.filter((it) => !itemWillBeSkipped(it));
    if (!state.items.some((it) => it.id === state.selectedId)) {
      state.selectedId = state.items[0] ? state.items[0].id : null;
    }
    showToast(
      state.lang === 'en'
        ? `Removed ${toRemove.length} skipped video(s) from queue.`
        : `${toRemove.length} video kuyruktan çıkarıldı.`
    );
    renderHero(false);
    renderQueue();
  });

  // Parallel GPU Jobs (1x / 2x / 3x)
  el.parallelSeg.addEventListener('click', (e) => {
    const btn = e.target.closest('.mini-seg-btn');
    if (!btn || state.converting) return;
    const n = Number(btn.dataset.val) || 1;
    state.settings.parallel_jobs = n;
    el.parallelSeg.querySelectorAll('.mini-seg-btn').forEach((b) => b.classList.toggle('active', b === btn));
    moveSegGlider(el.parallelSeg, true);
    el.encoderSub.textContent =
      n === 1
        ? (state.lang === 'en' ? 'Single video at a time' : 'Tek seferde 1 video')
        : (state.lang === 'en' ? `${n}x concurrent GPU jobs` : `Aynı anda ${n} video paralel`);
    updateDock();
  });

  // Apple Control-Center Settings Popover (Windows Integration & Language)
  el.btnSettings.addEventListener('click', (e) => {
    e.stopPropagation();
    const opening = el.settingsPopover.classList.contains('hidden');
    el.settingsPopover.classList.toggle('hidden', !opening);
    if (opening) {
      requestAnimationFrame(() => moveSegGlider(el.langSeg, false));
    }
  });

  document.addEventListener('click', (e) => {
    if (
      !el.settingsPopover.classList.contains('hidden') &&
      !e.target.closest('#settingsPopover') &&
      !e.target.closest('#btnSettings')
    ) {
      el.settingsPopover.classList.add('hidden');
    }
  });

  // Bilingual TR / EN Dictionary
  const I18N = {
    tr: {
      add_video: 'Video Ekle',
      folder: 'Klasör',
      win_settings_title: 'Sistem & Tercihler',
      lang_label: 'Dil / Language',
      lang_sub: 'Arayüz dili',
      desktop_shortcut: 'Masaüstü Kısayolu',
      desktop_shortcut_sub: 'Masaüstüne Prism simgesi ekle',
      context_menu: 'Sağ Tık Menüsü',
      context_menu_sub: 'Video & klasörlerde "Prism ile Dönüştür"',
      ffmpeg_missing_short: 'FFmpeg kurulu değil',
      ffmpeg_onboard_desc: 'Dönüştürme motoru (FFmpeg) bu bilgisayarda bulunamadı.',
      install_ffmpeg_btn: 'FFmpeg Kur (WinGet)',
      engine_parallel: 'Motor & Paralel',
      width: 'Genişlik',
      height: 'Yükseklik',
    },
    en: {
      add_video: 'Add Videos',
      folder: 'Folder',
      win_settings_title: 'System & Preferences',
      lang_label: 'Language / Dil',
      lang_sub: 'Interface language',
      desktop_shortcut: 'Desktop Shortcut',
      desktop_shortcut_sub: 'Add Prism icon to Desktop',
      context_menu: 'Right-Click Menu',
      context_menu_sub: '"Convert with Prism" on videos & folders',
      ffmpeg_missing_short: 'FFmpeg not installed',
      ffmpeg_onboard_desc: 'FFmpeg encoding engine was not found on this PC.',
      install_ffmpeg_btn: 'Install FFmpeg (WinGet)',
      engine_parallel: 'Engine & Parallel',
      width: 'Width',
      height: 'Height',
    },
  };

  function applyLanguage(lang, animate = false) {
    state.lang = lang === 'en' ? 'en' : 'tr';
    safeSetLang(state.lang);
    document.documentElement.lang = state.lang;

    const dict = I18N[state.lang];
    document.querySelectorAll('[data-i18n]').forEach((node) => {
      const k = node.getAttribute('data-i18n');
      if (dict[k]) node.textContent = dict[k];
    });

    // Update main UI copy for full bilingual experience
    const isEn = state.lang === 'en';
    document.querySelector('.dropzone-title').textContent = isEn
      ? 'Drop Your Videos Here'
      : 'Videolarınızı Buraya Bırakın';
    document.querySelector('.dropzone-desc').textContent = isEn
      ? 'Drop single or multiple 4K/2K videos or an entire folder to preview, trim, and convert at full GPU speed.'
      : 'Tek veya birden çok 4K/2K videoyu ya da bir klasörü sürükleyin; anında izleyip kırpın ve saniyeler içinde dönüştürün.';
    el.btnPickEmpty.querySelector('span').textContent = isEn ? 'Select Videos' : 'Videoları Seç';
    el.btnPickFolderEmpty.querySelector('span').textContent = isEn ? 'Add Folder' : 'Klasör Ekle';
    el.queueSearch.placeholder = isEn ? 'Search videos…' : 'Videolarda ara…';
    el.btnRevealDone.textContent = isEn ? 'Show in Folder' : 'Klasörde Göster';
    el.btnWatchDone.textContent = isEn ? 'Watch Here' : 'Burada İzle';
    el.btnCancel.textContent = isEn ? 'Cancel' : 'İptal Et';

    el.langSeg.querySelectorAll('.mini-seg-btn').forEach((b) => {
      b.classList.toggle('active', b.dataset.val === state.lang);
    });
    if (!el.settingsPopover.classList.contains('hidden')) {
      moveSegGlider(el.langSeg, animate);
    }

    syncSmartSkipUI();
    renderQueue();
    updateDock();
  }

  el.langSeg.addEventListener('click', (e) => {
    const btn = e.target.closest('.mini-seg-btn');
    if (!btn) return;
    applyLanguage(btn.dataset.val, true);
  });

  el.swDesktopShortcut.addEventListener('change', () => {
    send('toggle_desktop_shortcut', { enable: el.swDesktopShortcut.checked });
  });

  el.swContextMenu.addEventListener('change', () => {
    const label = state.lang === 'en' ? 'Convert with Prism' : 'Prism ile Dönüştür';
    send('toggle_context_menu', { enable: el.swContextMenu.checked, label });
  });

  [el.btnInstallFfmpegPop, el.btnInstallFfmpegMain].forEach((btn) => {
    btn.addEventListener('click', () => send('install_ffmpeg'));
  });

  el.outputModeSeg.addEventListener('click', (e) => {
    const btn = e.target.closest('.mini-seg-btn');
    if (!btn || state.converting) return;
    const mode = btn.dataset.val;
    state.settings.output_mode = mode;
    el.outputModeSeg.querySelectorAll('.mini-seg-btn').forEach((b) => b.classList.toggle('active', b === btn));
    moveSegGlider(el.outputModeSeg, true);
    const isReplace = mode === 'replace';
    el.outputModeSub.textContent = isReplace
      ? 'Orijinal dosya güvenle değiştirilir'
      : 'Orijinal dosya korunur';
    el.outputModeSub.classList.toggle('warn', isReplace);
    el.outputDirDivider.classList.toggle('hidden', isReplace);
    el.outputDirRow.classList.toggle('hidden', isReplace);
    resetDoneStateOnSettingChange();
    updateDock();
  });

  el.btnPickDir.addEventListener('click', () => send('pick_output_dir'));
  el.btnResetDir.addEventListener('click', () => {
    state.settings.output_dir = null;
    el.outputDirLabel.textContent = 'Kaynak klasörüyle aynı';
    el.outputDirLabel.title = '';
    el.btnResetDir.classList.add('hidden');
    send('reset_output_dir');
  });

  // Convert / Cancel / Reveal / Watch Converted Inline
  el.btnConvert.addEventListener('click', () => {
    if (state.converting || state.items.length === 0) return;
    if (state.inTheater) exitTheater();
    el.heroVideo.pause();
    if (state.settings.output_mode === 'replace') {
      el.heroVideo.removeAttribute('src');
      el.heroVideo.load();
      state.loadedPlayerUrl = '';
    }

    const toConvert = state.items.filter(
      (it) => it.status !== 'done' && it.status !== 'skipped'
    );
    const batch = toConvert.length > 0 ? toConvert : state.items;
    const expectedRun = batch.filter((it) => !itemWillBeSkipped(it)).length;
    if (expectedRun === 0) {
      showToast(
        state.lang === 'en'
          ? 'All queued videos are skipped by the resolution filter.'
          : 'Tüm videolar akıllı filtre nedeniyle atlanıyor.'
      );
      return;
    }

    state.converting = true;
    state.batchTotal = expectedRun;
    state.batchDone = 0;
    state.batchWorkers = state.settings.parallel_jobs || 1;
    state.activeWorkers.clear();

    for (const item of batch) {
      item.status = 'queued';
      item.progress = 0;
      item.error = null;
    }
    el.progPct.textContent = '0%';
    el.progFill.style.width = '0%';
    el.progSpeed.textContent = state.lang === 'en' ? 'Starting…' : 'Başlatılıyor…';
    el.progFps.textContent = '-- fps';
    el.progEta.textContent = state.lang === 'en' ? 'Preparing…' : 'Hazırlanıyor…';
    renderQueue();
    send('start_convert', {
      items: batch.map((it) => ({
        id: it.id,
        path: it.path,
        width: it.width,
        height: it.height,
        duration_sec: it.duration_sec,
        audio_codec: it.audio_codec,
        video_codec: it.video_codec,
        trim_start: itemHasTrim(it) ? (it.trim_start || 0) : null,
        trim_end: itemHasTrim(it) ? (it.trim_end != null ? it.trim_end : it.duration_sec) : null,
      })),
      settings: state.settings,
    });
  });

  el.btnCancel.addEventListener('click', () => send('cancel_convert'));

  el.btnRevealDone.addEventListener('click', () => {
    const sel = getSelectedItem();
    const p = (sel && sel.output_path) || state.lastCompletedPath;
    if (p) send('reveal_file', { path: p });
  });

  el.btnWatchDone.addEventListener('click', () => {
    const sel = getSelectedItem();
    const targetItem =
      (sel && (sel.output_media_url || (sel.replaced && sel.media_url)) && sel) ||
      state.items.find((it) => it.id === state.lastCompletedId) ||
      state.items.find((it) => it.output_media_url || it.replaced);
    if (targetItem && (targetItem.output_media_url || targetItem.media_url)) {
      state.selectedId = targetItem.id;
      state.playerSourceMode = targetItem.output_media_url ? 'converted' : 'original';
      renderHero(false);
      renderQueue();
      loadPlayerForItem(targetItem, true);
    } else if (state.lastCompletedPath) {
      send('open_file', { path: state.lastCompletedPath });
    }
  });

  window.addEventListener('dragover', (e) => e.preventDefault());
  window.addEventListener('drop', (e) => e.preventDefault());

  // ==========================================================
  // Events Received from Rust
  // ==========================================================
  window.__PRISM_EVENT__ = function (ev) {
    if (!ev || !ev.type) return;

    switch (ev.type) {
      case 'open_theater_preview': {
        enterTheater();
        break;
      }

      case 'system_info': {
        state.system = ev;
        el.hwDot.className = 'hw-dot';
        el.popFfmpegBox.classList.toggle('hidden', Boolean(ev.has_ffmpeg));
        el.ffmpegOnboard.classList.toggle('hidden', Boolean(ev.has_ffmpeg));

        if (!ev.has_ffmpeg) {
          el.hwDot.classList.add('error');
          el.hwText.textContent = state.lang === 'en' ? 'FFmpeg not found' : 'FFmpeg bulunamadı';
        } else if (ev.best_encoder === 'nvenc') {
          el.hwDot.classList.add('gpu-ready');
          const gpuShort = (ev.gpu_name || 'NVIDIA GPU')
            .replace(/NVIDIA GeForce\s+/i, '')
            .replace(/\s+Laptop GPU/i, '');
          el.hwText.textContent = `NVENC GPU • ${gpuShort}`;
        } else if (ev.best_encoder === 'qsv') {
          el.hwDot.classList.add('gpu-ready');
          const gpuShort = ev.gpu_name ? ev.gpu_name.replace(/Intel\(R\)\s*/i, '') : 'Intel QuickSync';
          el.hwText.textContent = `QSV GPU • ${gpuShort}`;
        } else if (ev.best_encoder === 'amf') {
          el.hwDot.classList.add('gpu-ready');
          const gpuShort = ev.gpu_name ? ev.gpu_name.replace(/AMD\s*/i, '') : 'AMD AMF';
          el.hwText.textContent = `AMF GPU • ${gpuShort}`;
        } else {
          el.hwDot.classList.add('cpu-only');
          el.hwText.textContent = state.lang === 'en' ? 'Multi-Core CPU' : 'CPU Çok Çekirdekli';
          // Auto-set 1x parallel for CPU-only PCs
          state.settings.parallel_jobs = 1;
          el.parallelSeg.querySelectorAll('.mini-seg-btn').forEach((b) => {
            b.classList.toggle('active', b.dataset.val === '1');
          });
          moveSegGlider(el.parallelSeg, false);
        }

        el.encoderSelect.innerHTML = '';
        const optAuto = document.createElement('option');
        optAuto.value = 'auto';
        optAuto.textContent =
          ev.best_encoder === 'nvenc'
            ? 'Otomatik (NVENC)'
            : ev.best_encoder === 'qsv'
            ? 'Otomatik (Intel QSV)'
            : ev.best_encoder === 'amf'
            ? 'Otomatik (AMD AMF)'
            : 'Otomatik (CPU)';
        el.encoderSelect.appendChild(optAuto);

        if (ev.encoders && ev.encoders.includes('nvenc')) {
          const o = document.createElement('option');
          o.value = 'nvenc';
          o.textContent = 'NVIDIA NVENC';
          el.encoderSelect.appendChild(o);
        }
        if (ev.encoders && ev.encoders.includes('qsv')) {
          const o = document.createElement('option');
          o.value = 'qsv';
          o.textContent = 'Intel QuickSync';
          el.encoderSelect.appendChild(o);
        }
        if (ev.encoders && ev.encoders.includes('amf')) {
          const o = document.createElement('option');
          o.value = 'amf';
          o.textContent = 'AMD AMF';
          el.encoderSelect.appendChild(o);
        }
        const optCpu = document.createElement('option');
        optCpu.value = 'cpu';
        optCpu.textContent = 'CPU (Yazılım)';
        el.encoderSelect.appendChild(optCpu);
        updateDock();
        break;
      }

      case 'drag_hover': {
        el.dragOverlay.classList.toggle('active', Boolean(ev.active));
        break;
      }

      case 'files_probing': {
        if (ev.count > 0) {
          el.probingText.textContent =
            ev.count === 1 ? 'Video analiz ediliyor…' : `${ev.count} video analiz ediliyor…`;
          el.probingToast.classList.remove('hidden');
        } else {
          el.probingToast.classList.add('hidden');
        }
        break;
      }

      case 'file_added': {
        const item = ev.item;
        if (!item) break;
        if (state.items.some((x) => x.path.toLowerCase() === item.path.toLowerCase())) {
          showToast(`"${item.name}" zaten kuyrukta.`);
          break;
        }
        item.status = 'queued';
        item.progress = 0;

        if (state.items.length === 0) {
          const shortSide = Math.min(item.width || 0, item.height || 0);
          if (shortSide >= 1440) {
            state.settings.resolution = '1080';
          } else if (shortSide >= 1080) {
            state.settings.resolution = '720';
          } else if (shortSide >= 720) {
            state.settings.resolution = '480';
          }
          state.selectedId = item.id;
          state.playerSourceMode = 'original';
        }

        state.items.push(item);
        renderHero(false);
        renderQueue();
        break;
      }

      case 'file_error': {
        showToast(`${ev.name || 'Dosya'}: ${ev.error || 'Okunamadı'}`, 4500);
        break;
      }

      case 'output_dir_changed': {
        state.settings.output_dir = ev.dir || null;
        if (ev.dir) {
          const parts = ev.dir.replace(/\\/g, '/').split('/').filter(Boolean);
          el.outputDirLabel.textContent = parts.slice(-2).join(' / ') || ev.dir;
          el.outputDirLabel.title = ev.dir;
          el.btnResetDir.classList.remove('hidden');
        } else {
          el.outputDirLabel.textContent = 'Kaynak klasörüyle aynı';
          el.outputDirLabel.title = '';
          el.btnResetDir.classList.add('hidden');
        }
        break;
      }

      case 'integration_status': {
        el.swDesktopShortcut.checked = Boolean(ev.has_desktop_shortcut);
        el.swContextMenu.checked = Boolean(ev.has_context_menu);
        if (ev.action === 'desktop_shortcut') {
          if (ev.ok) {
            showToast(
              ev.has_desktop_shortcut
                ? (state.lang === 'en' ? 'Desktop shortcut created.' : 'Masaüstü kısayolu oluşturuldu.')
                : (state.lang === 'en' ? 'Desktop shortcut removed.' : 'Masaüstü kısayolu kaldırıldı.')
            );
          } else if (ev.error) {
            showToast(`Hata: ${ev.error}`, 5000);
          }
        } else if (ev.action === 'context_menu') {
          if (ev.ok) {
            showToast(
              ev.has_context_menu
                ? (state.lang === 'en' ? 'Right-click menu added to Windows Explorer.' : 'Windows sağ tık menüsü eklendi ("Prism ile Dönüştür").')
                : (state.lang === 'en' ? 'Right-click menu removed.' : 'Windows sağ tık menüsü kaldırıldı.')
            );
          } else if (ev.error) {
            showToast(`Hata: ${ev.error}`, 5000);
          }
        }
        break;
      }

      case 'ffmpeg_install_state': {
        const busy = Boolean(ev.installing);
        [el.btnInstallFfmpegPop, el.btnInstallFfmpegMain].forEach((b) => {
          b.disabled = busy;
          b.textContent = busy
            ? (state.lang === 'en' ? 'Installing FFmpeg…' : 'FFmpeg Kuruluyor…')
            : (state.lang === 'en' ? 'Install FFmpeg (WinGet)' : 'FFmpeg Kur (WinGet)');
        });
        if (!busy) {
          if (ev.ok) {
            showToast(state.lang === 'en' ? 'FFmpeg installed and ready!' : 'FFmpeg kuruldu ve kullanıma hazır!', 4500);
          } else {
            showToast(ev.error || 'FFmpeg kurulumu tamamlanamadı.', 5500);
          }
        }
        break;
      }

      case 'convert_item_skipped': {
        const item = state.items.find((x) => x.id === ev.item_id);
        if (item) {
          item.status = 'skipped';
          item.progress = 0;
        }
        renderQueue();
        break;
      }

      case 'convert_started': {
        const item = state.items.find((x) => x.id === ev.item_id);
        state.batchTotal = ev.batch_total || state.batchTotal || 1;
        state.batchWorkers = ev.workers || 1;
        state.activeWorkers.set(ev.item_id, {
          percent: 0,
          speed: 0,
          fps: 0,
          eta_sec: null,
          encoder_label: ev.encoder_label || 'GPU',
          name: item ? item.name : '',
        });

        if (item) {
          item.status = 'running';
          item.progress = 0;
          if (state.batchWorkers === 1) {
            state.selectedId = item.id;
            state.playerSourceMode = 'original';
          }
        }

        const activeCnt = state.activeWorkers.size;
        if (state.batchWorkers > 1 && state.batchTotal > 1) {
          el.progTitle.textContent =
            state.lang === 'en'
              ? `[${state.batchDone}/${state.batchTotal}] • ${activeCnt} parallel (${ev.encoder_label || 'GPU'})`
              : `[${state.batchDone}/${state.batchTotal}] • ${activeCnt} paralel (${ev.encoder_label || 'GPU'})`;
        } else if (item) {
          const prefix = state.batchTotal > 1 ? `[${ev.batch_index}/${state.batchTotal}] ` : '';
          el.progTitle.textContent = `${prefix}${item.name} (${ev.encoder_label || 'GPU'})`;
        }

        if (state.batchWorkers === 1) renderHero(false);
        renderQueue();
        const activeRow = el.queueList.querySelector(`.queue-item[data-id="${ev.item_id}"]`);
        if (activeRow) activeRow.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
        break;
      }

      case 'convert_progress': {
        const item = state.items.find((x) => x.id === ev.item_id);
        const pct = Math.max(0, Math.min(99.5, ev.percent || 0));
        if (item) {
          item.progress = pct;
          const row = el.queueList.querySelector(`.queue-item[data-id="${item.id}"]`);
          if (row) {
            const bg = row.querySelector('.queue-item-progress-bg');
            if (bg) bg.style.width = `${pct}%`;
            const pill = row.querySelector('.status-pill');
            if (pill) pill.textContent = `%${Math.round(pct)}`;
          }
        }

        const slot = state.activeWorkers.get(ev.item_id) || {};
        slot.percent = pct;
        slot.speed = ev.speed || 0;
        slot.fps = ev.fps || 0;
        slot.eta_sec = ev.eta_sec;
        state.activeWorkers.set(ev.item_id, slot);

        // Aggregate live telemetry cleanly across 1x / 2x / 3x parallel workers
        let sumPct = 0;
        let totalSpeed = 0;
        let totalFps = 0;
        let maxEta = null;
        for (const w of state.activeWorkers.values()) {
          sumPct += (w.percent || 0) / 100;
          totalSpeed += w.speed || 0;
          totalFps += w.fps || 0;
          if (w.eta_sec != null && isFinite(w.eta_sec)) {
            maxEta = maxEta == null ? w.eta_sec : Math.max(maxEta, w.eta_sec);
          }
        }

        const overallPct =
          state.batchTotal > 1
            ? Math.min(99.5, ((state.batchDone + sumPct) / state.batchTotal) * 100)
            : pct;

        el.progPct.textContent = `%${Math.round(overallPct)}`;
        el.progFill.style.width = `${overallPct}%`;
        const speedWord = state.batchWorkers > 1
          ? (state.lang === 'en' ? 'total' : 'toplam')
          : (state.lang === 'en' ? 'speed' : 'hız');
        el.progSpeed.textContent = totalSpeed > 0 ? `${totalSpeed.toFixed(1)}x ${speedWord}` : '…';
        el.progFps.textContent = totalFps > 0 ? `${Math.round(totalFps)} fps` : '-- fps';
        el.progEta.textContent = formatEta(maxEta);
        break;
      }

      case 'convert_item_done': {
        state.activeWorkers.delete(ev.item_id);
        state.batchDone += 1;
        const item = state.items.find((x) => x.id === ev.item_id);
        if (item) {
          item.status = 'done';
          item.progress = 100;
          item.output_path = ev.output_path;
          item.output_size_bytes = ev.output_size_bytes;
          item.elapsed_sec = ev.elapsed_sec;
          item.replaced = Boolean(ev.replaced);
          if (ev.replaced) {
            item.path = ev.output_path;
            item.media_url = ev.output_media_url || item.media_url;
            item.output_media_url = null;
            if (ev.target_w && ev.target_h) {
              item.width = ev.target_w;
              item.height = ev.target_h;
              const short = Math.min(ev.target_w, ev.target_h);
              item.res_label =
                short >= 2160 ? '4K UHD' :
                short >= 1440 ? '2K QHD' :
                short >= 1080 ? '1080p HD' :
                short >= 720 ? '720p HD' :
                short >= 480 ? '480p SD' : `${short}p`;
            }
          } else {
            item.output_media_url = ev.output_media_url || null;
          }
          state.lastCompletedId = item.id;
          state.lastCompletedPath = ev.output_path;
        }
        if (state.batchWorkers > 1 && state.batchTotal > 1) {
          el.progTitle.textContent =
            state.lang === 'en'
              ? `[${state.batchDone}/${state.batchTotal}] • ${state.activeWorkers.size} parallel`
              : `[${state.batchDone}/${state.batchTotal}] • ${state.activeWorkers.size} paralel`;
        }
        if (item && item.id === state.selectedId) renderHero(false);
        renderQueue();
        break;
      }

      case 'convert_item_error': {
        state.activeWorkers.delete(ev.item_id);
        const item = state.items.find((x) => x.id === ev.item_id);
        if (item) {
          item.status = 'error';
          item.error = ev.error || 'Dönüştürme hatası';
        }
        showToast(`Hata: ${ev.error || 'Dönüştürme başarısız'}`, 5000);
        renderQueue();
        break;
      }

      case 'convert_all_done': {
        state.converting = false;
        state.activeWorkers.clear();
        if (ev.cancelled) {
          for (const it of state.items) {
            if (it.status === 'running') {
              it.status = 'queued';
              it.progress = 0;
            }
          }
          showToast(state.lang === 'en' ? 'Conversion cancelled.' : 'Dönüştürme iptal edildi.');
        } else if (ev.completed > 0) {
          const totalTime = (ev.total_elapsed_sec || 0).toFixed(1);
          const doneItems = state.items.filter((x) => x.status === 'done');
          const origBytes = doneItems.reduce((a, b) => a + (b.size_bytes || 0), 0);
          const outBytes = doneItems.reduce((a, b) => a + (b.output_size_bytes || 0), 0);
          const savedBytes = Math.max(0, origBytes - outBytes);
          const savedPct = origBytes > 0 ? Math.round((savedBytes / origBytes) * 100) : 0;
          const skipTxt =
            ev.skipped > 0
              ? (state.lang === 'en' ? ` • ${ev.skipped} skipped` : ` • ${ev.skipped} atlandı`)
              : '';

          el.doneTitle.textContent =
            state.lang === 'en'
              ? (ev.completed === 1 ? 'Conversion Complete' : `${ev.completed} Videos Converted`)
              : (ev.completed === 1 ? 'Dönüştürme Tamamlandı' : `${ev.completed} Video Dönüştürüldü`);
          el.doneSub.textContent =
            savedPct > 0
              ? `${totalTime}s • ${formatBytes(savedBytes)} ${state.lang === 'en' ? 'saved' : 'yer açıldı'} (%${savedPct})${skipTxt}`
              : `${totalTime}s • ${formatBytes(outBytes)}${skipTxt}`;
          renderHero(false);
          renderQueue();
          updateDock();
          triggerCompletionCelebration();
          break;
        }
        renderHero(false);
        renderQueue();
        updateDock();
        break;
      }
    }
  };

  // Apply initial auto-detected / saved language & position all spring gliders
  applyLanguage(state.lang, false);
  requestAnimationFrame(() => {
    syncAllGliders(false);
    setTimeout(() => syncAllGliders(false), 120);
  });

  send('init');
})();
