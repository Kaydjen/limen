'use strict';
/* ==========================================================================================
   0. CONSTANTS
   ========================================================================================== */
const K = {
  gap: 8,
  radius: 26,
  brOffset: 72,
  strip: 12,
  dragStart: 4,
  centerSnap: 12,
  clickGuard: 350,
  anim: 220,
  ease: 'cubic-bezier(.2,.8,.2,1)',
  fade: 130,
  preview:  { w: 140, h1: 44, h2: 66, gap: 26 },
  expanded: { w: 216, h: 284, gap: 8, ring: 168 },
  slide: 70,
  delays: { dwell: 150, previewHide: 400, expandedHide: 1000 },
  calledHold: 5000,
  tip: { delay: 400, warm: 300, gap: 5, edge: 4, over: 32 },
  timer: {
    defMain: 25 * 60, defSecond: 5 * 60, presets: [5, 15, 25],
    maxSec: 24 * 3600 - 1, addSec: 300, minLeft: 5, turn: { h: 3600, m: 60, s: 5 },
  },
  volume: { def: 60, step: 10 },
  row: { fade: 120, closeMs: 400, openW: 68, openH: 48, btn: 36, off: 28, step: 42, reach: 10, openMs: 80, dotMs: 60, testChimeMs: 1200, testBeepMs: 2000, liveMs: 15 },
  sound: {
    rate: 48000, peak: 0.95,
    chime: { notes: [[784, 0], [1046.5, 0.16]], over: [1, 0.35, 0.15], attack: 0.01, tau: 0.4, drive: 1.2, len: 1.2, fade: 0.08 },
    beeps: { cycle: 1, count: 4, beep: 0.08, gap: 0.045, freq: 2000, ramp: 0.004, harmonics: [[1, 1], [3, 1 / 3], [5, 1 / 5], [7, 1 / 7]] },
    minRmsDb: -6,
  },
  repeat: { everyMs: 30000, max: 5, factor: 0.6, minRealMs: 3000 },
  storeKey: 'limen.preview.v2',
  colors: {
    glass: '#000000',
    t1: '#f4f4f4', t2: '#dedede', t3: '#8a8a8a', t4: '#5a5a5a',
    accent: '#e5383b', accentLow: '#9c2a2d',
    order: ['#f4f4f4', '#cfcfcf', '#a8a8a8', '#8a8a8a', '#747474', '#585858'],
    onDark: { ink: '#ffffff', dim: '#a6a6a6' },
  },
  mixed: { minContrast: 3 },
};

/* ==========================================================================================
   1. CORE
   ========================================================================================== */
const Core = (() => {
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const IDS = ['main', 'second'];
  const idle = armed => ({ kind: 'idle', armed, base: armed, ack: false, total: armed, deadline: 0, leftMs: 0, endedAt: 0 });

  function init(o = {}) {
    return {
      cd: { main: idle(o.armedMain || K.timer.defMain), second: idle(o.armedSecond || K.timer.defSecond) },
      vol: { main: o.volMain ?? K.volume.def, second: o.volSecond ?? K.volume.def },
      muted: { main: !!o.mutedMain, second: !!o.mutedSecond },
      pinned: !!o.pinned,
      repeat: null,
      nonstop: { main: !!o.nonstopMain, second: !!o.nonstopSecond },
      gamesOnce: o.gamesOnce ?? true,
      game: false,
      hushed: false,
    };
  }
  const remainingMs = (c, now) =>
    c.kind === 'running' ? Math.max(0, c.deadline - now)
    : c.kind === 'paused' ? c.leftMs
    : c.kind === 'idle' ? c.armed * 1000 : 0;
  const remaining = (c, now) => Math.ceil(remainingMs(c, now) / 1000 - 1e-9);
  const effVol = (s, id) => (s.muted[id] ? 0 : s.vol[id]);
  const active = c => c.kind === 'running' || c.kind === 'paused';
  const finishedIds = s => IDS.filter(i => s.cd[i].kind === 'finished').sort((a, b) => s.cd[a].endedAt - s.cd[b].endedAt || (a === 'main' ? -1 : 1));
  const waitingIds = s => finishedIds(s).filter(i => !s.cd[i].ack);
  const rings = (s, i) => s.cd[i].kind === 'finished' && !s.cd[i].ack && s.nonstop[i] && !s.game && !s.hushed;
  const alarm = s => Math.max(0, ...IDS.filter(i => rings(s, i)).map(i => effVol(s, i)));
  const repeatGap = speed => Math.max(K.repeat.minRealMs, K.repeat.everyMs / speed) * speed;

  function update(s0, msg, now) {
    const fx = [];
    const s = { ...s0, cd: { ...s0.cd }, vol: { ...s0.vol }, muted: { ...s0.muted }, nonstop: { ...s0.nonstop } };
    const id = msg.id, c = id ? s.cd[id] : null;
    const set = patch => { s.cd[id] = { ...s.cd[id], ...patch }; };
    const run = (secs, total) => set({ kind: 'running', deadline: now + secs * 1000, total: total ?? secs, leftMs: 0 });
    const endRepeatIfDone = () => { if (!waitingIds(s).length) s.repeat = null; };
    let quiet = false;
    const ended = i => {
      s.hushed = false;
      if (!rings(s, i)) fx.push({ t: 'chime', kind: 'finish', vol: effVol(s, i), id: i });
      fx.push({ t: 'finished', id: i });
    };

    switch (msg.t) {
      case 'start':
        if (c.kind !== 'idle') break;
        { const secs = msg.secs ?? c.armed;
          if (secs < 1) break;
          run(secs); set({ armed: secs, base: secs }); }
        break;
      case 'pause':  if (c.kind === 'running') set({ kind: 'paused', leftMs: remainingMs(c, now), deadline: 0 }); break;
      case 'resume': if (c.kind === 'paused') set({ kind: 'running', deadline: now + c.leftMs }); break;
      case 'add5':
        if (c.kind === 'running') set({ deadline: c.deadline + K.timer.addSec * 1000, total: c.total + K.timer.addSec });
        else if (c.kind === 'paused') set({ leftMs: c.leftMs + K.timer.addSec * 1000, total: c.total + K.timer.addSec });
        break;
      case 'reset': if (active(c)) set({ kind: 'idle', deadline: 0, leftMs: 0 }); break;
      case 'arm': if (c.kind === 'idle') set({ armed: clamp(msg.secs, 0, K.timer.maxSec) }); break;
      case 'wheelLeft':
        if (active(c)) {
          const nl = remainingMs(c, now) + msg.secs * 1000;
          if (nl < K.timer.minLeft * 1000 || nl > K.timer.maxSec * 1000) break;
          if (c.kind === 'running') set({ deadline: now + nl, total: c.total + msg.secs });
          else set({ leftMs: nl, total: c.total + msg.secs });
        } else if (c.kind === 'finished' && msg.secs > 0) { run(msg.secs, c.total + msg.secs); endRepeatIfDone(); }
        break;
      case 'next': if (c.kind === 'finished' && c.base >= 1) {
          run(c.base); endRepeatIfDone();
        } break;
      case 'plus5': if (c.kind === 'finished') { run(K.timer.addSec); endRepeatIfDone(); } break;
      case 'dismiss': if (c.kind === 'finished') { set({ kind: 'idle' }); endRepeatIfDone(); } break;
      case 'ack': if (c.kind === 'finished') { set({ ack: true }); endRepeatIfDone(); } break;
      case 'vol': s.vol[id] = clamp(s.vol[id] + msg.dir * K.volume.step, 0, 100); s.muted[id] = false; break;
      case 'mode': s.nonstop[id] = !s.nonstop[id]; break;
      case 'gamesOnce': s.gamesOnce = !!msg.on; break;
      case 'game': s.game = !!msg.on; break;
      case 'hush':
        if (IDS.some(i => s.cd[i].kind === 'finished' && !s.cd[i].ack && s.nonstop[i])) {
          s.hushed = true;
          if (s.repeat) s.repeat = { ...s.repeat, next: now + s.repeat.gap };
        }
        break;
      case 'mute': s.muted[id] = !s.muted[id]; break;
      case 'pin': s.pinned = msg.on; break;
      case 'resetAll': return { state: init({}), fx: [{ t: 'cleared' }] };
      case 'tick': {
        for (const i of IDS) {
          const ci = s.cd[i];
          if (ci.kind === 'running' && now >= ci.deadline) {
            s.cd[i] = { ...ci, kind: 'finished', ack: false, endedAt: now, deadline: 0, leftMs: 0 };
            ended(i);
            const g = repeatGap(msg.speed || 1);
            s.repeat = { n: 0, gap: g, next: now + g };
          }
        }
        const fin = waitingIds(s);
        if (s.repeat && fin.length && now >= s.repeat.next && s.repeat.n < K.repeat.max) {
          if (IDS.some(i => rings(s, i)) || (s.game && s.gamesOnce)) {
            s.repeat = { ...s.repeat, next: now + s.repeat.gap }; quiet = true;
          } else {
            const v = Math.max(...fin.map(i => effVol(s, i)));
            fx.push({ t: 'chime', kind: 'repeat', vol: v * K.repeat.factor, ids: fin });
            s.repeat = { ...s.repeat, n: s.repeat.n + 1, next: now + s.repeat.gap };
          }
        }
        if (s.repeat && !fin.length) s.repeat = null;
        if (!fx.length && !quiet) return { state: s0, fx };
        break;
      }
    }
    return { state: s, fx };
  }
  return { init, update, remaining, remainingMs, effVol, active, finishedIds, waitingIds, rings, alarm, IDS };
})();

/* ==========================================================================================
   2. GEOMETRY + PANEL STATE MACHINE
   ========================================================================================== */
