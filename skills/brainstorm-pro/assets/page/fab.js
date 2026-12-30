import { $, el, RING, TEXTAREA, writeClipboard } from './dom.js';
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
export const say = (kind, ...parts) => {
  if (!kind && !parts.length && !fabMsg.dataset.kind && !fabMsg.firstChild) return;
  fabMsg.dataset.kind = kind || '';
  fabMsg.classList.toggle('alert-success', kind === 'ok');
  fabMsg.classList.toggle('alert-warning', kind === 'warn');
  fabMsg.replaceChildren(...parts);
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
