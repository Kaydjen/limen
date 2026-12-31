'use strict';
/* Lessons: drag, click, scroll, right-click. One hint at a time beside the timer; what the visitor has already done is not taught. */
const Lessons = (() => {
  const mouse = inner => `<svg viewBox="0 0 28 40" width="28">${inner}<rect x="2" y="2" width="24" height="36" rx="12"/><path d="M2 16h24"/></svg>`;
  const LIST = [
    { id: 'drag', text: 'Drag it to any edge', fits: () => true,
      icon: '<svg viewBox="0 0 56 40" width="56"><rect x="2" y="3" width="52" height="34" rx="6"/><g class="carry"><rect class="fill" x="20" y="28" width="16" height="6" rx="3"/><path class="hand" d="M29 30v9.5l2.5-2.2 1.5 3 1.8-.9-1.5-2.9 3.2-.4z"/></g></svg>' },
    { id: 'click', text: 'Click to open', fits: () => sm.vis === 'preview',
      icon: mouse('<path class="fill press" d="M14 2v14H2v-2A12 12 0 0 1 14 2z"/><path d="M14 2v14"/>') },
    { id: 'wheel', text: 'Scroll to set the time', fits: () => sm.vis === 'expanded' && !$('#pick').classList.contains('off'),
      icon: mouse('').replace('<path d="M2 16h24"/>', '<path class="roll" d="M14 10v4"/>') },
    { id: 'menu', text: 'Right-click for settings', fits: () => true,
      icon: mouse('<path class="fill press" d="M14 2v14h12v-2A12 12 0 0 0 14 2z"/><path d="M14 2v14"/>') },
  ];
  const GAP = 12, FIRST = 350, NEXT = 600;
  const done = new Set(), el = document.createElement('div');
  el.id = 'lesson';
  document.body.append(el);
  let shown = null, wanted = '', at = 0;

  const busy = () => !app.found || sm.vis === 'hidden' || PanelDrag.moved || Tray.isOpen() || Look.on || Presets.at != null || row.open || pending();

  function place() {
    const g = Geo.rect(app.place, sizeFor(sm.vis === 'expanded' ? 'ex' : 'pv')), w = el.offsetWidth, h = el.offsetHeight;
    const x = Math.min(Math.max(g.x + g.w / 2 - w / 2, K.gap), Geo.W() - w - K.gap);
    const y = g.y - GAP - h >= GAP ? g.y - GAP - h : g.y + g.h + GAP;
    el.style.transform = `translate(${Math.round(x)}px,${Math.round(y)}px)`;
  }

  return {
    did(id) { done.add(id); },
    left: () => done.size < LIST.length,
    render() {
      if (done.size === LIST.length && !shown) return;
      const now = performance.now(), want = busy() ? null : LIST.find(l => !done.has(l.id) && l.fits()) || null;
      const key = want ? want.id + sm.vis : '';   // the big panel opened over a hint: the hint finds a new place
      if (key !== wanted) { wanted = key; at = now + (shown && shown !== want ? NEXT : FIRST); if (shown) { shown = null; el.classList.remove('on'); } }
      if (want && !shown && now >= at) {
        shown = want; el.innerHTML = want.icon + `<span>${want.text}</span>`; place(); el.classList.add('on');
      }
    },
    moved() { if (shown) place(); },
  };
})();
