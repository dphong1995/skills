import { btnCls, coarse, el, THUMB, THUMB_DEL, THUMB_IMG, THUMB_NUM } from './dom.js';
import { dropKept, say, sayKept } from './fab.js';
import { showInViewer } from './viewer.js';
import { t } from './i18n.js';

// Images pasted or dropped into a text box: the serve script saves each one and the text gets [Image #N] at the caret. Only references still in the text are sent, as "Image #N: <path>" lines.
export const images = new Map();
const IMG_TYPES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp'];
const IMG_MAX = 20 * 1024 * 1024;
const IMG_REF = /\[(?:Image|Ảnh) #(\d+)\]/g;
const CAN_UPLOAD = !!(D && D.upload);
const imgRefs = (text) => [...new Set([...text.matchAll(IMG_REF)].map((m) => +m[1]))].filter((n) => images.has(n));
export const imgLines = (text) => imgRefs(text).map((n) => 'Image #' + n + ': ' + images.get(n).path);
// One thumbnail per reference in the linked boxes (a hidden box does not count, its text is not sent); × removes the reference from the text.
export const imageStrip = (tas) => {
  const strip = el('div', { class: 'flex flex-wrap gap-1.5 empty:hidden' });
  const thumb = (n) => {
    const { url } = images.get(n);
    const title = t('thumb', n);
    return el('figure', { class: THUMB },
      el('img', { src: url, alt: title, title, class: THUMB_IMG, onclick: () => {
        showInViewer(title, el('div', { class: 'overflow-auto min-h-0 p-4' }, el('img', { src: url, alt: title, class: 'max-w-none mx-auto' })));
      } }),
      el('span', { class: THUMB_NUM, text: '#' + n }),
      el('button', { type: 'button', class: THUMB_DEL, 'aria-label': t('removeImage', title), onclick: () => {
        for (const ta of tas) {
          const ref = new RegExp('\\[(?:Image|Ảnh) #' + n + '\\]', 'g');
          if (!ref.test(ta.value)) continue;
          ta.value = ta.value.replace(ref, '');
          ta.dispatchEvent(new Event('input', { bubbles: true }));
        }
      } }, '×'));
  };
  strip.refresh = () => {
    const ns = imgRefs(tas.map((ta) => (ta.hidden ? '' : ta.value)).join('\n'));
    if (strip.dataset.refs === ns.join()) return;
    strip.dataset.refs = ns.join();
    strip.replaceChildren(...ns.map(thumb));
  };
  for (const ta of tas) ta.addEventListener('input', strip.refresh);
  return strip;
};
// Boxes whose photo picker is open, and the number of uploads running into each box.
const picking = new WeakSet();
const uploading = new WeakMap();
export const imageBusy = (ta) => picking.has(ta) || uploading.has(ta);
// Uploads running anywhere on the page, the last failure among them, and the send waiting for them to end.
let running = 0;
let uploadFailure = null;
let waitingSend = null;
export const uploadsRunning = () => running > 0;
// Runs `send` now, or once every upload has ended; not at all when one of them failed, so the user decides.
export const whenUploaded = (send) => {
  if (!running) return send();
  waitingSend = send;
  sayKept('', t('sendAfterUpload'));
  return null;
};
// Forgets the waiting send and its message; an upload failure it had covered comes back.
export const cancelWaiting = () => {
  if (!waitingSend) return;
  waitingSend = null;
  if (uploadFailure) sayKept('warn', uploadFailure);
  else dropKept();
};
const uploadFailed = (text) => {
  uploadFailure = text;
  sayKept('warn', text);
};
const uploadsEnded = () => {
  const send = waitingSend;
  waitingSend = null;
  if (!send) return;
  if (uploadFailure) sayKept('warn', uploadFailure + ' ' + t('notSent'));
  else {
    dropKept();
    send();
  }
};
// Says on the box that no image is on its way to it any more.
const imageIdle = (ta) => { if (!imageBusy(ta)) ta.dispatchEvent(new Event('imageidle')); };
// Pasted and dropped images go into `ta`. On a touch screen that can upload, returns the "add image" button (with its hidden file input), else null.
export const imageInput = (ta) => {
  let button = null;
  const showUploading = () => {
    if (!button) return;
    button.textContent = t(uploading.has(ta) ? 'uploading' : 'addImage');
    button.setAttribute('aria-busy', String(uploading.has(ta)));
  };
  const take = async (files) => {
    if (!running++) {
      uploadFailure = null;
      dropKept();
    }
    uploading.set(ta, (uploading.get(ta) || 0) + 1);
    showUploading();
    for (const file of files) {
      if (!IMG_TYPES.includes(file.type)) { uploadFailed(t('imageTypes')); continue; }
      if (file.size > IMG_MAX) { uploadFailed(t('imageTooBig')); continue; }
      try {
        const r = await fetch(D.upload, { method: 'POST', headers: { 'Content-Type': file.type }, body: file });
        if (!r.ok) { uploadFailed(t('imageSaveFailed')); continue; }
        const { n, path, url } = await r.json();
        images.set(n, { path, url });
        ta.setRangeText('[Image #' + n + ']', ta.selectionStart, ta.selectionEnd, 'end');
        ta.dispatchEvent(new Event('input', { bubbles: true }));
      } catch (e) { uploadFailed(t('imageNetworkFailed')); }
    }
    const left = uploading.get(ta) - 1;
    if (left) uploading.set(ta, left);
    else uploading.delete(ta);
    showUploading();
    imageIdle(ta);
    if (!--running) uploadsEnded();
  };
  const handle = (e, files, always) => {
    if (!files.length) return;
    if (!CAN_UPLOAD) {
      if (always) e.preventDefault();
      say('warn', t('imageFileMode'));
      return;
    }
    e.preventDefault();
    take(files);
  };
  ta.addEventListener('paste', (e) => handle(e, [...e.clipboardData.files].filter((f) => f.type.startsWith('image/')), false));
  ta.addEventListener('drop', (e) => handle(e, [...e.dataTransfer.files], true));
  if (!CAN_UPLOAD || !coarse()) return null;
  const input = el('input', { type: 'file', accept: IMG_TYPES.join(','), multiple: true, hidden: true, onchange: () => {
    const files = [...input.files];
    // Cleared, so picking the same photo again is a change again.
    input.value = '';
    picking.delete(ta);
    take(files);
  }, oncancel: () => { picking.delete(ta); imageIdle(ta); } });
  // mousedown keeps the focus in the box: an empty passage comment goes away when its box loses it.
  button = el('button', { type: 'button', class: btnCls('', true), onmousedown: (e) => e.preventDefault(), onclick: () => { picking.add(ta); input.click(); } }, t('addImage'));
  return el('div', { 'data-add-image': '', class: 'justify-self-start' }, button, input);
};
// A file dropped outside a text box would open over the page.
const hasFiles = (e) => [...(e.dataTransfer ? e.dataTransfer.types : [])].includes('Files');
document.addEventListener('dragover', (e) => { if (hasFiles(e)) e.preventDefault(); });
document.addEventListener('drop', (e) => {
  if (!hasFiles(e) || e.defaultPrevented) return;
  e.preventDefault();
  say('warn', t('imageDropHint'));
});