const PLACES = {
  br: { edge: 'bottom', anchor: 'end', offset: K.brOffset }, bc: { edge: 'bottom', anchor: 'center', offset: 0 },
  tc: { edge: 'top', anchor: 'center', offset: 0 }, le: { edge: 'left', anchor: 'center', offset: 0 }, ri: { edge: 'right', anchor: 'center', offset: 0 },
};
const Geo = {
  W: () => innerWidth, H: () => innerHeight,
  along: (p, len, total) => (p.anchor === 'start' ? p.offset : p.anchor === 'end' ? total - p.offset - len : Math.max(total / 2, p.edge === 'top' || p.edge === 'bottom' ? 2 * K.gap + 1.5 * K.expanded.w : 0) - len / 2),   // in a narrow window the settings card still fits on the left
  rect(p, { w, h, gap }) {
    const W = Geo.W(), H = Geo.H(), side = p.edge === 'left' || p.edge === 'right';
    const fx = p.edge === 'left' ? gap : p.edge === 'right' ? W - gap - w : Geo.along(p, w, W);
    const fy = side ? Geo.along(p, h, H) : p.edge === 'top' ? gap : H - gap - h;
    const x = Math.round(Math.min(Math.max(fx, K.gap), W - K.gap - w)), y = Math.round(Math.min(Math.max(fy, K.gap), H - K.gap - h));
    return { x, y, w, h, left: x, top: y };
  },
  region(p, r) {
    const b = { x0: r.x, x1: r.x + r.w, y0: r.y, y1: r.y + r.h };
    return { ...b, ...{ bottom: { y1: Geo.H() }, top: { y0: 0 }, left: { x0: 0 }, right: { x1: Geo.W() } }[p.edge] };
  },
  edge(p) {
    const W = Geo.W(), H = Geo.H(), b = { x0: 0, x1: W, y0: 0, y1: H };
    return { ...b, ...{ bottom: { y0: H - K.strip }, top: { y1: K.strip }, left: { x1: K.strip }, right: { x0: W - K.strip } }[p.edge] };
  },
  strip(p) {
    const r = Geo.rect(p, { w: K.preview.w, h: K.preview.h1, gap: K.preview.gap }), e = Geo.edge(p);
    return p.edge === 'bottom' || p.edge === 'top' ? { ...e, x0: r.x, x1: r.x + r.w } : { ...e, y0: r.y, y1: r.y + r.h };
  },
  snap(r) {
    const W = Geo.W(), H = Geo.H();
    const [edge] = [['bottom', H - r.y - r.h], ['top', r.y], ['left', r.x], ['right', W - r.x - r.w]].reduce((m, e) => (e[1] < m[1] ? e : m));
    const flat = edge === 'bottom' || edge === 'top', start = flat ? r.x : r.y, len = flat ? r.w : r.h, total = flat ? W : H, end = total - start - len;
    if (Math.abs(start + len / 2 - total / 2) <= K.centerSnap) return { edge, anchor: 'center', offset: 0 };
    return start < end ? { edge, anchor: 'start', offset: Math.round(Math.max(0, start)) } : { edge, anchor: 'end', offset: Math.round(Math.max(0, end)) };
  },
  slide: p => ({ bottom: `translateY(${K.slide}px)`, top: `translateY(${-K.slide}px)`, left: `translateX(${-K.slide}px)`, right: `translateX(${K.slide}px)` }[p.edge]),
  inside: (b, p) => p && p.x >= b.x0 && p.x < b.x1 && p.y >= b.y0 && p.y < b.y1,
};

const PanelSM = {
  create: () => ({ vis: 'hidden', dwellAt: null, leaveAt: null, stripCancel: false, edgeReady: false, holdUntil: null, wasGame: false, wasCovered: false }),

  holdOpen: env => env.pinned() || env.pending(),
  inEdge: env => Geo.inside(Geo.edge(env.place()), env.pointer()),
  inStrip: env => Geo.inside(Geo.strip(env.place()), env.pointer()),
  blocked: env => env.game() || env.film(),
  hiddenByCover: env => PanelSM.blocked(env) && env.pinned() && !env.pending(),
  setVis(sm, env, vis) {
    if (sm.vis === vis) return;
    sm.vis = vis; sm.leaveAt = null; sm.dwellAt = null; sm.edgeReady = false; sm.holdUntil = null;
    if (vis === 'hidden') sm.stripCancel = PanelSM.inEdge(env);
    PanelSM.reeval(sm, env);
    env.changed();
  },
  inRegion(sm, env) {
    return Geo.inside(Geo.region(env.place(), env.rect(sm.vis)), env.pointer()) || (sm.vis === 'expanded' && env.beside());
  },
  delayFor: (sm, env) => (sm.vis === 'expanded' ? env.delays.expandedHide : env.delays.previewHide),

  reeval(sm, env, real = performance.now()) {
    if (sm.holdUntil != null && real >= sm.holdUntil) sm.holdUntil = null;
    if (sm.vis === 'hidden') {
      if (!PanelSM.inEdge(env)) { sm.stripCancel = false; sm.dwellAt = null; sm.edgeReady = false; }
      else if (PanelSM.blocked(env)) { sm.dwellAt = null; sm.edgeReady = false; }
      else if (!sm.stripCancel) {
        if (env.buttons()) { sm.stripCancel = true; sm.dwellAt = null; sm.edgeReady = false; }
        else if (sm.edgeReady) { if (PanelSM.inStrip(env)) PanelSM.setVis(sm, env, 'preview'); }
        else if (sm.dwellAt == null) sm.dwellAt = real + env.delays.dwell;
      }
      return;
    }
    if (PanelSM.inRegion(sm, env)) { sm.holdUntil = null; app.found = true; }
    const needsTimer = sm.vis === 'expanded' || !PanelSM.holdOpen(env);
    if (PanelSM.inRegion(sm, env) || !needsTimer || env.typing() || sm.holdUntil != null) sm.leaveAt = null;
    else if (sm.leaveAt == null) sm.leaveAt = real + PanelSM.delayFor(sm, env);
  },
  onPointer(sm, env) { PanelSM.reeval(sm, env); },
  onDown(sm, env) {
    if (sm.vis === 'hidden') {
      if (PanelSM.inEdge(env)) { sm.stripCancel = true; sm.dwellAt = null; sm.edgeReady = false; }
      return;
    }
    if (sm.vis === 'expanded' && !PanelSM.inRegion(sm, env)) PanelSM.close(sm, env);
  },
  close(sm, env) {
    if (sm.vis === 'expanded') PanelSM.setVis(sm, env, PanelSM.holdOpen(env) ? 'preview' : 'hidden');
    else if (sm.vis === 'preview' && !PanelSM.holdOpen(env)) PanelSM.setVis(sm, env, 'hidden');
  },
  onTimer(sm, env, real) {
    if (sm.holdUntil != null && real >= sm.holdUntil) { sm.holdUntil = null; PanelSM.reeval(sm, env, real); }
    if (sm.dwellAt != null && real >= sm.dwellAt) {
      sm.dwellAt = null;
      if (!PanelSM.blocked(env) && !env.buttons() && !sm.stripCancel && PanelSM.inEdge(env)) {
        if (PanelSM.inStrip(env)) PanelSM.setVis(sm, env, 'preview'); else sm.edgeReady = true;
      }
    }
    if (sm.leaveAt != null && real >= sm.leaveAt) { sm.leaveAt = null; PanelSM.close(sm, env); }
  },
  expand(sm, env) { if (sm.vis === 'preview') PanelSM.setVis(sm, env, 'expanded'); },
  onFinished(sm, env) { if (!env.game() && sm.vis === 'hidden') PanelSM.setVis(sm, env, 'preview'); },
  call(sm, env) {
    if (sm.vis !== 'hidden' || env.game()) return;
    PanelSM.setVis(sm, env, 'preview'); PanelSM.hold(sm, env);
  },
  hold(sm, env) { if (!PanelSM.inRegion(sm, env)) { sm.holdUntil = performance.now() + K.calledHold; PanelSM.reeval(sm, env); } },
  onFront(sm, env) {
    const cover = PanelSM.blocked(env), leftGame = sm.wasGame && !env.game(), started = !sm.wasCovered && cover, ended = sm.wasCovered && !cover;
    sm.wasGame = env.game(); sm.wasCovered = cover;
    if (env.game()) { PanelSM.setVis(sm, env, 'hidden'); return; }
    if (started && PanelSM.hiddenByCover(env) && sm.vis === 'preview') PanelSM.setVis(sm, env, 'hidden');
    else if ((leftGame || ended) && PanelSM.holdOpen(env) && !PanelSM.hiddenByCover(env) && sm.vis === 'hidden') PanelSM.setVis(sm, env, 'preview');
  },
};

/* ==========================================================================================
   3. APP: clock, store, sound, pointer, glue
   ========================================================================================== */
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];

const Store = {
  load() { try { return JSON.parse(localStorage.getItem(K.storeKey)) || {}; } catch (e) { return {}; } },
  save(o) { try { localStorage.setItem(K.storeKey, JSON.stringify(o)); } catch (e) { /* ignore */ } },
};

