import { el, LIST } from './dom.js';
import { fenceOpen, rawHtml } from './strings.js';
import { extLang } from './code.js';
import { openFile } from './viewer.js';
import { codeSpan, inline } from './text.js';
import { codeBlock, loadScript, mermaidBlock } from './blocks.js';

const MARKED_URL = 'https://cdnjs.cloudflare.com/ajax/libs/marked/15.0.12/marked.min.js';
let markedLoad;
export const loadMarked = () => (markedLoad ||= loadScript(MARKED_URL).then(() => window.marked));

// marked's HTML gets the page's classes; file paths and links to embedded files open in the viewer, other relative links are dropped.
export const decorate = (root) => {
  for (const a of root.querySelectorAll('a')) {
    const href = a.getAttribute('href') || '';
    const abs = D.links && D.links[href];
    a.className = 'link link-primary';
    if (abs) a.addEventListener('click', (e) => { e.preventDefault(); openFile(abs, extLang(abs)); });
    else if (/^(https?:|mailto:)/i.test(href)) { a.target = '_blank'; a.rel = 'noopener'; }
    else if (!href.startsWith('#')) a.removeAttribute('href');
  }
  for (const c of root.querySelectorAll('code')) if (!c.closest('pre')) c.replaceWith(codeSpan(c.textContent));
  for (const p of root.querySelectorAll('pre')) {
    const c = p.querySelector('code') || p;
    const lang = (/language-([\w-]+)/.exec(c.className) || [])[1];
    p.replaceWith(lang === 'mermaid' ? mermaidBlock({ text: c.textContent }) : codeBlock({ text: c.textContent.replace(/\n$/, ''), lang }));
  }
  for (const l of root.querySelectorAll('ul, ol')) {
    l.className = LIST + (l.tagName === 'OL' ? ' list-decimal' : l.querySelector(':scope > li > input[type=checkbox]') ? ' list-none pl-0' : ' list-disc');
  }
  for (const i of root.querySelectorAll('li > input[type=checkbox]')) i.className = 'checkbox checkbox-xs align-[-2px] me-1.5 disabled:opacity-100 disabled:cursor-default';
  for (const b of root.querySelectorAll('blockquote')) b.className = 'border-l-[3px] border-base-300 pl-3 text-muted';
  for (const h of root.querySelectorAll('hr')) h.className = 'border-base-300';
  for (const t of root.querySelectorAll('table')) {
    t.className = 'table table-sm text-[13px] [&_thead]:whitespace-normal [&_th]:align-top [&_td]:align-top';
    for (const r of t.querySelectorAll('thead tr')) r.className = 'bg-base-200';
    for (const c of t.querySelectorAll('th')) c.classList.add('text-base-content');
    const wrap = el('div', { class: 'overflow-x-auto border border-base-300 rounded-box' });
    t.replaceWith(wrap);
    wrap.append(t);
  }
};

// One marked setup for both pages: raw HTML is escaped, except an http(s) link and a Jira mention span (rawHtml).
export const markedParser = (marked, extra) => new marked.Marked({ gfm: true, renderer: { html: ({ text }) => rawHtml(text) }, ...extra });

// Fallback without marked: a closed fenced block (``` or ~~~, up to 3 spaces indent, the first word of its info string is the lang) is a code block, every other run is plain text with inline code and bold. lead starts the first paragraph.
const fences = (lines) => {
  const parts = [];
  let buf = [];
  for (let i = 0; i < lines.length; i++) {
    const m = fenceOpen(lines[i]);
    const close = m ? lines.findIndex((l, j) => j > i && new RegExp(`^ {0,3}${m[1][0]}{${m[1].length},}\\s*$`).test(l)) : -1;
    if (close < 0) { buf.push(lines[i]); continue; }
    parts.push(buf.join('\n'), { text: lines.slice(i + 1, close).join('\n'), lang: m[2].trim().split(/\s+/)[0] || undefined });
    buf = [];
    i = close;
  }
  parts.push(buf.join('\n'));
  return parts;
};
export const prose = (text, lead) => {
  text = String(text ?? '');
  const nodes = [];
  const run = (s) => { nodes.push(el('p', { class: 'whitespace-pre-line' }, nodes.length ? null : lead, inline(s))); };
  const parts = fences(text.split('\n'));
  if (parts.length === 1) return [el('p', { class: 'whitespace-pre-line' }, lead, inline(text))];
  parts.forEach((p, i) => {
    if (typeof p !== 'string') { nodes.push(codeBlock(p)); return; }
    const s = p.replace(/^\n+|\n+$/g, '');
    if (s.trim()) run(s);
    else if (!i && lead) nodes.push(el('p', {}, lead));
  });
  return nodes;
};

let mdParser;
// A long field: the plain text (fences as code blocks) shows at once; Markdown replaces it once marked loads (data-md=""), and the plain text stays when it cannot (data-md="off"). data-md-box marks it for the tests. lead goes at the start of the first paragraph.
export const mdBox = (text, lead) => {
  text = String(text ?? '');
  const box = el('div', { class: 'grid gap-1.5 min-w-0', 'data-md-box': '' }, prose(text, lead));
  loadMarked().then((marked) => {
    mdParser ||= markedParser(marked, { breaks: true });
    box.innerHTML = mdParser.parse(text);
    decorate(box);
    const first = box.firstElementChild;
    if (lead) {
      if (first && first.tagName === 'P') first.prepend(lead);
      else box.prepend(el('p', {}, lead));
    }
    box.dataset.md = '';
  }, () => { box.dataset.md = 'off'; });
  return box;
};
