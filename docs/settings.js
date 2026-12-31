'use strict';
/* Settings card: panel and element group colours, see-through level, toggles, shortcut recording, and 300 ms colour fade. */
const LOOK = {
  windows: '#d0000c',
  lists: {
    ground: ['#000000', '#ffffff', '#070707', '#cccccc', '#0f0508'],
    accent: ['#dbdbdb', '#333333', '#ff58a8', '#ab7dff', '#22e0ff'],
    arc: ['#999999', '#616161', '#6f2246', '#5323aa', '#066170'],
    presets: ['#969696', '#525252', '#b93173', '#955bff', '#008ca3'],
    controls: ['#e0e0e0', '#000000', '#ff58a8', '#ab7dff', '#0ecae9'],
    labels: ['#9e9e9e', '#666666', '#771b48', '#6746a3', '#2c6e79'],
    hover: ['#ffffff', '#000000', '#ff58a8', '#a878ff', '#00dbff'],
  },
  follow: { arc: 'p2', presets: 'p3', controls: 'p1', labels: 'p5', hover: 't1' },
  own: { ground: [210, 60], accent: [190, 60], arc: [140, 70], presets: [330, 70], controls: [330, 70], labels: [330, 40], hover: [330, 70] },
  ownLight: .1, ownSat: .6,
  pale: .93, vivid: .6,
  maxGlass: 40,
  light: .3,
  lost: 1.7,
  behind: .7,
  red: ['#e5383b', '#9c2a2d'], inverse: ['#f4f4f4', '#a8a8a8'], near: .32,
  least: .24,
  tint: [1, 1, .4, .35, .28, .25],
  card: { w: 216, h: 284 }, sample: { left: 754, total: 1500 },
  gap: 8, gapWide: 54,
  walk: 1100,
  wheel: { hue: 5, power: 5, glass: 2 },
  first: 0,
  key: 'limen.preview.look.v3',
};

const LOOK_GROUPS = [
  ['ground', 'Panel', '<b class="gr"></b>'],
  ['accent', 'Time', '12'],
  ['arc', 'Running', '<svg class="i" viewBox="0 0 24 24"><path d="M12 4a8 8 0 1 1-7.6 10.5" style="stroke-width:2.6"/></svg>'],
  ['presets', 'Presets', '<b class="pl">5</b>'],
  ['controls', 'Controls', '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M7 4.5v15l12.5-7.5z"/></svg>'],
  ['labels', 'Labels', '<small>Aa</small>'],
  ['hover', 'Hover', '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M6 3.5v16l4.2-3.9 2.7 5.6 2.6-1.2-2.7-5.5 5.7-.5z"/></svg>'],
];
const LOOK_TABS = [['theme', 'Themes', '<b class="th"></b>'], ...LOOK_GROUPS];

/* ---- global shortcut model and validation ---- */
const Hotkey = (() => {
  const DEFAULT = { ctrl: false, alt: false, shift: false, win: false, code: 'Insert' };
  const PURE_MODS = new Set(['ControlLeft', 'ControlRight', 'AltLeft', 'AltRight', 'ShiftLeft', 'ShiftRight', 'MetaLeft', 'MetaRight']);
  const BARE = new Set(['Insert', 'Pause', 'ScrollLock']);
  const ALT_REFUSED = new Set(['F4', 'Tab', 'Space']);
  const CTRL_REFUSED = new Set(['KeyA', 'KeyC', 'KeyS', 'KeyV', 'KeyX', 'KeyY', 'KeyZ']);
  const CODE_TO_LABEL = {
    Insert: 'Ins', Delete: 'Del', Home: 'Home', End: 'End', PageUp: 'PgUp', PageDown: 'PgDn',
    Pause: 'Pause', ScrollLock: 'ScrLk', Space: 'Space', Tab: 'Tab',
  };
  for (let i = 1; i <= 24; i++) CODE_TO_LABEL['F' + i] = 'F' + i;
  for (let i = 0; i < 26; i++) { const ch = String.fromCharCode(65 + i); CODE_TO_LABEL['Key' + ch] = ch; }
  for (let i = 0; i <= 9; i++) { CODE_TO_LABEL['Digit' + i] = String(i); CODE_TO_LABEL['Numpad' + i] = 'Num' + i; }
  const LABEL_TO_CODE = Object.fromEntries(Object.entries(CODE_TO_LABEL).map(([c, l]) => [l, c]));

  const allowedBare = code => BARE.has(code) || /^F([1-9]|1[0-9]|2[0-4])$/.test(code);
  const normCode = e => (e.code === 'Numpad0' && e.key === 'Insert' ? 'Insert' : e.code);

  function make(mods, code) {
    if (!Object.hasOwn(CODE_TO_LABEL, code)) return null;
    const ctrl = !!mods.ctrl, alt = !!mods.alt, shift = !!mods.shift, win = !!mods.win;
    if (!ctrl && !alt && !win && !allowedBare(code)) return null;
    if (alt && !ctrl && !shift && !win && ALT_REFUSED.has(code)) return null;
    if (ctrl && !alt && !shift && !win && CTRL_REFUSED.has(code)) return null;
    return { ctrl, alt, shift, win, code };
  }

  function label(hk) {
    if (!hk) return 'Off';
    const parts = [];
    if (hk.ctrl) parts.push('Ctrl');
    if (hk.alt) parts.push('Alt');
    if (hk.shift) parts.push('Shift');
    if (hk.win) parts.push('Win');
    parts.push(CODE_TO_LABEL[hk.code]);
    return parts.join('+');
  }

  function parse(str) {
    if (typeof str !== 'string' || !str) return null;
    const parts = str.split('+');
    const last = parts.pop();
    const code = Object.hasOwn(LABEL_TO_CODE, last) ? LABEL_TO_CODE[last] : null;
    if (!code) return null;
    const mods = { ctrl: false, alt: false, shift: false, win: false };
    let rank = 0;
    for (const part of parts) {
      let next = 0;
      if (part === 'Ctrl') { mods.ctrl = true; next = 1; }
      else if (part === 'Alt') { mods.alt = true; next = 2; }
      else if (part === 'Shift') { mods.shift = true; next = 3; }
      else if (part === 'Win') { mods.win = true; next = 4; }
      else return null;
      if (next <= rank) return null;
      rank = next;
    }
    const hk = make(mods, code);
    return hk && label(hk) === str ? hk : null;
  }

  function fromEvent(e) {
    if (PURE_MODS.has(e.code)) return null;
    return make({ ctrl: e.ctrlKey, alt: e.altKey, shift: e.shiftKey, win: e.metaKey }, normCode(e));
  }

  function matches(hk, e) {
    if (!hk) return false;
    return normCode(e) === hk.code && !!e.ctrlKey === hk.ctrl && !!e.altKey === hk.alt && !!e.shiftKey === hk.shift && !!e.metaKey === hk.win;
  }

  return { DEFAULT, PURE_MODS, make, label, parse, fromEvent, matches };
})();