const Presets = {
  key: 'limen.preview.presets.v1', at: null, from: null, saved: K.timer.presets.map(m => m * 60),
  get secs() { return Presets.saved; },
  ok: v => Number.isInteger(v) && v >= 1 && v <= K.timer.maxSec,
  load() {
    try { const a = JSON.parse(localStorage.getItem(Presets.key)); if (Array.isArray(a) && a.length === 3 && a.every(Presets.ok)) Presets.saved = a; } catch (e) { /* defaults */ }
  },
  set(a) {
    Presets.saved = a; if (a.every(Presets.ok)) try { localStorage.setItem(Presets.key, JSON.stringify(a)); } catch (e) { /* ignore */ }
  },
  parts: v => [Math.floor(v / 3600), Math.floor(v / 60) % 60, v % 60],
  unit() {
    const used = new Set(Presets.secs.flatMap(v => Presets.parts(v).map((n, k) => (n ? COLS[k] : '')).filter(Boolean)));
    return used.size > 1 ? null : [...used][0] || 'm';
  },
  face(v, unit) {
    if (unit) return Presets.parts(v)[COLS.indexOf(unit)] + (unit === 'm' ? '' : `<small>${unit}</small>`);
    return Presets.parts(v).map(n => `<b${n ? '' : ' class="z"'}>${String(n).padStart(2, '0')}</b>`).join('<i>:</i>');
  },
  words(v) {
    const p = Presets.parts(v);
    if (!p[0] && !p[2]) return `Set ${p[1]} minute${p[1] === 1 ? '' : 's'}`;
    return 'Set ' + p.map((n, k) => (n ? n + [' h', ' min', ' s'][k] : '')).filter(Boolean).join(' ');
  },
  open(i) {
    Presets.close(); Picker.commit(); Tip.reset(true);
    const c = app.core.cd[app.view]; if (c.kind !== 'idle') return;
    Presets.at = i; Presets.from = { secs: Presets.secs[i], id: app.view, chosen: c.armed === Presets.secs[i] };
    Picker.jump();
    render();
  },
  close() {
    if (Presets.at != null) Picker.commit();
    const i = Presets.at, f = Presets.from; if (i == null) return;
    Presets.at = Presets.from = null;
    if (!Presets.secs[i]) {
      Presets.set(Presets.secs.map((o, k) => (k === i ? f.secs : o)));
      const c = app.core.cd[f.id]; if (f.chosen && c.kind === 'idle' && c.armed === 0) dispatch({ t: 'arm', id: f.id, secs: f.secs });
    }
    render();
  },
  put(v) {
    v = Math.min(v, K.timer.maxSec);
    Presets.set(Presets.secs.map((o, k) => (k === Presets.at ? v : o)));
    if (Presets.from.chosen) dispatch({ t: 'arm', id: Presets.from.id, secs: v }); else render();
  },
  def: i => K.timer.presets[i] * 60,
  reset() {
    const i = Presets.at; if (i == null) return;
    Presets.parts(Presets.def(i)).forEach((n, k) => {
      const c = COLS[k], z = Picker.size[c], r = Picker.reel[c], at = Math.round(r.to), d = Picker.mod(n - at, z);
      r.to = at + (d > z / 2 ? d - z : d);
    });
    Presets.put(Presets.def(i)); Picker.run();
  },
  render(idle) {
    const i = idle ? Presets.at : null, pop = $('#pop');
    pop.classList.toggle('open', i != null); if (i == null) return;
    pop.style.setProperty('--tail', 100 + (i - 1) * 69 + 'px');
    const b = $('#popReset'); setCls(b, Presets.secs[i] === Presets.def(i) ? 'none' : ''); b.dataset.tip = Presets.words(Presets.def(i)).replace('Set', 'Reset to');
  },
};
Presets.load();

const Clock = {
  now() { return Date.now(); },
};

/* ---- audio samples: 48 kHz, 16-bit mono ---- */
const Samples = (() => {
  const S = K.sound, R = S.rate;
  const finish = o => {
    let m = 0; for (const v of o) m = Math.max(m, Math.abs(v));
    for (let i = 0; i < o.length; i++) o[i] = Math.round(o[i] / m * S.peak * 32767) / 32767;
    return o;
  };
  const chime = () => {
    const c = S.chime, n = Math.round(c.len * R), o = new Float32Array(n);
    for (const [f, d] of c.notes) for (let i = Math.round(d * R); i < n; i++) {
      const t = i / R - d; let v = 0;
      c.over.forEach((a, k) => { v += a * Math.sin(2 * Math.PI * f * (k + 1) * t); });
      o[i] += Math.min(1, t / c.attack) * Math.exp(-t / c.tau) * v;
    }
    for (let i = 0; i < n; i++) o[i] = Math.tanh(c.drive * o[i]);
    const fn = Math.round(c.fade * R); for (let i = 0; i < fn; i++) o[n - 1 - i] *= 0.5 - 0.5 * Math.cos(Math.PI * i / fn);
    return finish(o);
  };
  const beeps = () => {
    const b = S.beeps, o = new Float32Array(Math.round(b.cycle * R));
    for (let k = 0; k < b.count; k++) {
      const st = k * (b.beep + b.gap);
      for (let i = Math.round(st * R); i < Math.round((st + b.beep) * R); i++) {
        const t = i / R - st; let v = 0;
        b.harmonics.forEach(([h, a]) => { v += a * Math.sin(2 * Math.PI * b.freq * h * t); });
        o[i] = Math.min(1, t / b.ramp, (b.beep - t) / b.ramp) * v;
      }
    }
    return finish(o);
  };
  let made = null;
  return { get: () => made || (made = { chime: chime(), beeps: beeps() }) };
})();

const Sound = {
  ctx: null, bufs: {}, alarmVol: 0, alarmVoice: null,
  unlock() {
    try {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!this.ctx && AC) this.ctx = new AC();
      if (this.ctx && this.ctx.state === 'suspended') this.ctx.resume().catch(() => {});
    } catch (e) { /* audio blocked: stay silent */ }
  },
  voice(kind, vol, loop) {
    if (!this.ctx) return null;
    try {
      const x = this.ctx, smp = Samples.get()[kind];
      let buf = this.bufs[kind];
      if (!buf) { buf = this.bufs[kind] = x.createBuffer(1, smp.length, K.sound.rate); buf.copyToChannel(smp, 0); }
      const src = x.createBufferSource(), g = x.createGain();
      src.buffer = buf; src.loop = loop; g.gain.value = vol / 100;
      src.connect(g).connect(x.destination); src.start(x.currentTime + 0.02);
      return {
        set: v => { try { g.gain.setTargetAtTime(v / 100, x.currentTime, K.row.liveMs / 1000); } catch (e) { /* ignore */ } },
        stop: () => { try { g.gain.setTargetAtTime(0, x.currentTime, 0.004); src.stop(x.currentTime + 0.04); } catch (e) { /* ignore */ } },
      };
    } catch (e) { return null; }
  },
  chime(vol) {
    if (vol <= 0) return;
    this.voice('chime', vol, false);
  },
  alarm(v) {
    if (v > 0 && !this.alarmVol) {
      Test.stop();
      this.alarmVoice = this.voice('beeps', v, true);
    } else if (v > 0) { if (this.alarmVoice) this.alarmVoice.set(v); }
    else if (this.alarmVol) { if (this.alarmVoice) this.alarmVoice.stop(); this.alarmVoice = null; }
    this.alarmVol = v;
  },
};
['mousedown', 'keydown', 'touchstart'].forEach(ev => addEventListener(ev, () => Sound.unlock(), true));

/* ---- app state ---- */
const app = {
  found: false,
  core: null, view: 'main', edit: null, place: PLACES.br, game: false, film: false, autostart: false, guardUntil: 0,
  delays: { ...K.delays },
};
const sm = PanelSM.create();

const Test = {
  cur: null,
  on: () => !!Test.cur && performance.now() < Test.cur.until,
  stop() { if (Test.cur && Test.cur.voice) Test.cur.voice.stop(); Test.cur = null; },
  start(id) {
    const s = app.core, level = s.vol[id], non = s.nonstop[id];
    if (level <= 0) return;
    Test.cur = { id, until: performance.now() + (non ? K.row.testBeepMs : K.row.testChimeMs), voice: Sound.voice(non ? 'beeps' : 'chime', level, non) };
  },
  tick() { if (Test.cur && performance.now() >= Test.cur.until) Test.stop(); },
  live() { if (Test.cur && Test.cur.voice) Test.cur.voice.set(app.core.vol[app.view]); },
};
const ptr = { x: -1, y: -1, known: false, clamped: false, buttons: 0 };

function persist() {
  const s = app.core;
  Store.save({ volMain: s.vol.main, volSecond: s.vol.second, mutedMain: s.muted.main,
    mutedSecond: s.muted.second, armedMain: s.cd.main.armed, armedSecond: s.cd.second.armed,
    nonstopMain: s.nonstop.main, nonstopSecond: s.nonstop.second, gamesOnce: s.gamesOnce, place: app.place });
}
const pending = () => Core.waitingIds(app.core).length > 0;

const env = {
  place: () => app.place,
  pointer: () => (ptr.known ? ptr : null),
  buttons: () => ptr.buttons,
  pinned: () => app.core.pinned,
  pending,
  game: () => app.game,
  film: () => app.film,
  typing: () => !!app.edit || !!(Picker.drag && Picker.drag.moved) || PanelDrag.moved || Look.on || Tray.isOpen(),
  delays: app.delays,
  rect: vis => Geo.rect(app.place, sizeFor(vis === 'expanded' ? 'ex' : 'pv')),
  beside: () => (row.open && Arc.holds()) || Look.holds() || Tray.holds(),
  changed: () => {
    if (sm.vis !== 'expanded') { Tip.reset(true); Picker.commit(); Presets.close(); Look.close(); }
    if (sm.vis !== 'expanded') for (const id of Core.finishedIds(app.core)) if (app.core.cd[id].ack) dispatch({ t: 'dismiss', id });
    render();
  },
};

