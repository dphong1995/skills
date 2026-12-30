import { t } from './i18n.js';
export const $ = (s, root = document) => root.querySelector(s);
export const el = (tag, props = {}, ...kids) => {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v == null || v === false) continue;
    if (k === 'class') n.className = v;
    else if (k === 'text') n.textContent = v;
    else if (k.startsWith('on')) n.addEventListener(k.slice(2), v);
    else n.setAttribute(k, v === true ? '' : v);
  }
  for (const c of kids.flat()) if (c != null && c !== false) n.append(c);
  return n;
};

// Focuses a note box and scrolls it clear of whatever covers the window's edges (the page's scroll padding); focus alone leaves a covered box where it is.
export const focusNote = (ta) => {
  ta.focus();
  ta.scrollIntoView({ block: 'nearest' });
};
export const kbd = (text, size = 'kbd-sm') => el('kbd', { class: 'kbd ' + size, text });
// True when b follows a in the document.
export const after = (a, b) => !!(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);

// Class sets used in more than one place. daisyUI's color classes take no Tailwind variant, so a variant reads the color variable instead.
export const FOCUS = 'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--color-primary)]';
export const CODE = 'font-mono text-[.86em] bg-code rounded px-[.3em] py-[.05em] wrap-anywhere';
// daisyUI centers a figure inside a card as a flex box, so each figure sets its own display.
export const FIG = 'm-0 min-w-0 overflow-hidden bg-code border border-base-300 rounded-[10px]';
export const CAPTION = 'flex items-center justify-between gap-2 min-h-9 py-[5px] pr-1.5 pl-3.5 border-b border-base-300 text-[13px] leading-normal text-muted';
export const CAP_TEXT = 'min-w-0 wrap-anywhere';
// daisyUI lays an alert's children out as columns; `block` keeps its text flowing as one paragraph.
export const CALLOUT = 'alert alert-warning block bg-transparent text-base-content text-[16px] leading-[1.65] border-0 border-l-[3px] border-solid border-l-[var(--color-warning)] rounded-none shadow-none pl-3.5 pr-0 py-1';
export const LIST = 'm-0 pl-[1.3em] grid gap-0.5';
export const PC = 'pl-[1.1em] -indent-[1.1em] before:inline-block before:w-[1.1em] before:indent-0 before:font-bold';
export const TEXTAREA = 'textarea w-full min-h-0 resize-y text-[16px] leading-normal px-3 py-2';
// Markdown blocks built late (markdown.js, context.js), also listed in the class carrier (viewer.js).
export const TABLE = 'table text-[14.5px] [&_thead]:whitespace-normal [&_th]:align-top [&_td]:align-top [&_th]:px-3.5 [&_td]:px-3.5 [&_th]:py-2 [&_td]:py-2 [&_thead_tr]:bg-surf [&_th]:text-strong';
export const TABLE_WRAP = 'overflow-x-auto border border-base-300 rounded-[10px]';
export const QUOTE = 'grid gap-2 bg-surf border-l-[3px] border-base-300 rounded-r-lg px-4 py-2.5';
export const btnCls = (kind, small) => ['btn', small ? 'btn-xs text-[13px]' : 'btn-sm h-auto min-h-9 px-4 text-[15px]',
  kind === 'primary' ? 'btn-primary' : kind === 'file' ? 'btn-ghost text-primary whitespace-nowrap' : ''].join(' ');
const MAC = /Mac|iP/.test(navigator.platform);
export const KEY_HINT = MAC ? '⌘ Enter' : 'Ctrl Enter';
export const KEY_HINT_SHIFT = MAC ? '⌘⇧ Enter' : 'Ctrl Shift Enter';
// The ring around the shortcuts' current target, kept in the static class strings so Tailwind compiles it at load.
export const RING = 'data-[current=true]:outline-2 data-[current=true]:outline-offset-2 data-[current=true]:outline-[var(--color-primary)]';
export const MARK = 'bg-hl text-inherit rounded-[2px] cursor-pointer data-[active=true]:bg-hl-active';
export const HL_BOX = 'grid gap-1.5 border border-base-300 rounded-box bg-surf p-2 my-1.5';
export const HL_QUOTE_ROW = 'flex items-start gap-2';
export const HL_QUOTE = 'flex-1 min-w-0 text-[15px] text-muted wrap-anywhere';
export const EDIT_TAG = 'flex-1 min-w-0 text-[15px] font-semibold text-muted';
export const NOTE_BTN = btnCls('', true) + ' btn-ghost text-muted font-normal';
export const THUMB = 'relative m-0 grid justify-items-center gap-px';
export const THUMB_IMG = 'block h-16 w-auto max-w-40 object-contain rounded-md border border-base-300 cursor-zoom-in';
export const THUMB_NUM = 'font-mono text-[13px] text-muted';
export const THUMB_DEL = 'btn btn-circle btn-xs absolute -top-1.5 -right-1.5 size-5 min-h-0 p-0';
// A dialog with a box and a backdrop that closes it; closeForm is the Close button with its Esc hint.
export const closeForm = (cls) => el('form', { method: 'dialog', class: cls }, el('button', { class: btnCls() }, t('close'), kbd('Esc', 'kbd-xs')));
export const modal = (boxClass, ...kids) => el('dialog', { class: 'modal' },
  el('div', { class: 'modal-box bg-surf border border-base-300 ' + boxClass }, kids),
  el('form', { method: 'dialog', class: 'modal-backdrop' }, el('button', { text: t('close') })));
// writeText can wait forever for a permission the browser never asks for, so it gets two seconds; then a hidden textarea and execCommand, putting the focus back.
export const writeClipboard = async (text) => {
  try { await Promise.race([navigator.clipboard.writeText(text), new Promise((_, no) => setTimeout(() => no(new Error('timeout')), 2000))]); return true; }
  catch (e) {
    const prev = document.activeElement;
    const sel = getSelection();
    const saved = Array.from({ length: sel.rangeCount }, (_, i) => sel.getRangeAt(i));
    const ta = el('textarea', { readonly: true, 'aria-hidden': 'true', style: 'position:fixed;left:-9999px;top:0;opacity:0' });
    ta.value = text;
    document.body.append(ta);
    ta.select();
    let ok = false;
    try { ok = document.execCommand('copy'); } catch (e2) { ok = false; }
    ta.remove();
    if (prev && prev.focus) prev.focus();
    sel.removeAllRanges();
    for (const r of saved) sel.addRange(r);
    return ok;
  }
};
