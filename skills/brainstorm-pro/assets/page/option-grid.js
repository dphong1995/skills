import { el } from './dom.js';
import { inline } from './text.js';
import { mdBox } from './markdown.js';
import { codeBlock, mockBlock } from './blocks.js';
import { t } from './i18n.js';

const KEYS = 'ABCDEFGHIJ';
export const keyOf = (i) => KEYS[i] || String(i + 1);

// The sign is a real element: as a ::before it did not show on an iPhone.
const signList = (items, sign, color) => (items && items.length
  ? el('ul', { class: 'grid gap-1 content-start' }, items.map((x) => el('li', { class: 'flex' },
    el('span', { class: 'flex-none w-[1.1em] font-bold ' + color, text: sign }), el('span', { class: 'min-w-0' }, inline(x))))) : null);

// The rows of one option card, in reading order; a row the option does not use is null.
const rows = (o, i, input, recommended) => [
  el('div', { class: 'flex items-start gap-2.5' }, input,
    el('div', { class: 'flex flex-wrap items-baseline gap-x-2 gap-y-0.5 min-w-0' },
      el('span', { class: 'font-mono font-semibold text-primary', text: keyOf(i) + '.' }),
      el('span', { class: 'font-semibold text-strong' }, inline(o.label)),
      recommended ? el('span', { 'data-rec': true, class: 'text-[13px] font-semibold text-primary whitespace-nowrap', text: t('recommended') }) : null)),
  o.means ? mdBox(o.means) : null,
  o.mockup || o.code ? el('div', { class: 'grid gap-2 content-start min-w-0' }, o.mockup ? mockBlock(o.mockup) : null, o.code ? codeBlock(o.code) : null) : null,
  signList(o.pros, '+', 'text-[var(--color-success)]'),
  signList(o.cons, '−', 'text-[var(--color-error)]'),
  o.example || o.effort ? el('div', { 'data-part': 'example', class: 'grid gap-1 content-start min-w-0 text-[15px] text-muted' },
    o.example ? mdBox(o.example, el('strong', { text: t('example') })) : null,
    o.effort ? el('p', {}, el('strong', { text: t('effort') }), inline(o.effort)) : null) : null,
];

// The options of one question: cards side by side that share rows (subgrid), so each part lines up across options; one column in a narrow window.
export const optionGrid = ({ own, recId, inputFor, choose }) => {
  const parts = own.map((o, i) => rows(o, i, inputFor(o, i), o.id === recId));
  const used = [0, 1, 2, 3, 4, 5].filter((s) => parts.some((p) => p[s]));
  const cards = new Map();
  const node = el('div', { 'data-options': true, class: 'grid gap-3 grid-cols-[repeat(var(--cols),minmax(0,1fr))] max-[1001px]:grid-cols-1', style: '--cols: ' + own.length },
    own.map((o, i) => {
      // A click on the card picks the option like a click on its input, unless it lands on a control or ends a text selection.
      const card = el('div', { class: 'grid grid-rows-subgrid max-[1001px]:flex max-[1001px]:flex-col gap-y-2.5 content-start min-w-0 bg-surf border border-base-300 rounded-xl px-4 py-3.5 text-[16px] leading-normal wrap-anywhere cursor-pointer transition-[border-color,background-color] duration-150 motion-reduce:transition-none hover:border-[var(--color-primary)] data-[chosen=true]:bg-tint data-[chosen=true]:border-[var(--color-primary)] data-[chosen=true]:[box-shadow:inset_0_0_0_1px_var(--color-primary)]',
        style: 'grid-row: span ' + used.length,
        onclick: (e) => {
          if (e.target.closest('a, button, input, textarea, iframe') || String(getSelection())) return;
          choose(o.id);
        } }, used.map((s) => parts[i][s] || el('div', { class: 'max-[1001px]:hidden' })));
      cards.set(o.id, card);
      return card;
    }));
  return { node, cards };
};