function dispatch(msg) {
  const before = app.core;
  const { state, fx } = Core.update(app.core, msg, Clock.now());
  app.core = state;
  for (const f of fx) {
    if (f.t === 'chime') Sound.chime(f.vol);
    else if (f.t === 'finished') {
      if (sm.vis !== 'hidden') app.guardUntil = performance.now() + K.clickGuard;
      PanelSM.onFinished(sm, env);
    }
    else if (f.t === 'cleared') Test.stop();
  }
  if (msg.t === 'pin' || msg.t === 'dismiss' || msg.t === 'next' || msg.t === 'wheelLeft' || msg.t === 'ack' || msg.t === 'resetAll') PanelSM.reeval(sm, env);
  Sound.alarm(Core.alarm(state));
  if (msg.t === 'vol') Test.live();
  if (state !== before) persist();
  render();
}

/* ---- sound arc ---- */
const row = { open: false, closeAt: null, view: 'main' };
const Arc = {
  ids: ['bellBtn', 'modeBtn', 'testBtn'], at: [], mir: false, key: '',
  layout() {
    const g = Geo.rect(app.place, K.expanded), z = K.row, need = z.off + z.btn / 2 + 2, left = g.x >= need && !Look.takesLeft(), top = g.y >= need + (left ? 0 : K.tip.over), R = K.radius;
    const key = [left, top].join(); if (key === Arc.key) return; Arc.key = key;
    Arc.mir = !left && !top;
    Arc.at = [0, 1, 2].map(i => {
      if (left && top) { const a = i * Math.PI / 4, d = R + z.off; return [R - d * Math.cos(a), R - d * Math.sin(a)]; }
      return top ? [30 + i * z.step, -z.off] : [-z.off, 24 + i * z.step];
    });
    if (Arc.mir) Arc.at = Arc.at.map(([x, y]) => [K.expanded.w - x, y]);
    const lx = Arc.mir ? K.expanded.w - 30 : 30;
    Arc.ids.forEach((id, i) => {
      const [x, y] = Arc.at[i], st = $('#' + id).style;
      st.left = x.toFixed(1) + 'px'; st.top = y.toFixed(1) + 'px'; st.setProperty('--dx', (lx - x) / 2 + 'px'); st.setProperty('--dy', (24 - y) / 2 + 'px'); st.setProperty('--late', i * 30 + 'ms');
    });
    card.ex.classList.toggle('mir', Arc.mir);
  },
  onLevel() {
    const g = Geo.rect(app.place, K.expanded), x = Arc.mir ? g.x + g.w - ptr.x : ptr.x - g.x, y = ptr.y - g.y;
    return ptr.known && x >= 0 && x < K.row.openW && y >= 0 && y < K.row.openH;
  },
  holds() {
    if (!ptr.known) return false;
    if (Arc.onLevel()) return true;
    const g = Geo.rect(app.place, K.expanded), m = K.row.btn / 2 + K.row.reach, xs = Arc.at.map(p => p[0]), ys = Arc.at.map(p => p[1]), x = ptr.x - g.x, y = ptr.y - g.y;
    return x >= Math.min(...xs) - m && x < Math.max(...xs) + m && y >= Math.min(...ys) - m && y < Math.max(...ys) + m;
  },
};
function rowEval(real = performance.now()) {
  if (sm.vis !== 'expanded' || row.view !== app.view) { row.open = false; row.closeAt = null; }
  row.view = app.view;
  if (sm.vis === 'expanded') {
    const inZone = Arc.holds(), onLevel = Arc.onLevel() && !ptr.buttons && !Picker.drag && !PanelDrag.moved;
    if (!row.open) { row.since = onLevel ? row.since ?? real : null; if (onLevel && real - row.since >= K.row.openMs) { row.open = true; row.closeAt = null; } }
    else if (inZone) row.closeAt = null;
    else if (row.closeAt == null) row.closeAt = real + K.row.closeMs;
    else if (real >= row.closeAt) { row.open = false; row.closeAt = null; }
  }
  card.ex.classList.toggle('arc', row.open);
}

/* ---- pointer ---- */
function setPtr(x, y, buttons, clamped) {
  ptr.x = x; ptr.y = y; ptr.buttons = buttons; ptr.known = true; ptr.clamped = clamped;
  PanelSM.onPointer(sm, env);
  rowEval();
}
function clearPtr(buttons = 0) {
  ptr.known = false; ptr.clamped = false; ptr.buttons = buttons;
  PanelSM.onPointer(sm, env);
  rowEval();
}
addEventListener('mousemove', e => {
  const W = Geo.W(), H = Geo.H();
  const out = e.clientX < 0 || e.clientX > W - 1 || e.clientY < 0 || e.clientY > H - 1;
  const x = Math.min(Math.max(e.clientX, 0), W - 1);
  const y = Math.min(Math.max(e.clientY, 0), H - 1);
  setPtr(x, y, e.buttons, out);
}, true);
document.addEventListener('mouseout', e => {
  if (e.relatedTarget) return;
  clearPtr(e.buttons);
});
addEventListener('mousedown', e => { ptr.buttons = e.buttons; PanelSM.onDown(sm, env); render(); }, true);
addEventListener('mouseup', e => { ptr.buttons = e.buttons; PanelSM.onPointer(sm, env); rowEval(); }, true);
addEventListener('blur', () => { clearPtr(0); Picker.commit(); Tip.hover(null); });

/* ==========================================================================================
   4. RENDERING (panel)
   ========================================================================================== */
const card = { sh: $('#cSh'), pv: $('#cPv'), ex: $('#cEx') };
const svg = d => `<svg class="i" viewBox="0 0 24 24">${d}</svg>`;
const SPEAKER = '<path d="M4 9.5v5h3.5l4.5 4v-13l-4.5 4z"/>';
const ICON = {
  play: svg('<path d="M8.5 5.5v13l10-6.5z"/>'),
  pause: svg('<path d="M9 6v12M15 6v12"/>'),
  done: svg('<path d="M5.5 12.5l4.2 4.2 8.8-9.2"/>'),
  plus: svg('<path d="M12 5.5v13M5.5 12h13"/>'),
  reset: svg('<path d="M4.5 12a7.5 7.5 0 1 0 2.3-5.4"/><path d="M4.8 4.2v4.4h4.4"/>'),
  tune: svg('<path d="M4.5 8.5h6M15.5 8.5h4M4.5 15.5h4M13.5 15.5h6"/><circle cx="13" cy="8.5" r="2.5"/><circle cx="11" cy="15.5" r="2.5"/>'),
  power: svg('<path d="M12 4.5V12"/><path d="M7.6 7.4a6.8 6.8 0 1 0 8.8 0"/>'),
  show: svg('<rect x="4.5" y="6" width="15" height="12" rx="3.5"/><path d="M12 9.5V12l1.8 1.2"/>'),
  pin: svg('<path d="M9 4.5h6l-.8 5 3 3.2v1.3H6.8v-1.3l3-3.2z"/><path d="M12 14.5v5"/>'),
  bell: svg('<path d="M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15z"/><path d="M10 20.5a2 2 0 0 0 4 0"/>'),
  stop: '<svg class="i" viewBox="0 0 24 24"><rect x="6.667" y="6.667" width="10.667" height="10.667" rx="2" fill="currentColor" stroke="none"/></svg>',
  soundLow: svg(SPEAKER + '<path d="M15.5 9.2a4 4 0 0 1 0 5.6"/>'),
  sound: svg(SPEAKER + '<path d="M15.5 9.2a4 4 0 0 1 0 5.6M18.2 6.5a7.8 7.8 0 0 1 0 11"/>'),
  soundOff: svg(SPEAKER + '<path d="M16 9.5l5 5M21 9.5l-5 5"/>'),
  note: svg('<path d="M9.5 17.5V6l9-2v11.5"/><circle cx="7.2" cy="17.5" r="2.3"/><circle cx="16.2" cy="15.5" r="2.3"/>'),
  infinity: svg('<path d="M12 12c-2-2.6-3.6-4-5.5-4a4 4 0 0 0 0 8c1.9 0 3.5-1.4 5.5-4 2-2.6 3.6-4 5.5-4a4 4 0 0 1 0 8c-1.9 0-3.5-1.4-5.5-4"/>'),
  bellOff: svg('<path d="M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15z"/><path d="M10 20.5a2 2 0 0 0 4 0"/><path d="M3.5 3.5l17 17"/>'),
};
$('#pinBtn').innerHTML = ICON.pin;
$('#startBtn').innerHTML = ICON.play + '<span class="at">' + ICON.bell + '<span></span></span>';
const TURNS = '<svg class="up" viewBox="0 0 10 5"><path d="M2 4l3-3 3 3"/></svg><svg class="down" viewBox="0 0 10 5"><path d="M2 1l3 3 3-3"/></svg>';
$('#exTurn').innerHTML = TURNS;

const fmt = sec => {
  const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = sec % 60;
  return h ? `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}` : `${m}:${String(s).padStart(2, '0')}`;
};
const clockText = () => {
  const d = new Date(); return String(d.getHours()).padStart(2, '0') + ':' + String(d.getMinutes()).padStart(2, '0');
};
const endText = ms => {
  const e = new Date(Date.now() + ms);
  return String(e.getHours()).padStart(2, '0') + ':' + String(e.getMinutes()).padStart(2, '0');
};
const setText = (el, t) => { if (el.textContent !== t) el.textContent = t; };
const setCls = (el, c) => { if (el.className !== c) el.className = c; };
const setHtml = (el, h) => { if (el.dataset.h !== h) { el.innerHTML = h; el.dataset.h = h; } };
const setTime = (el, s) => setHtml(el, s.replace(/:/g, '<i>:</i>'));

function previewIds() {
  const s = app.core, now = Clock.now();
  return [...Core.finishedIds(s), ...Core.IDS.filter(i => Core.active(s.cd[i])).sort((a, b) => Core.remaining(s.cd[a], now) - Core.remaining(s.cd[b], now))];
}
function sizeFor(layer) {
  return layer === 'ex' ? K.expanded : { w: K.preview.w, gap: K.preview.gap, h: previewIds().length > 1 ? K.preview.h2 : K.preview.h1 };
}
const tone = c => (c.kind === 'finished' ? ' red' : c.kind === 'paused' ? ' dim' : '');

