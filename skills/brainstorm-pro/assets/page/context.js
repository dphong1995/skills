import { CALLOUT, el, LIST, TABLE, TABLE_WRAP } from './dom.js';
import { inline } from './text.js';
import { codeBlock, diffBlock, imgBlock, mermaidBlock, mockBlock } from './blocks.js';
import { mdBox } from './markdown.js';
import { t } from './i18n.js';

// Context text is larger than the rest of the card.
const BIG = 'text-[17px]';
const bigBox = (text, lead) => { const box = mdBox(text, lead); box.classList.add(BIG); return box; };

// One context block of a question. Long text (p, note, list items, default) is Markdown through mdBox; table cells stay inline.
export const block = (b) => {
  switch (b && b.t) {
    case 'p': return bigBox(b.text);
    case 'list': return el(b.ordered ? 'ol' : 'ul', { class: LIST + ' ' + BIG + (b.ordered ? ' list-decimal' : ' list-disc') }, (b.items || []).map((i) => el('li', {}, mdBox(i))));
    case 'code': return codeBlock(b);
    case 'diff': return diffBlock(b);
    case 'mermaid': return mermaidBlock(b);
    case 'img': return b.src ? imgBlock(b) : null;
    case 'mockup': return mockBlock(b.html || '', b.label);
    case 'table': return el('div', { class: TABLE_WRAP },
      el('table', { class: TABLE },
        el('thead', {}, el('tr', {}, (b.head || []).map((h) => el('th', {}, inline(h))))),
        el('tbody', {}, (b.rows || []).map((r) => el('tr', {}, r.map((c) => el('td', {}, inline(c))))))));
    case 'note': return el('div', { class: CALLOUT }, bigBox(b.text, el('strong', { class: 'text-warning', text: t('noteLead') })));
    default: return b && b.text ? bigBox(b.text) : null;
  }
};
