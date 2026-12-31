'use strict';
(() => {
  const frame = document.getElementById('screen');
  const hint = document.getElementById('hint');
  const mobile = document.getElementById('mobile');
  let lastState = null;
  let focusedOnce = false;

  const isMobile = () => getComputedStyle(mobile).display !== 'none';

  function post(msg) {
    if (frame.contentWindow) frame.contentWindow.postMessage(msg, '*');
  }

  function focusFrame() {
    if (isMobile()) return;
    try {
      frame.focus();
      if (frame.contentWindow) frame.contentWindow.focus();
    } catch (e) { /* ignore */ }
    post({ type: 'focus' });
  }

  function toFrame(e) {
    const r = frame.getBoundingClientRect();
    const W = Math.round(r.width), H = Math.round(r.height);
    if (W <= 0 || H <= 0) return null;
    const rawX = e.clientX - r.left, rawY = e.clientY - r.top;
    return {
      x: Math.min(Math.max(rawX, 0), W - 1),
      y: Math.min(Math.max(rawY, 0), H - 1),
      rawX,
      rawY,
    };
  }

  function updateHint(st) {
    if (!st) return;
    lastState = st;
    const r = frame.getBoundingClientRect();
    const sideMargin = Math.min(r.left, window.innerWidth - r.right);
    hint.style.left = '';
    hint.style.top = '';
    if (st.edge === 'bottom' || st.edge === 'top') hint.style.left = st.mid + 'px';
    else hint.style.top = st.mid + 'px';
    hint.className = 'e-' + st.edge + (st.hidden ? ' on' : '') + (st.found ? ' known' : '') + (sideMargin < 82 ? ' narrow' : '');
    hint.setAttribute('aria-hidden', st.hidden ? 'false' : 'true');
  }

  frame.addEventListener('load', () => {
    focusedOnce = true;
    focusFrame();
  });
  if (frame.contentWindow) post({ type: 'focus' });

  window.addEventListener('message', e => {
    if (e.source !== frame.contentWindow || !e.data || typeof e.data !== 'object') return;
    if (e.data.type === 'state') {
      updateHint(e.data);
      if (!focusedOnce) {
        focusedOnce = true;
        focusFrame();
      }
    }
  });

  window.addEventListener('resize', () => updateHint(lastState));

  window.addEventListener('mousemove', e => {
    if (isMobile()) return;
    if (e.target.closest('#links') && !(e.buttons & 1)) {
      post({ type: 'ptrLeave' });
      return;
    }
    const p = toFrame(e);
    if (!p) return;
    post({ type: 'ptr', ...p, buttons: e.buttons });
  });

  window.addEventListener('mousedown', e => {
    if (isMobile() || e.target.closest('#links')) return;
    e.preventDefault();
    const p = toFrame(e);
    if (p) post({ type: 'ptrDown', ...p, buttons: e.buttons });
    focusFrame();
  });

  window.addEventListener('mouseup', e => {
    if (isMobile()) return;
    const p = toFrame(e);
    post({ type: 'ptrUp', ...(p || { x: -1, y: -1, rawX: -1, rawY: -1 }), buttons: e.buttons });
  });

  document.documentElement.addEventListener('mouseleave', () => {
    post({ type: 'ptrLeave' });
  });

  window.addEventListener('blur', () => {
    if (document.activeElement !== frame) post({ type: 'ptrLeave' });
  });

  window.addEventListener('keydown', e => {
    if (isMobile()) return;
    if (e.target.closest('#links a') && (e.key === 'Enter' || e.key === ' ')) return;
    post({
      type: 'key',
      key: e.key,
      code: e.code,
      ctrlKey: e.ctrlKey,
      altKey: e.altKey,
      shiftKey: e.shiftKey,
      metaKey: e.metaKey,
      repeat: e.repeat,
    });
    if (['Insert', 'Space', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(e.code)) {
      e.preventDefault();
    }
  });
})();