/* ---- fixed dark desktop brightness for preview digits ---- */
const Behind = {
  lum: 0.03,
  hex(h) {
    const f = v => ((v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4);
    const [r, g, b] = [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
    return .2126 * f(r) + .7152 * f(g) + .0722 * f(b);
  },
  contrast: (a, b) => (Math.max(a, b) + .05) / (Math.min(a, b) + .05),
  paint(el, kind) {
    const ink = kind === 'finished' ? K.colors.accent : kind === 'paused' ? K.colors.onDark.dim : K.colors.onDark.ink;
    const halo = Behind.contrast(Behind.lum, Behind.hex(ink)) < K.mixed.minContrast;
    el.classList.toggle('halo', halo);
    el.style.setProperty('--ink', ink);
  },
};

/* the time of the small view stays inside its card in a wide system font */
const PREVIEW_W = 132;
function fitPreview(big) {
  const kind = String(big.textContent.length);
  if (big.dataset.fit === kind) return;
  big.style.fontSize = ''; delete big.dataset.fit;
  const width = big.offsetWidth;
  if (!width) return;
  if (width > PREVIEW_W) big.style.fontSize = (parseFloat(getComputedStyle(big).fontSize) * PREVIEW_W / width).toFixed(2) + 'px';
  big.dataset.fit = kind;
}

function renderPreview(now) {
  const s = app.core, ids = previewIds(), big = $('#pvBig'), sub = $('#pvSub');
  setTime(big, ids.length ? fmt(Core.remaining(s.cd[ids[0]], now)) : clockText());
  Behind.paint(big, ids.length ? s.cd[ids[0]].kind : '');
  setCls(big, 'num l' + (ids.length ? tone(s.cd[ids[0]]) : '') + (big.classList.contains('halo') ? ' halo' : ''));
  big.dataset.id = ids[0] || '';
  fitPreview(big);
  sub.style.display = ids.length > 1 ? '' : 'none';
  if (ids.length > 1) { setTime(sub, fmt(Core.remaining(s.cd[ids[1]], now))); Behind.paint(sub, s.cd[ids[1]].kind); setCls(sub, 'num l' + tone(s.cd[ids[1]]) + (sub.classList.contains('halo') ? ' halo' : '')); }
  sub.dataset.id = ids[1] || '';
}

/* ---- time picker reels ---- */
const ROW = 40, COLS = ['h', 'm', 's'], SECS = { h: 3600, m: 60, s: 1 };
const Picker = {
  root: () => (Presets.at != null ? '#pop' : '#pick'),
  value: () => (Presets.at != null ? Presets.secs[Presets.at] : app.core.cd[app.view].armed),
  put(secs, id) { if (Presets.at != null) Presets.put(secs); else dispatch({ t: 'arm', id, secs }); },
  jump() { const v = Picker.parts(); for (const c of COLS) Picker.reel[c].pos = Picker.reel[c].to = v[c]; },
  size: { h: 24, m: 60, s: 60 },
  reel: { h: { pos: 0, to: 0 }, m: { pos: 0, to: 0 }, s: { pos: 0, to: 0 } },
  drag: null, loop: 0, wheelSum: 0,
  mod: (v, n) => ((v % n) + n) % n,
  parts() { const a = Picker.value(); return { h: Math.floor(a / 3600), m: Math.floor(a / 60) % 60, s: a % 60 }; },
  arm(v, id = app.view) { Picker.put(COLS.reduce((a, c) => a + v[c] * SECS[c], 0), id); },
  turn(col, to) {
    const r = Picker.reel[col], v = Picker.parts(); r.to = to;
    v[col] = Picker.mod(Math.round(to), Picker.size[col]); Picker.arm(v); Picker.run();
  },
  step(col, dir) { Picker.commit(); Picker.turn(col, Math.round(Picker.reel[col].to) + dir); },
  wheel(col, dy) {
    Picker.wheelSum = Math.sign(dy) === Math.sign(Picker.wheelSum) ? Picker.wheelSum + dy : dy;
    if (Math.abs(Picker.wheelSum) < 40) return;
    Picker.step(col, Math.sign(Picker.wheelSum)); Picker.wheelSum = 0;
  },
  run() {
    if (Picker.loop) return;
    let last = performance.now();
    const frame = now => {
      const k = 1 - Math.exp(-Math.min(50, Math.max(0, now - last)) / 45); last = now;
      let moving = false;
      for (const c of COLS) {
        const r = Picker.reel[c], d = r.to - r.pos;
        if (Math.abs(d) > .004) { r.pos += d * k; moving = true; } else r.pos = r.to;
      }
      Picker.draw(); Picker.loop = moving ? requestAnimationFrame(frame) : 0;
    };
    Picker.loop = requestAnimationFrame(frame);
  },
  edit(col) {
    if (app.core.cd[app.view].kind !== 'idle') return;
    Picker.commit(); app.edit = { col, text: null, was: Picker.value(), id: app.view }; render();
  },
  commit() {
    const e = app.edit; if (!e) return;
    app.edit = null;
    if (e.text) { const v = Picker.parts(); v[e.col] = +e.text; Picker.arm(v, e.id); }
    PanelSM.reeval(sm, env);
  },
  cancel() { const e = app.edit; if (!e) return; app.edit = null; Picker.put(e.was, e.id); PanelSM.reeval(sm, env); },
  key(ev) {
    const e = app.edit; if (!e || ev.ctrlKey || ev.altKey || ev.metaKey) return;
    const go = d => { Picker.edit(COLS[Picker.mod(COLS.indexOf(e.col) + d, 3)]); app.edit.was = e.was; };
    if (/^[0-9]$/.test(ev.key)) {
      e.text = (e.text || '').length < 2 ? (e.text || '') + ev.key : ev.key;
      if (e.text.length === 2 && e.col !== 's') go(1);
    }
    else if (ev.key === 'Backspace') e.text = (e.text ?? String(Picker.parts()[e.col])).slice(0, -1);
    else if (ev.key === 'ArrowLeft' || (ev.key === 'Tab' && ev.shiftKey)) go(-1);
    else if (['Tab', ':', ' ', 'ArrowRight'].includes(ev.key)) go(1);
    else if (ev.key === 'ArrowUp' || ev.key === 'ArrowDown') { Picker.step(e.col, ev.key === 'ArrowUp' ? 1 : -1); go(0); }
    else if (ev.key === 'Enter') { Picker.commit(); dispatch({ t: 'start', id: app.view, src: 'play' }); }
    else if (ev.key === 'Escape') Picker.cancel();
    else return;
    ev.preventDefault(); render();
  },
  draw() {
    const e = app.edit, root = Picker.root();
    for (const c of COLS) {
      const r = Picker.reel[c], mid = Math.round(r.pos), rows = $(`${root} [data-col=${c}] .reel`).children, on = e && e.col === c;
      for (let i = 0; i < 5; i++) {
        const k = mid + i - 2, off = k - r.pos, d = Math.min(1, Math.abs(off)), el = rows[i], text = String(Picker.mod(k, Picker.size[c])).padStart(2, '0');
        el.style.transform = `translateY(${(off * ROW).toFixed(2)}px) scale(${(1 - .22 * d).toFixed(3)})`;
        el.style.opacity = (1 - .7 * d).toFixed(3);
        setText(el.firstChild, i === 2 && on && e.text != null ? e.text || '\u00a0' : text);
      }
    }
  },
  render(c) {
    const idle = c.kind === 'idle', v = Picker.parts(), e = app.edit, would = { ...v };
    if (e && e.text) would[e.col] = +e.text;
    const open = Presets.at != null, secs = open ? c.armed : Math.min(K.timer.maxSec, COLS.reduce((a, k) => a + would[k] * SECS[k], 0));
    setCls($('#pick'), 'reels num l' + (idle ? '' : ' off') + (e && !open ? ' typing' : '') + (open ? ' under' : ''));
    setCls($('#pop .reels'), 'reels num' + (e && open ? ' typing' : ''));
    setCls($('#startBtn'), (idle ? '' : 'off') + (secs < 1 ? ' none' : ''));
    if (idle) setText($('#startBtn .at span'), secs > 0 ? endText(secs * 1000) : '');
    if (!idle) return;
    for (const col of COLS) {
      setCls($(`${Picker.root()} [data-col=${col}]`), 'col' + (e && e.col === col ? ' edit' : ''));
      const r = Picker.reel[col];
      if (Picker.mod(Math.round(r.to), Picker.size[col]) !== v[col]) r.pos = r.to = v[col];
    }
    Picker.draw();
  },
};
$('#pop').innerHTML = '<button id="popReset" data-act="presetReset"></button><div class="reels num">' + $('#pick').innerHTML + '</div>';
$('#popReset').innerHTML = ICON.reset;
$$('.reels .reel').forEach(r => { r.innerHTML = [0, 1, 2, 3, 4].map(i => `<div${i === 2 ? ' class="cur"' : ''}><span></span></div>`).join(''); });
for (const el of [$('#pick'), $('#pop')]) el.addEventListener('mousedown', e => {
  const col = e.target.closest('[data-col]'); if (!col || e.button || sm.vis !== 'expanded') return;
  Picker.drag = { col: col.dataset.col, y: e.clientY, from: Picker.reel[col.dataset.col].to, moved: false };
});
Picker.dragMove = e => {
  const d = Picker.drag; if (!d) return;
  if (!(e.buttons & 1)) { Picker.drop(); return; }
  if (!d.moved && Math.abs(e.clientY - d.y) < K.dragStart) return;
  if (!d.moved) { d.moved = true; Picker.commit(); }
  const to = d.from - (e.clientY - d.y) / ROW; Picker.reel[d.col].pos = to; Picker.turn(d.col, to);
};
addEventListener('mousemove', e => Picker.dragMove(e));
Picker.drop = () => {
  const d = Picker.drag; Picker.drag = null; if (!d || !d.moved) return;
  Picker.turn(d.col, Math.round(Picker.reel[d.col].to)); Picker.dropped = performance.now(); PanelSM.reeval(sm, env);
};
addEventListener('mouseup', () => Picker.drop());
for (const el of [$('#pick'), $('#pop')]) el.addEventListener('click', e => {
  if (performance.now() < app.guardUntil || sm.vis !== 'expanded' || performance.now() - (Picker.dropped || -1e9) < 50) return;
  const col = e.target.closest('[data-col]'); if (!col) return;
  const b = $('.reel', col).getBoundingClientRect(), off = Math.round((e.clientY - b.top - b.height / 2) / ROW);
  if (off && !app.edit && e.clientY >= b.top) Picker.step(col.dataset.col, Math.sign(off)); else Picker.edit(col.dataset.col);
});
addEventListener('keydown', e => Picker.key(e));

/* ---- wheel turn on active timer ---- */
const Turn = {
  sum: 0, last: null,
  at() {
    const g = $('#ring').getBoundingClientRect(), x = ptr.x - g.x, y = ptr.y - g.y;
    if (!ptr.known || sm.vis !== 'expanded' || app.core.cd[app.view].kind === 'idle' || x < 0 || x >= g.width || y < 50 || y >= 118) return null;
    const cells = $$('#exNum span').map(el => { const r = el.getBoundingClientRect(); return [el.dataset.part, r.x, r.right]; });
    if (cells.length === 2 && ptr.x < cells[0][1] - 2) return 'h';
    return cells.reduce((m, c) => (ptr.x >= (m[2] + c[1]) / 2 ? c : m))[0];
  },
  wheel(dy) {
    const part = Turn.at() || 'm', dir = Math.sign(dy);
    Turn.sum = dir === Math.sign(Turn.sum) && part === Turn.last ? Turn.sum + dy : dy; Turn.last = part;
    if (Math.abs(Turn.sum) < 40) return;
    Turn.sum = 0;
    const id = app.view, was = app.core.cd[id]; dispatch({ t: 'wheelLeft', id, secs: dir * K.timer.turn[part] });
    const el = $(`#exNum [data-part=${part}]`);
    if (app.core.cd[id] !== was && el) el.animate([{ transform: `translateY(${12 * dir}px)`, opacity: .2 }, { transform: 'none', opacity: 1 }], { duration: 140, easing: K.ease });
  },
  render() {
    document.body.classList.toggle('turning', !!(Picker.drag && Picker.drag.moved));
    $('#ring').style.cursor = Turn.at() && !PanelDrag.moved ? 'ns-resize' : '';
    const part = ptr.buttons ? null : Turn.at(), short = $$('#exNum span').length === 2, mark = $('#exTurn');
    setCls($('#exZero'), 'num' + (part && short ? ' on' : '') + (part === 'h' ? ' hot' : ''));
    setCls(mark, part ? 'on' : '');
    if (!part) return;
    const r = ($(`#exNum [data-part=${part}]`) || $('#exZero')).getBoundingClientRect(), g = $('#ring').getBoundingClientRect();
    mark.style.left = (r.x + r.width / 2 - g.x).toFixed(1) + 'px';
  },
};

/* A system font wider than Segoe UI gets smaller digits: they must leave room for the zero of the hours (short) or stay inside the ring (long). */
const DIGITS_W = { short: 104, long: 136 };
function fitDigits(num, long) {
  const kind = long ? 'long' : 'short';
  if (num.dataset.fit === kind) return;
  num.style.fontSize = ''; delete num.dataset.fit;
  const pair = $('span:last-child', num).offsetWidth, colon = $('i', num).offsetWidth;      // offset sizes: the card may be growing
  if (!pair) return;
  const width = long ? 3 * pair + 2 * colon : 2 * pair + colon;
  if (width > DIGITS_W[kind]) num.style.fontSize = (parseFloat(getComputedStyle(num).fontSize) * DIGITS_W[kind] / width).toFixed(2) + 'px';
  num.dataset.fit = kind;
}

/* the same for a preset that shows hours, minutes and seconds: it stays inside its button */
const PRESET_W = 56;
function fitPreset(face, full) {
  const kind = full ? 'full' : 'plain';
  if (face.dataset.fit === kind) return;
  face.style.fontSize = ''; delete face.dataset.fit;
  const a = face.firstElementChild, z = face.lastElementChild, width = full ? z.offsetLeft + z.offsetWidth - a.offsetLeft : 0;
  if (full && !width) return;
  if (width > PRESET_W) face.style.fontSize = (parseFloat(getComputedStyle(face).fontSize) * PRESET_W / width).toFixed(2) + 'px';
  face.dataset.fit = kind;
}

function renderExpanded(now) {
  const s = app.core, id = app.view, c = Look.stand(s.cd[id], now);
  const ring = c.kind === 'finished' ? c.endedAt - now : Core.remainingMs(c, now);
  setText($('#exTotal'), c.kind === 'idle' ? '' : Presets.parts(c.total).map((n, k) => (n ? n + ' ' + COLS[k] : '')).filter(Boolean).join(' '));
  setHtml($('#exClock'), c.kind === 'idle' ? '' : ICON.bell + `<span>${endText(ring)}</span>`);
  const t = fmt(Core.remaining(c, now)), num = $('#exNum');
  const parts = t.split(':'), names = COLS.slice(-parts.length);
  setHtml(num, parts.map((v, i) => `<span data-part="${names[i]}">${v}</span>`).join('<i>:</i>')); setCls(num, 'num' + (t.length > 5 ? ' long' : '') + tone(c));
  setCls($('#ring'), 'l ' + c.kind); fitDigits(num, t.length > 5);
  const part = Core.active(c) && c.total ? Math.min(1, Core.remainingMs(c, now) / (c.total * 1000)) : 0, arc = $('#ring .left');
  arc.style.display = part > 0.002 ? '' : 'none'; arc.setAttribute('stroke-dasharray', `${part.toFixed(4)} 2`);
  Turn.render(c);
  Picker.render(c);

  $$('#dots button').forEach(el => { const k = s.cd[el.dataset.dot].kind; setCls(el, el.dataset.dot === id ? 'on' : k === 'finished' ? 'red' : k !== 'idle' ? 'busy' : ''); });
  setCls($('#exRow'), 'l ' + c.kind);
  const b = (act, html, extra = '') => `<button class="b${act === 'next' ? ' next' : ''}" data-act="${act}"${extra}>${html}</button>`;
  setHtml($('#exRow'),
    c.kind === 'idle' ? Presets.secs.map((v, i) => b('preset', '<span class="pr"></span>', ` data-i="${i}"`)).join('')
    : c.kind === 'finished' ? (c.base >= 1 ? b('next', ICON.reset, ` data-tip="${Presets.words(c.base).replace('Set', 'Start')}"`) : '') + b('dismiss', ICON.done, ' data-tip="Done"')
    : b('toggle', c.kind === 'paused' ? ICON.play : ICON.pause, ` data-tip="${c.kind === 'paused' ? 'Resume' : 'Pause'}"`) + b('reset', ICON.stop, ' data-tip="Stop"'));
  if (c.kind === 'idle') {
    const unit = Presets.unit();
    $$('#exRow [data-i]').forEach(el => {
      const i = +el.dataset.i, v = Presets.secs[i], face = $('.pr', el);
      setHtml(face, Presets.face(v, unit)); setCls(face, 'pr' + (unit ? '' : ' full')); fitPreset(face, !unit); setCls(el, 'b' + (Presets.at === i ? ' open' : ''));
      el.dataset.tip = Presets.words(v) + '|Right-click to change';
    });
  }
  Presets.render(c.kind === 'idle');
  const off = s.muted[id] || s.vol[id] === 0, testing = Test.on(id);
  const put = (el, html, tip, on) => { setHtml(el, html); setCls(el, 'b small rw' + (on ? ' on' : '')); if (el.dataset.tip !== tip) el.dataset.tip = tip; };
  put($('#bellBtn'), off ? ICON.soundOff : s.vol[id] < 50 ? ICON.soundLow : ICON.sound, s.muted[id] ? 'Unmute' : 'Mute', off);
  put($('#modeBtn'), s.nonstop[id] ? ICON.infinity : '1×', s.nonstop[id] ? 'Rings until you click' : 'Rings once', s.nonstop[id]);
  put($('#testBtn'), testing ? ICON.stop : ICON.note, testing ? 'Stop' : 'Test sound', testing);
  const lv = $('#exLevel'), v = s.vol[id], sign = off && !row.open;
  lv.classList.toggle('off', sign);
  if (!lv.firstChild) lv.innerHTML = '<span><b></b>' + TURNS + '</span>';
  setHtml($('b', lv), sign ? ICON.soundOff : v + '%');
  $('.up', lv).classList.toggle('none', sign || v >= 100); $('.down', lv).classList.toggle('none', sign || v <= 0);
  setCls($('#pinBtn'), 'b small' + (s.pinned ? ' on' : ''));
  $('#pinBtn').dataset.tip = s.pinned ? 'Unpin' : 'Pin';
}

/* ---- tooltips ---- */
const Tip = {
  act: null, since: 0, done: true, last: -1e9,
  key: b => b.dataset.act + (b.dataset.i || ''),
  hide() { const c = $('#tip').classList; if (c.contains('on')) Tip.last = performance.now(); c.remove('on'); },
  reset(clear) { Tip.done = true; if (clear) Tip.act = null; Tip.hide(); },
  hover(btn) {
    const act = btn ? Tip.key(btn) : null; if (act === Tip.act) return;
    Tip.hide(); const now = performance.now();
    Tip.act = act; Tip.since = now - Tip.last < K.tip.warm ? now - K.tip.delay : now; Tip.done = !act;
  },
  tick(real) {
    if (Tip.done || real < Tip.since + K.tip.delay) return;
    Tip.done = true;
    const btn = $$('#cEx [data-act][data-tip]').find(b => Tip.key(b) === Tip.act); if (!btn || sm.vis !== 'expanded' || ptr.buttons || (btn.dataset.act === 'preset' && Presets.at != null)) return;
    const [what, more] = btn.dataset.tip.split('|');
    setHtml($('#tip'), `<span>${what}</span>` + (more ? `<small>${more}</small>` : ''));
    const [x, y] = Tip.place(btn), st = $('#tip').style; st.left = Math.round(x) + 'px'; st.top = Math.round(y) + 'px';
    setCls($('#tip'), 'on');
  },
  place(btn) {
    const el = $('#tip'), w = el.offsetWidth, h = el.offsetHeight, W = Geo.W(), H = Geo.H(), { gap, edge } = K.tip, b = btn.getBoundingClientRect();
    const mx = (b.left + b.right - w) / 2, my = (b.top + b.bottom - h) / 2, inX = Math.min(Math.max(mx, edge), W - edge - w), inY = Math.min(Math.max(my, edge), H - edge - h);
    const g = Geo.rect(app.place, K.expanded), out = b.left + b.right > 2 * g.x + g.w;
    const sides = [[inX, b.top - gap - h, btn.matches('.rw') && Arc.at[0][0] === Arc.at[2][0] ? 50 : 0], [inX, b.bottom + gap, 60], [b.left - gap - w, inY, out ? 120 : 40], [b.right + gap, inY, out ? 40 : 120]];
    const seen = q => $$(q).filter(e => e !== btn && !e.contains(btn) && e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })).map(e => e.getBoundingClientRect());
    const root = Presets.at != null ? '#pop' : '#pick', digits = [...seen(root + ' .cur'), ...seen('#exNum span')].map(r => ({ left: r.left, right: r.right, top: r.top + 8, bottom: r.bottom - 8 }));
    const heavy = [...digits, ...seen('#cEx [data-act],#dots b')], light = seen(`#exClock span,#exTotal,${root} .cap`);
    const over = (x, y, r) => Math.max(0, Math.min(x + w, r.right) - Math.max(x, r.left)) * Math.max(0, Math.min(y + h, r.bottom) - Math.max(y, r.top));
    const cost = ([x, y, order]) => order + (x < 0 || y < 0 || x + w > W || y + h > H ? 1e6 : 0)
      + heavy.reduce((a, r) => a + 10 * over(x, y, r), 0) + light.reduce((a, r) => a + over(x, y, r), 0);
    return sides.reduce((a, c) => (cost(c) < cost(a) ? c : a));
  },
};

