import { CALLOUT, el, LIST } from './dom.js';
import { inline } from './text.js';
import { codeBlock, diffBlock, imgBlock, mermaidBlock, mockBlock } from './blocks.js';
import { mdBox } from './markdown.js';
import { t } from './i18n.js';

// One context block of a question. Long text (p, note, list items, default) is Markdown through mdBox; table cells stay inline.
export const block = (b) => {
  switch (b && b.t) {
    case 'p': return mdBox(b.text);
    case 'list': return el(b.ordered ? 'ol' : 'ul', { class: LIST + (b.ordered ? ' list-decimal' : ' list-disc') }, (b.items || []).map((i) => el('li', {}, mdBox(i))));
    case 'code': return codeBlock(b);
    case 'diff': return diffBlock(b);
    case 'mermaid': return mermaidBlock(b);
    case 'img': return b.src ? imgBlock(b) : null;
    case 'mockup': return mockBlock(b.html || '', b.label);
    case 'table': return el('div', { class: 'overflow-x-auto border border-base-300 rounded-box' },
      el('table', { class: 'table table-sm text-[13px] [&_thead]:whitespace-normal [&_th]:align-top [&_td]:align-top' },
        el('thead', {}, el('tr', { class: 'bg-base-200' }, (b.head || []).map((h) => el('th', { class: 'text-base-content' }, inline(h))))),
        el('tbody', {}, (b.rows || []).map((r) => el('tr', {}, r.map((c) => el('td', {}, inline(c))))))));
    case 'note': return el('div', { class: CALLOUT }, mdBox(b.text, el('strong', { class: 'text-warning', text: t('noteLead') })));
    default: return b && b.text ? mdBox(b.text) : null;
  }
};
