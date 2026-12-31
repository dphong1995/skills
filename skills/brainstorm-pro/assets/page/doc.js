import { $, after, btnCls, CALLOUT, el, focusNote, KEY_HINT, KEY_HINT_SHIFT, kbd, NOTE_BTN, RING, TEXTAREA } from './dom.js';
import { plain } from './strings.js';
import { decorate, loadMarked, markedParser } from './markdown.js';
import { codeBlock, mermaidBlock } from './blocks.js';
import { CARD, copyText, fit, holdPage, lockPage, main, notice, postText, roomFor, say, sendMode, storage } from './fab.js';
import { imageInput, images, imageStrip, imgLines, whenUploaded } from './images.js';
import { passages } from './passages.js';
import { formatNote, noteData, previousRound } from './rounds.js';
import { sendChooser } from './chooser.js';
import { shortcuts } from './shortcuts.js';
import { docLayout, labelRows, spyNav } from './doc-layout.js';
import { docKeys } from './doc-keys.js';
import { closeTab, guardLeave } from './leave.js';
import { t } from './i18n.js';

// Document mode: a Markdown file (spec, design, plan, report) drawn with marked, one flat section per ##. In review mode every ## and ### heading and every selected passage takes a note, and the review panel approves or sends the notes.
export const docPage = (doc) => {
  const review = !!doc.review;
  const ch = doc.changes || {};
  const store = storage('doc-draft:' + location.pathname);
  const notes = [];
  const ids = new Map();
  const rowNote = new Map();
  let general = null;
  const nav = $('#qnav');
  let md = null;
  let ps = null;
  // What the key list needs on the review page; null on the read-only page.
  let reviewKeys = null;

  document.title = (review ? t('reviewPrefix') : '') + doc.title;
  $('#topic').textContent = doc.title;
  // The title takes the free width and wraps, so the badge and the shortcuts button stay on its row.
  $('#topic').classList.add('flex-1');
  if (review) $('#topic').after(el('span', { class: 'badge badge-sm badge-warning badge-soft whitespace-nowrap', text: t('awaiting', ch.round || 1) }));
  nav.setAttribute('aria-label', t('sections'));

  // Notes in document order, so comments on passages and section notes read top to bottom.
  const filled = () => notes.filter((n) => !n.empty())
    .sort((a, b) => (after(a.box, b.box) ? -1 : 1));
  const count = el('span', { 'data-count': '', class: 'self-center max-[1180px]:me-auto text-[15px] text-muted whitespace-nowrap' });
  let aside = null;
  const update = () => {
    const n = filled();
    const total = t('noteCount', n.length);
    if (count.textContent !== total) count.textContent = total;
    for (const x of notes) if (x.btn) {
      const label = t(x.ta.value.trim() ? 'noteDone' : 'note');
      if (x.btn.textContent !== label) x.btn.textContent = label;
    }
    store.set(n.length ? { n: Object.fromEntries(n.filter((x) => !x.hl).map((x) => [x.key, x.ta.value])),
      h: n.filter((x) => x.hl).map((x) => ({ s: x.hl.s, e: x.hl.e, q: x.hl.text, t: x.ta.value, k: x.hl.kind })), img: Object.fromEntries(images) } : null);
    say('');
  };
  const noteBox = (key, placeholder, noImages) => {
    const ta = el('textarea', { rows: '2', class: TEXTAREA, placeholder, 'aria-label': t('noteAria') + (key === 'Chung' ? t('generalKey') : key) });
    ta.addEventListener('input', () => { fit(ta); update(); });
    const strip = imageStrip([ta]);
    const add = noImages ? null : imageInput(ta);
    const n = { key, ta, strip, box: el('div', { class: 'grid gap-1.5', 'data-note': '' }, ta, add, strip), btn: null, empty: () => !ta.value.trim() };
    notes.push(n);
    return n;
  };
  const noteFor = (key) => {
    const n = noteBox(key, t('sectionPlaceholder'));
    n.box.hidden = true;
    n.btn = el('button', { type: 'button', class: NOTE_BTN, onclick: () => {
      if (n.box.hidden) { n.box.hidden = false; focusNote(n.ta); }
      else if (!n.ta.value.trim()) n.box.hidden = true;
      else focusNote(n.ta);
    } }, t('note'));
    return n;
  };
  const changeBadge = (key) => ((ch.changed || []).includes(key) ? el('span', { class: 'badge badge-xs badge-warning badge-soft', text: t('edited') })
    : (ch.added || []).includes(key) ? el('span', { class: 'badge badge-xs badge-success badge-soft', text: t('added') }) : null);

  const prev = previousRound(ch);
  // A ## or ### heading, keyed as "Section" or "Section › Subsection" (the render script compares rounds with the same keys).
  let h2key = '';
  let secKey = 'Intro';
  let secs = 0;
  const heading = (t) => {
    const text = plain(t.text);
    const key = t.depth === 2 ? (h2key = text) : t.depth === 3 && h2key ? h2key + ' › ' + text : text;
    if (t.depth <= 3) secKey = key;
    const id = 'sec-' + ++secs;
    ids.set(key, id);
    const h = el(t.depth === 2 ? 'h2' : t.depth === 3 ? 'h3' : 'h4', { id,
      class: t.depth === 2 ? 'text-[24px] leading-[1.3] font-bold' : t.depth === 3 ? 'text-[18px] leading-[1.35] font-semibold' : 'text-[16px] font-semibold' });
    h.innerHTML = md.parseInline(t.text);
    decorate(h);
    if (t.depth > 3) return [h];
    const n = review ? noteFor(key) : null;
    const under = review ? prev.under(key) : { toggle: null, boxes: [] };
    const row = el('div', { class: 'flex flex-wrap items-center gap-x-2 gap-y-1 ' + RING }, h, changeBadge(key), under.toggle, n && n.btn);
    if (n) rowNote.set(row, n);
    return [row, n && n.box, ...under.boxes].filter(Boolean);
  };

  // Each block carries its section key (data-k) and its lines in the .md (data-l, "from-to"), found from marked's token text; bullets and table rows get their own lines.
  const src = doc.md.replace(/\r\n?/g, '\n');
  let lineAt = 0, line = 1;
  const lineOf = (i) => { for (; lineAt < i; lineAt++) if (src[lineAt] === '\n') line++; return line; };
  const span = (raw, i) => { const a = lineOf(i); return a + '-' + (a + raw.replace(/\n+$/, '').split('\n').length - 1); };
  const tag = (node, lines) => { node.dataset.k = secKey; if (lines) node.dataset.l = lines; return node; };

  const render = (marked) => {
    md = markedParser(marked);
    let card = null;
    let titled = false;
    let pos = 0;
    for (const t of md.lexer(src)) {
      const i = src.indexOf(t.raw, pos);
      if (i >= 0) pos = i + t.raw.length;
      if (t.type === 'space') continue;
      const lines = i < 0 ? null : span(t.raw, i);
      if (t.type === 'heading' && t.depth === 1 && !titled) { titled = true; continue; }
      if (!card || (t.type === 'heading' && t.depth === 2)) {
        card = el('article', { class: CARD });
        main.append(card);
        if (t.type === 'heading' && t.depth === 2) {
          const [row, ...rest] = heading(t);
          card.append(tag(row, lines), ...rest);
          nav.append(el('a', { href: '#' + ids.get(h2key), text: h2key }));
          continue;
        }
      }
      if (t.type === 'heading') {
        const [row, ...rest] = heading(t);
        card.append(tag(row, lines), ...rest);
      }
      else if (t.type === 'code') {
        const lang = (t.lang || '').split(/\s/)[0] || undefined;
        const fig = lang === 'mermaid' ? mermaidBlock({ text: t.text }) : codeBlock({ text: t.text, lang });
        if (lang === 'mermaid') fig.dataset.mmd = '';
        card.append(tag(fig, lines));
      }
      else {
        const box = tag(el('div', { class: 'grid gap-1.5 min-w-0' }), lines);
        box.innerHTML = md.parser([t]);
        decorate(box);
        // Before the items are tagged: a label list keeps its ul > li.
        for (const ul of box.querySelectorAll('ul')) labelRows(ul);
        if (t.type === 'list' && i >= 0) {
          const items = box.querySelectorAll(':scope > ul > li, :scope > ol > li');
          let p = i;
          t.items.forEach((it, k) => {
            const j = src.indexOf(it.raw, p);
            if (j < 0 || !items[k]) return;
            p = j + it.raw.length;
            tag(items[k], span(it.raw, j));
          });
        }
        if (t.type === 'table' && lines) {
          const a = +lines.split('-')[0];
          box.querySelectorAll('thead tr').forEach((r) => tag(r, a + '-' + a));
          box.querySelectorAll('tbody tr').forEach((r, k) => tag(r, (a + 2 + k) + '-' + (a + 2 + k)));
        }
        card.append(box);
      }
    }
  };

  const finish = () => {
    if (review) main.prepend(el('p', { class: 'text-[15px] text-muted', text: t('reviewHint', KEY_HINT) }));
    if (ch.round > 1) {
      const link = (k) => (ids.has(k) ? el('a', { href: '#' + ids.get(k), class: 'link link-primary', text: k }) : el('span', { text: k }));
      const list = (label, keys) => (keys && keys.length ? el('p', {}, el('strong', { text: label + ' (' + keys.length + '): ' }), keys.flatMap((k, i) => [i ? ', ' : null, link(k)])) : null);
      const any = ['changed', 'added', 'removed'].some((k) => (ch[k] || []).length);
      main.prepend(el('div', { class: 'alert alert-soft alert-info block text-base-content text-[15px] leading-normal px-3 py-2 [&_strong]:text-[var(--color-info)]' },
        el('p', {}, el('strong', { text: t('roundLead', ch.round) }), t(any ? 'roundChanged' : 'roundUnchanged')),
        list(t('edited'), ch.changed), list(t('added'), ch.added), list(t('removed'), ch.removed),
        review ? prev.orphans() : null));
    }
    if (review) {
      general = noteBox('Chung', t('generalPlaceholder'));
      aside.insertBefore(el('div', { class: 'grid gap-2 min-w-0', 'data-note': '' }, el('h2', { class: 'text-[16px] leading-[1.35] font-semibold', text: t('generalHeading') }), general.box), notice);
    }
    docLayout({ nav, main, aside });
    spyNav(nav, [...main.querySelectorAll('h2[id]')]);
    if (!review) return;
    const draft = store.get();
    let lost = 0;
    if (draft && draft.n) {
      for (const [k, v] of Object.entries(draft.img || {})) images.set(+k, v);
      for (const n of notes) if (draft.n[n.key]) { n.ta.value = draft.n[n.key]; n.box.hidden = false; n.strip.refresh(); fit(n.ta); }
      const all = ps.allText();
      for (const h of draft.h || []) {
        const r = all.slice(h.s, h.e) === h.q ? ps.rangeAt(h.s, h.e) : null;
        if (!r || !ps.addComment(r, h.t, h.k)) lost++;
      }
    }
    update();
    if (lost) say('warn', t('lostHighlights', lost));
    else if (draft) say('', t('restoredNotes'));
  };

  // The ## and ### heading rows, which the shortcuts walk, and the row a note box sits under (none before the first heading).
  const rows = (sel) => () => [...main.querySelectorAll(sel)].map((h) => h.parentElement);
  const targets = rows('h2[id], h3[id]');
  const rowBefore = (box) => targets().filter((r) => after(r, box)).pop() || null;

  if (review) {
    guardLeave();
    const approveBtn = el('button', { type: 'button', class: btnCls('primary'), onclick: () => submit('Approve') }, t(sendMode ? 'approve' : 'copyApprove'), kbd(KEY_HINT_SHIFT, 'kbd-xs max-sm:hidden'));
    const changeBtn = el('button', { type: 'button', class: btnCls(), onclick: () => submit('Revise') }, t(sendMode ? 'sendNotes' : 'copyNotes'), kbd(KEY_HINT, 'kbd-xs max-sm:hidden'));
    const send = (decision) => whenUploaded(() => post(decision));
    const post = async (decision) => {
      if (approveBtn.disabled) return;
      const list = filled();
      const data = list.map((n) => noteData(n, general));
      const text = ['Decision: ' + decision, ...data.map((d) => formatNote(d, { head: true, brief: true })),
        ...imgLines(list.map((n) => n.ta.value).join('\n'))].join('\n');
      if (sendMode) {
        approveBtn.disabled = changeBtn.disabled = true;
        const generalBox = general.box.parentElement;
        // No upload may start while the answer is on its way.
        holdPage(true, generalBox);
        try {
          await postText(text, data);
          store.set(null);
          say('ok', (decision === 'Approve' ? t('sentApprove') : t('sentNotes', data.length)) + t('closeTabOk'));
          lockPage(generalBox);
          closeTab();
          return;
        } catch (e) {
          approveBtn.disabled = changeBtn.disabled = false;
          holdPage(false, generalBox);
        }
      }
      const copied = await copyText(text);
      say(copied && !sendMode ? 'ok' : 'warn', (sendMode ? t('sendFailedPrefix') : '')
        + t(copied ? 'copiedPaste' : 'copyFailed'));
    };
    const submit = sendChooser({ count: () => filled().length, send, busy: () => approveBtn.disabled });
    // Below 1180 px the count and the buttons are a bar fixed at the bottom of the window; the page's scroll padding keeps a focused note box above it.
    const bar = el('div', { class: 'grid gap-2 max-[1180px]:fixed max-[1180px]:inset-x-0 max-[1180px]:bottom-0 max-[1180px]:z-10 max-[1180px]:flex max-[1180px]:justify-end max-[1180px]:px-8 max-sm:px-4 max-[1180px]:py-3 max-[1180px]:bg-[var(--color-base-100)] max-[1180px]:border-t max-[1180px]:border-[var(--color-base-300)]' }, count, changeBtn, approveBtn);
    roomFor(bar);
    // In the three-column layout the message and the copy box are part of the panel, so they cover nothing.
    notice.classList.add('min-[1180px]:contents', 'min-[1180px]:[&>textarea]:w-full!');
    // Placed after #main (docLayout), so the general note sorts after every other note.
    aside = el('aside', { class: 'flex flex-col gap-3 min-w-0 bg-surf border border-base-300 rounded-[14px] p-[18px]', 'aria-label': t('reviewAside') }, notice, bar);
    ps = passages({ notes, noteBox, update });
    reviewKeys = { filled, rowNote, rowBefore, commentSelection: ps.commentSelection, general: () => general, submit };
  }
  // A note box belongs to the heading row before it, except the general note (outside #main), which is no heading's.
  // The button sits in a slot of its own width on the title row, so the title wraps the same with or without it.
  const helpSlot = el('div', { class: 'flex justify-end w-8 shrink-0' });
  $('header .navbar').append(helpSlot);
  shortcuts({ targets, level1: rows('h2[id]'), helpSlot, keys: (sc) => docKeys(sc, reviewKeys),
    owner: (n) => { const box = n.closest('[data-note]'); return targets().find((t) => t.contains(n)) || (box && main.contains(box) ? rowBefore(box) : null); } });

  loadMarked().then(render).catch(() => {
    main.append(el('article', { class: CARD },
      el('p', { class: CALLOUT, text: t('markdownFailed') }),
      el('pre', { class: 'm-0 whitespace-pre-wrap wrap-anywhere font-mono text-[12.5px]', text: doc.md })));
  }).then(finish);
};