const GROW = 'scale(.86)';
const away = (k, vis) => (vis === 'hidden' ? Geo.slide(app.place) : k === 'ex' ? GROW : 'none');
const snapTo = (el, t) => { el.classList.add('snap'); el.style.transform = t; el.offsetWidth; el.classList.remove('snap'); };
let lastVis = 'hidden', glideFrom = null, lastReport = '';

function reportState(force) {
  if (!window.parent || window.parent === window) return;
  const p = app.place, r = Geo.rect(p, { w: K.preview.w, h: K.preview.h1, gap: K.preview.gap });
  const mid = Math.round(p.edge === 'bottom' || p.edge === 'top' ? r.x + r.w / 2 : r.y + r.h / 2);
  const hidden = sm.vis === 'hidden';
  const found = app.found, key = `${p.edge}:${mid}:${hidden}:${found}`;
  if (!force && key === lastReport) return;
  lastReport = key;
  window.parent.postMessage({ type: 'state', edge: p.edge, mid, hidden, found }, '*');
}

function render() {
  const now = Clock.now(), vis = sm.vis, place = app.place;
  Arc.layout(); rowEval(); renderPreview(now); renderExpanded(now);
  for (const k of ['sh', 'pv', 'ex']) {
    const el = card[k], z = sizeFor(k === 'pv' ? 'pv' : 'ex'), g = Geo.rect(place, z), on = vis === (k === 'pv' ? 'preview' : 'expanded');
    el.style.width = z.w + 'px'; el.style.height = z.h + 'px'; el.style.left = g.left + 'px'; el.style.top = g.top + 'px';
    if (on) {
      if (PanelDrag.moved) { el.classList.add('on', 'snap'); el.style.transform = `translate(${PanelDrag.dx}px,${PanelDrag.dy}px)`; continue; }
      el.classList.remove('snap');
      if (glideFrom) snapTo(el, `translate(${glideFrom.x - g.x}px,${glideFrom.y - g.y}px)`);
      else if (!el.classList.contains('on') && +getComputedStyle($('.l', el)).opacity === 0) {
        snapTo(el, lastVis === 'hidden' ? Geo.slide(place) : k === 'sh' ? 'none' : GROW);
      }
      el.classList.add('on'); el.style.transform = 'none';
    } else {
      el.classList.remove('on', 'snap');
      if (vis !== lastVis || !el.style.transform) el.style.transform = away(k, vis);
    }
  }
  lastVis = vis; glideFrom = null; Look.render(); Lessons.render(); reportState();
}

