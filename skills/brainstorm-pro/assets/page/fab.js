import { $, coarse, el, RING, TEXTAREA, writeClipboard } from './dom.js';
import { markAnswered } from './leave.js';
import { t } from './i18n.js';

// A document section, flat: 56 px between two of them (main's gap and this margin).
export const CARD = 'grid min-w-0 grid-cols-[minmax(0,1fr)] gap-3.5 [article+&]:mt-[42px]';
// The interview's questions are the shortcuts' targets, so only they carry the ring (a document card is not one). A line separates one question
// from the next, and one still missing its answer (.attention) is outlined with a shadow, so the ring can show with it.
export const INTERVIEW_CARD = 'grid min-w-0 gap-5 pt-7 pb-6 border-base-300 [article+&]:border-t transition-[box-shadow] duration-200 motion-reduce:transition-none [&.attention]:[box-shadow:0_0_0_2px_var(--color-warning),0_0_0_6px_color-mix(in_oklab,var(--color-warning)_22%,transparent)] ' + RING;
export const main = $('#main');
export const fit = (ta) => {
  ta.style.height = 'auto';
  if (ta.value && ta.offsetParent) ta.style.height = ta.scrollHeight + 2 + 'px';
};

// The action bar's message, copy fallback and drafts, used by both modes. Served by render-interview.mjs --serve, a page sends its text to Claude itself; opened as a file, it copies the text for pasting.
export const sendMode = !!(D && D.send);
export const fabMsg = el('p', { class: 'alert alert-soft block max-w-[min(24rem,calc(100vw-32px))] text-[15px] leading-normal px-3 py-2 shadow-lg empty:hidden', role: 'status' });
export const out = el('textarea', { id: 'out', class: TEXTAREA + ' w-[min(26rem,calc(100vw-32px))]! font-mono text-[13px]! max-h-[40vh] bg-code shadow-lg', readonly: true, hidden: true, 'aria-label': t('pasteBox') });
// Once copied by hand the box has done its job; hidden after the event, so the copy still takes the selection.
out.addEventListener('copy', () => setTimeout(() => { out.hidden = true; }));
// The message and the copy box, one under the other below the header on the right, at the page padding (which grows past --page-w).
export const notice = el('div', { class: 'fixed z-20 top-[calc(var(--head)+12px)] right-[max(var(--gutter),calc(50vw-var(--page-w)/2+var(--gutter)))] flex flex-col items-end gap-2' }, fabMsg, out);
// A kept message survives a plain clear (typing, a refresh); another message replaces it. After lockPage nothing changes it.
let keptMsg = false;
let pageSent = false;
export const say = (kind, ...parts) => {
  if (pageSent) return;
  const clearing = !kind && !parts.some(Boolean);
  if (clearing && (keptMsg || (!fabMsg.dataset.kind && !fabMsg.firstChild))) return;
  keptMsg = false;
  fabMsg.dataset.kind = kind || '';
  fabMsg.classList.toggle('alert-success', kind === 'ok');
  fabMsg.classList.toggle('alert-warning', kind === 'warn');
  fabMsg.replaceChildren(...parts);
};
export const sayKept = (kind, text) => {
  say(kind, text);
  keptMsg = true;
};
export const dropKept = () => {
  if (!keptMsg) return;
  keptMsg = false;
  say('');
};
// The content and `others` take no input (`on`), or take it again.
export const holdPage = (on, ...others) => { for (const node of [main, ...others]) node.inert = on; };
// The answer is sent and the tab is still open: the content and `others` take no input, every action button is off and the message stays.
export const lockPage = (...others) => {
  pageSent = true;
  holdPage(true, ...others);
  for (const b of document.querySelectorAll('aside button, [data-adders] button')) b.disabled = true;
};
export const isLocked = () => pageSent;
// On a touch screen a fixed `bar` is hidden while the keyboard is open: iOS draws its own buttons over it. The keyboard is open when a box has the
// focus and the visible height is well under the tallest seen at this width (a focus alone can come without a keyboard, after the photo picker).
const hideWhileTyping = (bar) => {
  if (!coarse()) return;
  const view = window.visualViewport;
  const tallest = {};
  const update = () => {
    const height = view.height * view.scale;
    tallest[innerWidth] = Math.max(tallest[innerWidth] || 0, height);
    const typing = document.activeElement.matches('textarea:not([readonly])') && height < tallest[innerWidth] * 0.8;
    bar.style.visibility = typing && getComputedStyle(bar).position === 'fixed' ? 'hidden' : '';
  };
  update();
  view.addEventListener('resize', update);
  for (const type of ['focusin', 'focusout']) document.addEventListener(type, () => setTimeout(update));
};
// While `bar` is fixed at the bottom of the window, a box scrolled into view stays above it; `pad` also ends the page with room for it.
export const roomFor = (bar, pad) => {
  hideWhileTyping(bar);
  new ResizeObserver(() => {
    const room = getComputedStyle(bar).position === 'fixed' ? bar.offsetHeight + 12 + 'px' : '';
    document.documentElement.style.scrollPaddingBottom = room;
    if (pad) document.body.style.paddingBottom = room;
  }).observe(bar);
};
// A message that clears itself after `ms`, unless something else has replaced it.
export const sayFor = (kind, text, ms) => {
  say(kind, text);
  setTimeout(() => { if (fabMsg.textContent === text) say(''); }, ms);
};
export const copyText = async (text) => {
  out.value = text;
  const ok = await writeClipboard(text);
  out.hidden = ok;
  if (ok) markAnswered();
  else { out.focus(); out.select(); }
  return ok;
};
export const postText = async (text, notes) => {
  const r = await fetch(D.send, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ text, notes }) });
  if (!r.ok) throw new Error('HTTP ' + r.status);
};
// Drafts are kept in this browser per page file, so a reload or a closed tab loses nothing.
export const storage = (key) => ({
  get: () => { try { return JSON.parse(localStorage.getItem(key) || 'null'); } catch (e) { return null; } },
  set: (v) => { try { if (v) localStorage.setItem(key, JSON.stringify(v)); else localStorage.removeItem(key); } catch (e) { /* storage blocked */ } },
});