/* ---- 300 ms smoothstep colour transition ---- */
const Fade = (() => {
  const FADE_MS = 300;
  const soft = t => t * t * (3 - 2 * t);

  const eq = (a, b) => {
    if (!a || !b) return false;
    for (const k in a) {
      const av = a[k], bv = b[k];
      if (Array.isArray(av)) { if (av[0] !== bv[0] || av[1] !== bv[1] || av[2] !== bv[2]) return false; }
      else if (av !== bv) return false;
    }
    return true;
  };

  const mix = (a, b, t) => {
    const out = {};
    for (const k in a) {
      const av = a[k], bv = b[k];
      out[k] = Array.isArray(av)
        ? [av[0] + (bv[0] - av[0]) * t, av[1] + (bv[1] - av[1]) * t, av[2] + (bv[2] - av[2]) * t]
        : av + (bv - av) * t;
    }
    return out;
  };

  return {
    from: null, to: null, shown: null, start: null, held: false, raf: 0,
    init(pal) {
      if (this.raf) { cancelAnimationFrame(this.raf); this.raf = 0; }
      this.from = this.to = this.shown = pal;
      this.start = null;
      this.held = false;
      document.documentElement.classList.remove('fading');
      Look.apply(pal);
    },
    set(to, visible, held, now) {
      const dragged = held && this.held;
      this.held = held;
      if (eq(to, this.to)) return;
      this.to = to;
      if (!visible || (dragged && this.start === null)) {
        this.finish();
      } else if (!dragged) {
        this.from = this.shown;
        this.start = now;
        this.schedule();
      }
    },
    release() { this.held = false; },
    finish() {
      if (this.raf) { cancelAnimationFrame(this.raf); this.raf = 0; }
      this.shown = this.to;
      this.start = null;
      document.documentElement.classList.remove('fading');
      Look.apply(this.shown);
    },
    schedule() {
      document.documentElement.classList.add('fading');
      if (!this.raf) this.raf = requestAnimationFrame(now => this.step(now));
    },
    step(now) {
      this.raf = 0;
      const visible = (typeof sm !== 'undefined' && sm.vis !== 'hidden') || Look.on;
      this.held = this.held && !!Look.drag;
      if (this.start === null) { document.documentElement.classList.remove('fading'); return; }
      const t = (now - this.start) / FADE_MS;
      if (t >= 1 || !visible) { this.finish(); return; }
      this.shown = mix(this.from, this.to, soft(Math.max(0, t)));
      Look.apply(this.shown);
      document.documentElement.classList.add('fading');
      this.raf = requestAnimationFrame(n => this.step(n));
    },
  };
})();