/* ---- panel interaction ---- */
const PanelDrag = {
  from: null, moved: false, dx: 0, dy: 0, dropped: -1e9,
  press(e) {
    if (e.button || sm.vis === 'hidden' || (sm.vis === 'expanded' && e.target.closest('[data-act],[data-col],[data-dot],#pop'))) return;
    PanelDrag.from = { x: e.clientX, y: e.clientY }; PanelDrag.dx = PanelDrag.dy = 0;
  },
  move(e) {
    const f = PanelDrag.from; if (!f) return;
    if (!(e.buttons & 1)) { PanelDrag.drop(); return; }
    PanelDrag.dx = e.clientX - f.x; PanelDrag.dy = e.clientY - f.y;
    if (!PanelDrag.moved && Math.hypot(PanelDrag.dx, PanelDrag.dy) < K.dragStart) return;
    PanelDrag.moved = true; Tip.reset(); PanelSM.reeval(sm, env); render();
  },
  drop() {
    const moved = PanelDrag.moved; PanelDrag.from = null; PanelDrag.moved = false; if (!moved) return;
    PanelDrag.dropped = performance.now();
    if (sm.vis !== 'hidden') {
      const g = Geo.rect(app.place, sizeFor(sm.vis === 'expanded' ? 'ex' : 'pv'));
      glideFrom = { ...g, x: g.x + PanelDrag.dx, y: g.y + PanelDrag.dy };
      app.place = Geo.snap(glideFrom); persist(); Lessons.did('drag');
      if (Lessons.left()) PanelSM.hold(sm, env);   // it glides away from the pointer: time to read the next hint
    }
    render(); PanelSM.reeval(sm, env);
  },
};
for (const el of [card.pv, card.ex]) {
  el.addEventListener('mousedown', PanelDrag.press);
  el.addEventListener('click', e => { if (performance.now() - PanelDrag.dropped < 50) e.stopImmediatePropagation(); }, true);
}
addEventListener('mousemove', PanelDrag.move);
addEventListener('mouseup', PanelDrag.drop);
card.ex.addEventListener('mousemove', e => { if (!e.buttons) Tip.hover(sm.vis === 'expanded' && !Look.on ? e.target.closest('[data-act]') : null); });
card.ex.addEventListener('contextmenu', e => {
  e.preventDefault(); if (performance.now() < app.guardUntil || sm.vis !== 'expanded' || e.target.closest('#pop')) return;
  const b = e.target.closest('[data-act=preset]'), i = b && !Look.on ? +b.dataset.i : null;
  if (i != null && i !== Presets.at) Presets.open(i);
  else if (Presets.at != null) Presets.close();
  else if (!e.target.closest('.rw')) Tray.open(e.clientX, e.clientY);
});
card.pv.addEventListener('contextmenu', e => { e.preventDefault(); if (performance.now() >= app.guardUntil && sm.vis === 'preview') Tray.open(e.clientX, e.clientY); });
card.ex.addEventListener('click', e => { if (!e.target.closest('#pop')) Presets.close(); }, true);
addEventListener('keydown', e => {
  if (Presets.at == null || (e.key !== 'Escape' && e.key !== 'Enter') || (e.key === 'Escape' && app.edit)) return;
  e.preventDefault(); e.stopImmediatePropagation(); Presets.close();
}, true);
card.ex.addEventListener('mouseleave', () => { Tip.hover(null); Dots.id = null; });

const Dots = {
  id: null, since: 0,
  go(id) { Dots.id = null; if (id === app.view) return; Picker.commit(); Presets.close(); lookAt(id); render(); },
  tick(real) { if (Dots.id && sm.vis === 'expanded' && !ptr.buttons && real - Dots.since >= K.row.dotMs) Dots.go(Dots.id); },
};
card.ex.addEventListener('mousemove', e => {
  const b = e.target.closest('[data-dot]'), id = b && !Look.on && !e.buttons && !Picker.drag && !PanelDrag.moved ? b.dataset.dot : null;
  if (id !== Dots.id) { Dots.id = id; Dots.since = performance.now(); }
});
$('#dots').addEventListener('click', e => { const b = e.target.closest('[data-dot]'); if (b && performance.now() >= app.guardUntil && sm.vis === 'expanded') Dots.go(b.dataset.dot); });
card.ex.addEventListener('mousedown', () => Tip.reset());
card.ex.addEventListener('wheel', () => Tip.reset(), { passive: true });

const guard = () => { app.guardUntil = performance.now() + K.clickGuard; };
const hushOnClick = layer => () => { if (performance.now() >= app.guardUntil && sm.vis === layer) dispatch({ t: 'hush' }); };
card.pv.addEventListener('click', hushOnClick('preview'), true);
card.ex.addEventListener('click', hushOnClick('expanded'), true);
function lookAt(id) { app.view = id; dispatch({ t: 'ack', id }); }
card.pv.addEventListener('click', e => {
  if (performance.now() < app.guardUntil || sm.vis !== 'preview') return;
  const hit = e.target.closest('[data-id]');
  guard(); app.view = (hit && hit.dataset.id) || previewIds()[0] || 'main';
  Lessons.did('click'); PanelSM.expand(sm, env);
  lookAt(app.view);
});
card.ex.addEventListener('click', e => {
  const btn = e.target.closest('[data-act]');
  if (!btn || performance.now() < app.guardUntil || sm.vis !== 'expanded') return;
  if (btn.dataset.act === 'preset') app.edit = null; else Picker.commit();
  const id = app.view, c = app.core.cd[id];
  switch (btn.dataset.act) {
    case 'play': dispatch({ t: 'start', id, src: 'play' }); return;
    case 'pin': dispatch({ t: 'pin', on: !app.core.pinned }); return;
    case 'bell': dispatch({ t: 'mute', id }); return;
    case 'test': if (Test.on(id)) Test.stop(); else Test.start(id); return;
    case 'mode': dispatch({ t: 'mode', id }); return;
    case 'toggle': dispatch({ t: c.kind === 'paused' ? 'resume' : 'pause', id, src: 'play' }); return;
    case 'preset': dispatch({ t: 'arm', id, secs: Presets.secs[btn.dataset.i] }); return;
    case 'presetReset': Presets.reset(); return;
    case 'reset': case 'next': case 'dismiss': dispatch({ t: btn.dataset.act, id }); return;
  }
});
card.ex.addEventListener('wheel', e => {
  const dir = e.deltaY < 0 ? 1 : -1, id = app.view, c = app.core.cd[id];
  const turned = e.target.closest('#pop [data-col]');
  if (e.target.closest('#exLevel,.rw')) { e.preventDefault(); dispatch({ t: 'vol', id, dir }); }
  else if (Presets.at != null) { e.preventDefault(); if (turned && performance.now() >= app.guardUntil) Picker.wheel(turned.dataset.col, e.deltaY); }
  else if (e.target.closest('#pick')) { e.preventDefault(); const k = e.target.closest('[data-col]'); if (k) { Lessons.did('wheel'); Picker.wheel(k.dataset.col, e.deltaY); } }
  else if (e.target.closest('#ring') && c.kind !== 'idle') { e.preventDefault(); Lessons.did('wheel'); Turn.wheel(e.deltaY); }
}, { passive: false });

/* ==========================================================================================
   5. CONTEXT MENU + OUTER PAGE BRIDGE
   ========================================================================================== */
function shortcut() {
  const waiting = Core.waitingIds(app.core);
  const id = waiting.includes(app.view) ? app.view : waiting[0] || (sm.vis === 'preview' && app.core.pinned ? previewIds()[0] || 'main' : null);
  if (!id) { if (sm.vis === 'hidden') PanelSM.call(sm, env); else PanelSM.close(sm, env); return; }
  Tray.close(); Look.close(); dispatch({ t: 'hush' }); Dots.go(id);
  PanelSM.setVis(sm, env, 'expanded'); PanelSM.hold(sm, env); lookAt(id); render();
}

const Tray = {
  el: $('#trayMenu'),
  open(x, y) {
    Lessons.did('menu');
    const it = (act, icon, text, on) => `<button data-tray="${act}" class="${on ? 'on' : ''}">${icon}<span>${text}</span></button>`;
    Tray.el.innerHTML = (sm.vis === 'hidden' ? it('show', ICON.show, 'Show') : '') + it('pin', ICON.pin, 'Pin', app.core.pinned) + it('settings', ICON.tune, 'Settings') + it('quit', ICON.power, 'Quit');
    Tray.el.classList.add('open');
    Tray.el.style.left = Math.max(4, Math.min(x, Geo.W() - K.gap - Tray.el.offsetWidth)) + 'px';
    Tray.el.style.top = Math.max(4, Math.min(y - Tray.el.offsetHeight, Geo.H() - K.gap - Tray.el.offsetHeight)) + 'px';
  },
  close() { if (!Tray.isOpen()) return; Tray.el.classList.remove('open'); PanelSM.reeval(sm, env); },
  holds() { const b = Tray.el.getBoundingClientRect(); return Tray.isOpen() && ptr.known && ptr.x >= b.left && ptr.x < b.right && ptr.y >= b.top && ptr.y < b.bottom; },
  isOpen: () => Tray.el.classList.contains('open'),
};
Tray.el.addEventListener('click', e => {
  const b = e.target.closest('[data-tray]'), act = b && b.dataset.tray; if (!act) return;
  Tray.close();
  if (act === 'show') PanelSM.call(sm, env);
  else if (act === 'pin') dispatch({ t: 'pin', on: !app.core.pinned });
  else if (act === 'settings') { if (Look.on) Look.close(); else Look.open(); }
  else PanelSM.setVis(sm, env, 'hidden');
});
addEventListener('mousedown', e => { if (Tray.isOpen() && !e.target.closest('#trayMenu')) Tray.close(); }, true);
addEventListener('keydown', e => {
  if (e.key === 'Escape' && Tray.isOpen()) Tray.close();
});

addEventListener('message', e => {
  if (e.source !== window.parent || !e.data || typeof e.data !== 'object') return;
  const m = e.data;
  if (m.type === 'ptr') {
    setPtr(m.x, m.y, m.buttons, true);
    if (PanelDrag.from) PanelDrag.move({ clientX: m.rawX, clientY: m.rawY, buttons: m.buttons });
    if (Picker.drag) Picker.dragMove({ clientY: m.rawY, buttons: m.buttons });
    if (Look.drag) Look.dragMove({ clientX: m.rawX, buttons: m.buttons });
  } else if (m.type === 'ptrDown') {
    ptr.x = m.x; ptr.y = m.y; ptr.buttons = m.buttons; ptr.known = true; ptr.clamped = true;
    if (Tray.isOpen()) Tray.close();
    if (Look.recording) { Look.recording = false; Look.render(); }
    Picker.commit();
    if (sm.vis === 'expanded') PanelSM.close(sm, env);
    else PanelSM.onDown(sm, env);
    rowEval(); render();
  } else if (m.type === 'ptrUp') {
    ptr.buttons = m.buttons;
    PanelDrag.drop(); Picker.drop(); Look.dragEnd();
    PanelSM.onPointer(sm, env); rowEval();
  } else if (m.type === 'ptrLeave') {
    clearPtr(0); Tip.hover(null);
  } else if (m.type === 'key') {
    dispatchEvent(new KeyboardEvent('keydown', {
      key: m.key, code: m.code,
      ctrlKey: !!m.ctrlKey, altKey: !!m.altKey, shiftKey: !!m.shiftKey, metaKey: !!m.metaKey,
      repeat: !!m.repeat, bubbles: true, cancelable: true,
    }));
  } else if (m.type === 'focus') {
    try { window.focus(); } catch (err) { /* ignore */ }
    reportState(true);
  }
});

addEventListener('resize', () => { Arc.key = ''; render(); Lessons.moved(); reportState(true); });

/* ==========================================================================================
   6. START
   ========================================================================================== */
function start() {
  const stored = Store.load();
  const o = {
    armedMain: stored.armedMain, armedSecond: stored.armedSecond, pinned: false,
    volMain: stored.volMain, volSecond: stored.volSecond, mutedMain: stored.mutedMain, mutedSecond: stored.mutedSecond,
    nonstopMain: stored.nonstopMain, nonstopSecond: stored.nonstopSecond, gamesOnce: stored.gamesOnce,
  };
  app.core = Core.init(o);
  const sp = stored.place, known = sp && ['bottom', 'top', 'left', 'right'].includes(sp.edge) && ['start', 'center', 'end'].includes(sp.anchor) && isFinite(sp.offset);
  app.place = known ? sp : PLACES.bc;
  app.view = 'main';
  sm.vis = 'hidden';
  row.view = app.view;
}
start();

(() => {
  const r = document.documentElement.style, c = K.colors;
  Object.entries({
    glass: c.glass, card: c.glass, pop: '#121212', tip: '#1a1a1a',
    over: '255 255 255', arc: c.order[1], hv: c.t1, ui: c.t1, dot: '#525252', dotBusy: '#6c6c6c',
    t1: c.t1, t2: c.t2, t3: c.t3, t4: c.t4, accent: c.accent, accentLow: c.accentLow,
    ...Object.fromEntries(c.order.map((v, i) => ['p' + (i + 1), v])),
  }).forEach(([k, v]) => r.setProperty('--' + k, v));
  r.setProperty('--radius', K.radius + 'px');
  r.setProperty('--anim', K.anim + 'ms'); r.setProperty('--fade', K.fade + 'ms');
  r.setProperty('--rowfade', K.row.fade + 'ms'); r.setProperty('--ring', K.expanded.ring + 'px'); r.setProperty('--ease', K.ease);
})();
Look.start();

for (const k in card) card[k].classList.add('snap');
PanelSM.call(sm, env);
render();
for (const k in card) { card[k].offsetWidth; card[k].classList.remove('snap'); }
reportState(true);

setInterval(() => {
  const real = performance.now();
  dispatch({ t: 'tick', speed: 1 });
  PanelSM.onTimer(sm, env, real); Test.tick(); Tip.tick(real); Dots.tick(real);
  render();
}, 30);