const Look = {
  on: false, side: 'left', wide: false, drag: null, tab: 'theme',
  point: null, chosen: null, tried: '', mix: null, recording: false, hotkey: Hotkey.DEFAULT,
  kinds: LOOK_GROUPS.map(t => t[0]), parts: ['presets', 'controls', 'labels'],
  set: { glass: 0, ...Object.fromEntries(LOOK_GROUPS.map(([k]) => [k, { v: LOOK.first, hue: LOOK.own[k][0], power: LOOK.own[k][1] }])) },

  /* ---- colour math ---- */
  rgb(h, s, l) { const f = n => { const k = (n + h / 30) % 12; return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1)); }; return [f(0), f(8), f(4)]; },
  hsl([r, g, b]) {
    const a = Math.max(r, g, b), i = Math.min(r, g, b), d = a - i, l = (a + i) / 2;
    if (!d) return [0, 0, l];
    return [(60 * (a === r ? (g - b) / d : a === g ? (b - r) / d + 2 : (r - g) / d + 4) + 360) % 360, d / (1 - Math.abs(2 * l - 1)), l];
  },
  lin: v => (v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4),
  lum: c => .2126 * Look.lin(c[0]) + .7152 * Look.lin(c[1]) + .0722 * Look.lin(c[2]),
  to255: c => c.map(v => Math.round(Math.min(1, Math.max(0, v)) * 255)),
  bytes: hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16)),
  hex: c => '#' + c.map(v => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, '0')).join(''),
  css: c => '#' + c.map(v => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, '0')).join(''),
  read: hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255),
  at(h, s, L) { let a = 0, b = 1; for (let i = 0; i < 22; i++) { const m = (a + b) / 2; if (Look.lum(Look.rgb(h, s, m)) < L) a = m; else b = m; } return Look.rgb(h, s, b); },
  vivid(h, s, from, L) {
    const room = c => 1 - Math.abs(2 * Look.hsl(c)[2] - 1), much = s * room(Look.at(h, s, from));
    let q = s;
    if (from !== L && s) for (let i = 0; i < 8; i++) q = Math.min(1, Math.max(s, much / Math.max(.01, room(Look.at(h, q, L)))));
    return Look.at(h, q, L);
  },
  lower(c, L) { const [h, s] = Look.hsl(c); return Look.lum(c) <= L ? c : Look.at(h, s, Math.max(.003, L)); },
  lift(c, L) { const [h, s] = Look.hsl(c); return Look.lum(c) >= L ? c : Look.at(h, s, L); },
  win: kind => (kind === 'ground' ? Look.rgb(Look.hsl(Look.read(LOOK.windows))[0], LOOK.ownSat, LOOK.ownLight) : Look.read(LOOK.windows)),
  mine: (kind, hue, power) => (kind === 'ground' ? Look.rgb(hue, LOOK.ownSat * power / 100, LOOK.ownLight) : Look.rgb(hue, .92, LOOK.pale - (LOOK.pale - LOOK.vivid) * power / 100)),
  list: kind => LOOK.lists[kind],
  pick(kind, v = Look.set[kind].v) { const l = Look.list(kind), s = Look.set[kind]; return v < 0 ? null : l[v] ? Look.read(l[v]) : v === l.length ? Look.win(kind) : Look.mine(kind, s.hue, s.power); },
  theme(set = Look.set) { const v = set.ground.v; return v < LOOK.lists.ground.length && Look.kinds.every(k => set[k].v === v) ? v : -1; },
  circle: set => { const t = Look.theme(set); return t < 0 ? LOOK.lists.ground.length : t; },
  dress(i) { for (const k of Look.kinds) if (i < LOOK.lists.ground.length) Look.set[k].v = i; else Object.assign(Look.set[k], Look.mix[k]); Look.changed(); },
  remember() { if (!Look.chosen && Look.theme() < 0) Look.mix = Object.fromEntries(Look.kinds.map(k => [k, { ...Look.set[k] }])); },
  mixFace() {
    const of = k => { const { v, hue, power } = Look.mix[k], l = Look.list(k); return v < 0 ? null : v > l.length ? Look.mine(k, hue, power) : Look.pick(k, v); };
    const g = of('ground'), t = of('accent'), [h, s] = Look.hsl(t);
    return [g, of('arc') || (Look.lum(g) > LOOK.light ? t : Look.at(h, s, Look.second(t) - .05)), t].map(Look.css);
  },
  isOwn: kind => Look.set[kind].v > Look.list(kind).length,
  lines(kind) {
    const s = Look.set[kind];
    if (Look.isOwn(kind)) return { hue: s.hue, power: s.power };
    const [h, sat, l] = Look.hsl(Look.pick(kind) || Look.pick('accent'));
    const p = sat < .08 ? 0 : kind === 'ground' ? sat / LOOK.ownSat : (LOOK.pale - l) / (LOOK.pale - LOOK.vivid);
    return { hue: Math.round(h) % 360, power: Math.round(100 * Math.min(1, Math.max(0, p))) };
  },
  card: () => Look.pick('ground'),
  between: (a, b, x, y, v) => Math.exp(Math.log(a) + (Math.log(b) - Math.log(a)) * (Math.log(v) - Math.log(x)) / (Math.log(y) - Math.log(x))),
  second(top) { const [a, b, , , e] = K.colors.order.map(x => Look.lum(Look.read(x)) + .05); return Look.between(e, Look.lum(top) + .05, e, a, b); },

  compute() {
    const C = K.colors, to255 = Look.to255, bytes = Look.bytes;
    const solid = Look.card(), glassAlpha = 1 - Look.set.glass / 100, day = Look.lum(solid) > LOOK.light;
    const seen = solid.map(v => v * glassAlpha + (day ? 1 - LOOK.behind : LOOK.behind) * (1 - glassAlpha));
    const k = (Look.lum(seen) + .05) / .05;
    const base = C.order.map(x => Look.lum(Look.read(x)) + .05), top = Look.pick('accent'), [h, s] = Look.hsl(top);
    const white = s < .08 && Look.lum(top) > .5, high = Look.lum(top) + .05, second = Look.second(top);
    const levels = kv => {
      if (day) return b => (b === base[1] ? high - .05 : Math.max(.003, kv * .05 * .05 / b - .05));
      const low = Math.min(base[4] * kv, white ? second / 1.08 : .62);
      const roof = white ? second : Math.max(second, Math.min(low * (1.5 - .3 * Look.set.glass / LOOK.maxGlass), .9));
      return b => (b < base[4] ? low * b / base[4] : b === base[1] ? second : Look.between(low, roof, base[4], base[1], b)) - .05;
    };
    const now = levels(k), firm = levels((Look.lum(solid) + .05) / .05);
    const grey = (b, i) => to255(i ? Look.vivid(h, s * LOOK.tint[i], firm(b), now(b)) : top);
    const same = Look.css(top) === C.order[0] && k === 1;
    const [p1, p2, p3, p4, p5, p6] = base.map((b, i) => (same ? bytes(C.order[i]) : grey(b, i)));
    const t1 = same ? bytes(C.t1) : to255(top);
    const baseDot = same ? bytes('#525252') : grey(Look.lum(Look.read('#525252')) + .05, 5);
    const baseDotBusy = same ? bytes('#6c6c6c') : grey(Look.lum(Look.read('#6c6c6c')) + .05, 5);
    const mix = (c, w) => c.map(v => v + ((day ? 0 : 1) - v) * w);
    const legible = c => to255(day ? Look.lower(c, k * .05 / 4.5 - .05) : Look.lift(c, LOOK.least));
    const over = day ? [0, 0, 0] : [255, 255, 255];
    const tip = day ? to255(mix(solid, .07)) : [26, 26, 26];
    const ground = to255(solid);
    const pop = to255(mix(solid, 18 / 255));
    const arcPick = Look.pick('arc'), arc = arcPick ? to255(arcPick) : p2;
    const g = Look.set.glass / LOOK.maxGlass;
    const haloRgb = day ? [255, 255, 255] : [0, 0, 0];
    const haloA1 = .6 * g, haloA2 = .5 * g, arcHaloA = .5 * g;

    const ownPair = n => {
      const own = Look.pick(n); if (!own) return null;
      const [ch, cs] = Look.hsl(own), l = Look.lum(own);
      const low = day ? own.map((v, i) => v + (solid[i] - v) * .35) : Look.at(ch, cs, Math.min(l * .8, Math.max(l * .4, now(base[5]))));
      return [to255(own), to255(low)];
    };
    const pr = ownPair('presets');
    const presets = pr ? pr[0] : p3, presetsLow = pr ? pr[1] : p5;
    const ct = ownPair('controls');
    const controls = ct ? ct[0] : p1, controlsLow = ct ? ct[1] : p6;
    const controlsPause = ct ? ct[0] : p3, controlsResume = ct ? ct[0] : p2, controlsStop = ct ? ct[1] : p5;
    const lbOwn = Look.pick('labels'), lb = ownPair('labels');
    const labels = lb ? lb[0] : p5, labelsLow = lb ? lb[1] : p6;
    const labelsHigh = lbOwn ? (() => { const [lh, ls] = Look.hsl(lbOwn), l = Look.lum(lbOwn); return to255(Look.at(lh, ls, day ? l * .35 : Math.min(.95, l * 1.8 + .02))); })() : p3;
    const labelsTime = lb ? lb[0] : p4, labelsSign = lb ? lb[0] : p3, labelsSignOn = lb ? lb[0] : t1;
    const dot = lb ? lb[1] : baseDot, dotBusy = lb ? lb[0] : baseDotBusy, dotOn = lb ? lb[1] : p6;
    const hvPick = Look.pick('hover'), hv = hvPick ? to255(hvPick) : t1;
    const ui = legible(top), uiHv = legible(hvPick || top);
    const red = Look.read(LOOK.red[0]), end = Math.hypot(...top.map((v, i) => v - red[i])) < LOOK.near ? LOOK.inverse : LOOK.red;
    const dark = day && end === LOOK.inverse;
    const accent = dark ? [17, 17, 17] : bytes(end[0]), accentLow = dark ? [85, 85, 85] : bytes(end[1]);

    return {
      ground, glassAlpha, over, tip, pop,
      p1, p2, p3, p4, p5, p6, t1, dot, dotBusy, dotOn,
      arc, hv, ui, uiHv, accent, accentLow,
      presets, presetsLow, controls, controlsLow, controlsPause, controlsResume, controlsStop,
      labels, labelsLow, labelsHigh, labelsTime, labelsSign, labelsSignOn,
      haloRgb, haloA1, haloA2, arcHaloA,
    };
  },

  apply(pal) {
    const r = document.documentElement.style, put = (k, v) => r.setProperty('--' + k, v), hex = Look.hex;
    for (const k of ['p1', 'p2', 'p3', 'p4', 'p5', 'p6', 't1', 'dot', 'dotBusy', 'dotOn',
      'tip', 'pop', 'arc', 'presets', 'presetsLow', 'controls', 'controlsLow',
      'controlsPause', 'controlsResume', 'controlsStop', 'labels', 'labelsLow', 'labelsHigh',
      'labelsTime', 'labelsSign', 'labelsSignOn', 'hv', 'ui', 'uiHv', 'accent', 'accentLow']) {
      put(k, hex(pal[k]));
    }
    const g = hex(pal.ground);
    put('solid', g); put('glass', g);
    put('card', pal.glassAlpha < .999 ? `rgb(${pal.ground.map(Math.round).join(' ')} / ${pal.glassAlpha.toFixed(4)})` : g);
    put('over', pal.over.map(Math.round).join(' '));
    const hrgb = pal.haloRgb.map(Math.round).join(' ');
    put('halo', pal.haloA1 > .001 || pal.haloA2 > .001 ? `0 0 2px rgb(${hrgb} / ${pal.haloA1.toFixed(3)}),0 0 7px rgb(${hrgb} / ${pal.haloA2.toFixed(3)})` : 'none');
    put('arcHalo', pal.arcHaloA > .001 ? `drop-shadow(0 0 3px rgb(${hrgb} / ${pal.arcHaloA.toFixed(3)}))` : 'none');
  },

  paint() {
    const visible = (typeof sm !== 'undefined' && sm.vis !== 'hidden') || Look.on;
    Fade.set(Look.compute(), visible, !!Look.drag, performance.now());
  },

  /* ---- card markup and state ---- */
  HUES: [0, 60, 120, 180, 240, 300, 360].map(x => `hsl(${x} 75% 62%)`).join(),
  face(kind, v) {
    if (v > Look.list(kind).length) return `conic-gradient(${Look.HUES})`;
    return Look.css(Look.pick(kind, v));
  },
  html() {
    const line = key => `<div class="line" data-line="${key}"><i></i><b></b></div>`;
    return [
      ['<div class="tabs">' + LOOK_TABS.map(([k, , sign]) => `<button data-tab="${k}">${sign}</button>`).join('') + '</div>', 16],
      ['<div class="name"><span></span><button data-v="-1">Same as Time<b></b></button></div>', 53],
      ['<div class="sws">' + Array.from({ length: LOOK.lists.ground.length + 2 }, (_, i) => `<button data-v="${i}"><b></b></button>`).join('') + '</div>', 83],
      ['<div class="themes">' + [...LOOK.lists.ground, 'mix'].map((_, i) => `<button data-theme="${i}"><svg viewBox="0 0 28 28"><circle cx="14" cy="14" r="14" fill="var(--g)"/><path d="M14 5.5a8.5 8.5 0 1 1-8.1 5.9" fill="none" stroke="var(--a)" stroke-width="2.4" stroke-linecap="round"/><circle cx="14" cy="14" r="3.6" fill="var(--t)"/></svg></button>`).join('') + '</div>', 100],
      [line('hue'), 121],
      [line('power'), 142],
      ['<div class="row"><span>See-through</span>' + line('glass') + '</div>', 169],
      ['<button class="tick" data-tick="once">One beep in games<b></b></button>', 195],
      ['<button class="tick" data-tick="auto">Start with Windows<b></b></button>', 219],
      ['<button class="shortcut" data-shortcut><span>Shortcut</span><span class="val"></span></button>', 243],
    ].map(([h, y]) => h.replace('>', ` style="top:${y}px">`)).join('');
  },
  max: { hue: 359, power: 100, glass: LOOK.maxGlass },
  value: key => (key === 'glass' ? Look.set.glass : Look.lines(Look.tab)[key]),
  slide(key, v) {
    v = Math.round(Math.min(Look.max[key], Math.max(0, v)));
    if (key === 'glass') Look.set.glass = v;
    else {
      const s = Look.set[Look.tab];
      if (!Look.isOwn(Look.tab)) { const l = Look.lines(Look.tab); s.v = Look.list(Look.tab).length + 1; s.hue = l.power ? l.hue : s.hue; s.power = l.power || LOOK.own[Look.tab][1]; }
      s[key] = v;
    }
    Look.changed();
  },
  changed() { Look.remember(); Look.paint(); Look.save(); render(); },
  save() {
    try {
      localStorage.setItem(LOOK.key, JSON.stringify({
        ...(Look.chosen || Look.set),
        mix: Look.mix,
        hotkey: Look.hotkey ? Hotkey.label(Look.hotkey) : 'off',
      }));
    } catch (e) { /* ignore */ }
  },
  load() {
    try {
      const o = JSON.parse(localStorage.getItem(LOOK.key)); if (!o) return;
      const n = (to, from, k, max, min = 0) => { if (from && Number.isInteger(from[k]) && from[k] >= min && from[k] <= max) to[k] = from[k]; };
      n(Look.set, o, 'glass', LOOK.maxGlass);
      const all = (to, from) => { for (const k of Look.kinds) { n(to[k], from[k], 'v', Look.list(k).length + 1, k in LOOK.follow ? -1 : 0); n(to[k], from[k], 'hue', 359); n(to[k], from[k], 'power', 100); } };
      if (o.mix) { const m = structuredClone(Look.set); all(m, o.mix); if (Look.theme(m) < 0) Look.mix = Object.fromEntries(Look.kinds.map(k => [k, m[k]])); }
      all(Look.set, o);
      if (o.hotkey === 'off') Look.hotkey = null;
      else if (typeof o.hotkey === 'string') Look.hotkey = Hotkey.parse(o.hotkey) || Hotkey.DEFAULT;
      else Look.hotkey = Hotkey.DEFAULT;
      Look.remember();
    } catch (e) { /* defaults */ }
  },
  place() {
    const g = Geo.rect(app.place, K.expanded), z = LOOK.card, right = g.x + g.w + LOOK.gap + z.w + K.gap <= Geo.W();
    Look.side = right ? 'right' : 'left';
    Look.wide = !right && g.y < K.row.off + K.row.btn / 2 + 2 + K.tip.over;
    const gap = Look.wide ? LOOK.gapWide : LOOK.gap;
    return { x: right ? g.x + g.w + gap : g.x - gap - z.w, y: g.y, w: z.w, h: z.h };
  },
  running(c, now) {
    if (c.kind === 'paused') return { ...c, kind: 'running', deadline: now + c.leftMs };
    return c.kind === 'idle' ? { ...c, kind: 'running', total: LOOK.sample.total, base: LOOK.sample.total, deadline: now + LOOK.sample.left * 1000 } : c;
  },
  stands: () => Look.on && !app.edit && (Look.tab === 'arc' ? ['idle', 'paused'] : Look.tab === 'presets' ? ['running', 'paused', 'finished'] : []).includes(app.core.cd[app.view].kind),
  stand: (c, now) => (!Look.stands() ? c : Look.tab === 'arc' ? Look.running(c, now) : { ...c, kind: 'idle' }),
  takesLeft: () => Look.on && (Look.place(), Look.side === 'left' && !Look.wide),
  holds() {
    if (!Look.on || !ptr.known) return false;
    const r = Look.place(), g = Geo.rect(app.place, K.expanded);
    return ptr.x >= Math.min(r.x, g.x) && ptr.x < Math.max(r.x + r.w, g.x + g.w) && ptr.y >= Math.min(r.y, g.y) && ptr.y < Math.max(r.y + r.h, g.y + g.h);
  },
  render() {
    const el = $('#cSet'), ex = $('#cEx'), mark = Look.chosen || Look.set, kind = Look.tab, whole = kind === 'theme';
    el.classList.toggle('on', Look.on); el.classList.toggle('whole', whole); ex.classList.toggle('look', Look.on);
    if (!Look.on) { delete ex.dataset.hot; Look.ghost(false); return; }
    const r = Look.place(), d = PanelDrag.moved ? PanelDrag : { dx: 0, dy: 0 };
    el.classList.toggle('held', PanelDrag.moved); el.style.left = r.x + d.dx + 'px'; el.style.top = r.y + d.dy + 'px';
    $$('[data-tab]', el).forEach(b => {
      const k = b.dataset.tab; b.classList.toggle('on', k === kind);
      if (k === 'theme') { b.style.setProperty('--l', 'var(--labels)'); return; }
      b.style.color = `var(--${k === 'accent' ? 'p1' : k === 'ground' ? 'p5' : k === 'arc' ? 'arc' : k === 'hover' ? 'hv' : k})`;
      b.classList.toggle('faint', Look.faint(k));
    });
    $('.gr', el).style.background = Look.face('ground', Look.set.ground.v);
    const at = Look.point || kind, same = $('.name button', el);
    setText($('.name span', el), LOOK_TABS.find(g => g[0] === at)[1]);
    same.style.display = kind in LOOK.follow && at === kind ? '' : 'none';
    same.classList.toggle('on', !whole && mark[kind].v < 0);
    const idle = $('#exRow').classList.contains('idle');
    const hot = Look.point && !['hover', 'theme'].includes(Look.point) && Look.point !== (idle ? 'arc' : 'presets') ? Look.point : '';
    if ((ex.dataset.hot || '') !== hot) { if (hot) ex.dataset.hot = hot; else delete ex.dataset.hot; }
    Look.ghost(at === 'hover');
    if (whole) {
      const now = Look.circle(mark), last = LOOK.lists.ground.length, mix = Look.mix && Look.mixFace();
      $('.themes', el).classList.toggle('six', !!mix);
      $$('[data-theme]', el).forEach(b => {
        const i = +b.dataset.theme; b.classList.toggle('on', i === now);
        if (i < last || mix) ['ground', 'arc', 'accent'].forEach((k, n) => b.style.setProperty(['--g', '--a', '--t'][n], i < last ? Look.list(k)[i] : mix[n]));
      });
    } else $$('.sws button', el).forEach(b => {
      const v = +b.dataset.v, f = Look.face(kind, v), dot = b.firstChild;
      b.classList.toggle('on', v === mark[kind].v); b.classList.toggle('win', v === Look.list(kind).length);
      if (b.dataset.face !== f) { b.dataset.face = f; dot.style.background = f; }
    });
    $('[data-tick=once]', el).classList.toggle('on', app.core.gamesOnce);
    $('[data-tick=auto]', el).classList.toggle('on', app.autostart);
    const sc = $('.shortcut', el), val = $('.val', sc), scText = Look.recording ? 'Press key' : Hotkey.label(Look.hotkey);
    sc.classList.toggle('rec', Look.recording);
    setText(val, scText);
    if (val.dataset.fit !== scText) {
      val.dataset.fit = scText;
      val.style.fontSize = '';
      const labelW = sc.firstElementChild.getBoundingClientRect().width;
      const valW = val.getBoundingClientRect().width;
      const room = 176 - labelW - 12 - 5;
      if (valW > room) val.style.fontSize = (13 * Math.max(1, room) / valW).toFixed(2) + 'px';
    }
    for (const l of $$('.line', el)) {
      const key = l.dataset.line; if (whole && key !== 'glass') continue;
      l.classList.toggle('rest', key !== 'glass' && !Look.isOwn(kind));
      $('b', l).style.left = Look.value(key) / Look.max[key] * 100 + '%';
    }
    if (whole) return;
    const h = Look.lines(kind).hue;
    $('[data-line=power]', el).style.setProperty('--trk', kind === 'ground'
      ? `linear-gradient(90deg,hsl(${h} 0% 40%),hsl(${h} 60% 45%))`
      : `linear-gradient(90deg,${[0, 50, 100].map(p => Look.css(Look.mine(kind, h, p))).join()})`);
  },
  faint(k) {
    const c = k === 'ground' ? null : Look.pick(k) || (['p1', 'p2', 't1'].includes(LOOK.follow[k]) ? Look.pick('accent') : null);
    if (!c) return false;
    const [a, b] = [Look.lum(c), Look.lum(Look.card())].sort((x, y) => y - x);
    return (a + .05) / (b + .05) < 1.8;
  },
  ghost(on) {
    const ex = $('#cEx'), g = $('#ghost');
    on = on && !ex.matches(':hover') && !PanelDrag.moved;
    const all = on ? ['#exRow .b', '#startBtn', '#pinBtn', '#exLevel'].flatMap(q => $$(q, ex)).filter(e => e.getBoundingClientRect().width) : [];
    const to = all.length ? all[Math.floor(performance.now() / LOOK.walk) % all.length] : null;
    $$('[data-lit]', ex).forEach(e => { if (e !== to) delete e.dataset.lit; });
    g.classList.toggle('on', !!to);
    if (!to) return;
    const r = to.getBoundingClientRect();
    to.dataset.lit = '';
    g.style.transform = `translate(${r.x + r.width * .62}px,${r.y + r.height * .55}px)`;
  },
  wear(kind, v) {
    Look.set[kind].v = v;
    if (kind === 'ground') {
      const g = Look.lum(Look.card()), far = c => { const l = Look.lum(c); return (Math.max(l, g) + .05) / (Math.min(l, g) + .05); };
      for (const k of Look.kinds.slice(1)) {
        const c = Look.pick(k);
        if (c && far(c) < LOOK.lost) { const l = Look.list(k).map(x => far(Look.read(x))); Look.set[k].v = l.indexOf(Math.max(...l)); }
      }
    }
    Look.changed();
  },
  preview(b) {
    const set = Look.chosen || Look.set, i = b && +(b.dataset.theme ?? b.dataset.v);
    const same = !b || i === (b.dataset.theme ? Look.circle(set) : set[Look.tab].v), id = same ? '' : Look.tab + i;
    if (id === Look.tried) return;
    Look.tried = id; Look.set = set; Look.chosen = null;
    if (same) { Look.paint(); render(); return; }
    Look.chosen = set; Look.set = structuredClone(set);
    if (b.dataset.theme) Look.dress(i); else Look.wear(Look.tab, i);
  },
  choose(kind) { Look.tab = kind; render(); },
  groupOf(t) {
    const is = q => t.closest(q);
    return is('[data-act=preset]') ? 'presets' : is('#startBtn,#exRow .b') ? 'controls' : is('#exTop>*,.cap,#exTotal,#exClock') ? 'labels' : is('.reel,.colon') ? 'accent' : null;
  },
  model() {
    const ex = $('#cEx'), stop = e => { if (Look.on && !e.button) { e.stopPropagation(); return true; } return false; };
    const inside = (q, e) => { const r = $(q).getBoundingClientRect(); return r.width > 0 && e.clientX >= r.left && e.clientX < r.right && e.clientY >= r.top && e.clientY < r.bottom; };
    ex.addEventListener('mousedown', e => { if (Look.on && !e.button && Look.groupOf(e.target)) e.stopPropagation(); }, true);
    ex.addEventListener('click', e => { if (stop(e)) Look.choose(Look.groupOf(e.target) || (inside('#exNum', e) ? 'accent' : inside('#exClock', e) || inside('#exTotal', e) ? 'labels' : e.target.closest('#ring') ? 'arc' : 'ground')); }, true);
    ex.addEventListener('wheel', e => { if (Look.stands() && !e.target.closest('#exLevel,.rw')) { e.preventDefault(); e.stopPropagation(); } }, { capture: true, passive: false });
  },
  open() {
    if (app.game) return;
    Presets.close(); Tip.reset(true);
    if (sm.vis !== 'expanded') { app.view = sm.vis === 'preview' ? previewIds()[0] || 'main' : app.view; Look.on = true; PanelSM.setVis(sm, env, 'expanded'); lookAt(app.view); }
    Look.on = true; PanelSM.reeval(sm, env); render();
  },
  close() {
    if (!Look.on) return;
    Look.preview(null);
    Look.on = false; Look.recording = false; Look.drag = Look.point = null; Look.tab = 'theme';
    PanelSM.reeval(sm, env); render();
  },
  start() {
    const el = $('#cSet'), z = LOOK.card;
    el.innerHTML = Look.html(); el.style.width = z.w + 'px'; el.style.height = z.h + 'px';
    $('[data-line=hue]', el).style.setProperty('--trk', `linear-gradient(90deg,${Look.HUES})`);
    Look.load(); Fade.init(Look.compute()); Look.model();
    el.addEventListener('mousemove', e => {
      const b = e.target.closest('[data-tab]'), k = b && !e.buttons ? b.dataset.tab : null;
      if (k !== Look.point) { Look.point = k; render(); }
      if (!e.buttons) Look.preview(e.target.closest('[data-theme],[data-v]'));
    });
    el.addEventListener('mouseleave', () => { Look.point = null; Look.preview(null); render(); });
    const at = (l, e) => { const r = l.getBoundingClientRect(); Look.slide(l.dataset.line, (e.clientX - r.left) / r.width * Look.max[l.dataset.line]); };
    Look.dragMove = e => { if (Look.drag) { if (e.buttons & 1) at(Look.drag, e); else Look.dragEnd(); } };
    Look.dragEnd = () => { if (!Look.drag) return; Look.drag = null; Fade.release(); };
    el.addEventListener('mousedown', e => {
      if (Look.recording && !e.target.closest('.shortcut')) { Look.recording = false; Look.render(); }
      const l = e.target.closest('.line');
      if (l && !e.button) { Look.drag = l; at(l, e); }
    });
    addEventListener('mousedown', e => {
      if (Look.recording && !e.target.closest('#cSet')) { Look.recording = false; Look.render(); }
    }, true);
    addEventListener('mousemove', e => Look.dragMove(e));
    addEventListener('mouseup', () => Look.dragEnd());
    addEventListener('blur', () => { if (Look.recording) { Look.recording = false; Look.render(); } });
    el.addEventListener('wheel', e => {
      e.preventDefault();
      const l = e.target.closest('.line'), k = l && l.dataset.line;
      if (l) Look.slide(k, Look.value(k) + (e.deltaY < 0 ? 1 : -1) * LOOK.wheel[k]);
    }, { passive: false });
    el.addEventListener('contextmenu', e => e.preventDefault());
    el.addEventListener('click', e => {
      const b = e.target.closest('button'); if (!b) return;
      Look.preview(null);
      if (b.dataset.tab) Look.choose(b.dataset.tab);
      else if (b.dataset.theme) Look.dress(+b.dataset.theme);
      else if (b.dataset.tick === 'once') dispatch({ t: 'gamesOnce', on: !app.core.gamesOnce });
      else if (b.dataset.tick === 'auto') { app.autostart = !app.autostart; render(); }
      else if ('shortcut' in b.dataset) { Look.recording = !Look.recording; Look.render(); }
      else Look.wear(Look.tab, +b.dataset.v);
    });
    addEventListener('keydown', e => {
      if (Look.on && Look.recording) {
        e.preventDefault();
        e.stopImmediatePropagation();
        if (Hotkey.PURE_MODS.has(e.code)) return;
        if (e.code === 'Escape') { Look.recording = false; render(); return; }
        if (e.code === 'Backspace' && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
          Look.hotkey = null; Look.recording = false; Look.save(); render(); return;
        }
        const hk = Hotkey.fromEvent(e);
        if (hk) { Look.hotkey = hk; Look.recording = false; Look.save(); render(); }
        return;
      }
      if (Look.on && e.key === 'Escape' && !Tray.isOpen() && !app.edit && Presets.at == null) {
        e.preventDefault();
        e.stopImmediatePropagation();
        Look.close();
        return;
      }
      if (Look.hotkey && !e.repeat && !app.game && Hotkey.matches(Look.hotkey, e)) {
        e.preventDefault();
        e.stopImmediatePropagation();
        shortcut();
      }
    }, true);
  },
};
