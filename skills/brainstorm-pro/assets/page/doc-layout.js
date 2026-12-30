import { el } from './dom.js';

// The document page's three columns (contents, document, review panel) and its label lists. Below 1180 px everything is one column.
const SIDE = 'min-[1180px]:sticky min-[1180px]:top-[calc(var(--head)+32px)] min-[1180px]:max-h-[calc(100vh-var(--head)-64px)] min-[1180px]:overflow-y-auto';
const NAV = 'min-w-0 flex gap-1 overflow-x-auto pb-1 min-[1180px]:grid min-[1180px]:content-start min-[1180px]:gap-0 min-[1180px]:pb-0 ' + SIDE;
const NAV_LINK = 'shrink-0 whitespace-nowrap min-[1180px]:whitespace-normal wrap-anywhere px-3 py-1.5 text-[14px] leading-[1.4] text-muted no-underline hover:text-strong '
  + 'border-b-2 min-[1180px]:border-b-0 min-[1180px]:border-l-2 border-base-300 aria-[current=true]:border-[var(--color-primary)] aria-[current=true]:font-semibold aria-[current=true]:text-strong';
const COLUMNS = {
  both: ' min-[1180px]:grid-cols-[210px_minmax(0,1fr)_300px]',
  nav: ' min-[1180px]:grid-cols-[210px_minmax(0,1fr)]',
  aside: ' min-[1180px]:grid-cols-[minmax(0,1fr)_300px]',
  none: '',
};

// Wraps the parts in div[data-doc], where #main was. An empty nav gets no column; `aside` is null on the read-only page.
export const docLayout = ({ nav, main, aside }) => {
  const links = [...nav.querySelectorAll('a')];
  nav.hidden = !links.length;
  nav.className = links.length ? NAV : '';
  for (const a of links) a.className = NAV_LINK;
  const columns = COLUMNS[links.length ? (aside ? 'both' : 'nav') : aside ? 'aside' : 'none'];
  // Below 1180 px the panel's buttons are fixed over the bottom of the page, so the page ends with room for them.
  const wrap = el('div', { 'data-doc': '', class: 'max-w-[var(--page-w)] mx-auto px-[var(--gutter)] pt-8 pb-20 grid grid-cols-[minmax(0,1fr)] items-start gap-12 max-[1180px]:gap-6' + columns + (aside ? ' max-[1180px]:pb-28' : '') });
  main.before(wrap);
  main.className = 'min-w-0 grid grid-cols-[minmax(0,1fr)] content-start gap-3.5';
  if (links.length) wrap.append(nav);
  wrap.append(main);
  if (aside) {
    aside.className += ' ' + SIDE;
    wrap.append(aside);
  }
};

// Marks the link of the section being read: the last heading above a line just under the header. At the end of the page the last sections
// cannot reach that line, so there it is the section the address names, when in view, else the last one.
export const spyNav = (nav, headings) => {
  if (!headings.length) return;
  let frame = 0;
  let current = null;
  const mark = () => {
    frame = 0;
    const line = document.querySelector('header').getBoundingClientRect().bottom + 100;
    let on = headings.filter((h) => h.getBoundingClientRect().top <= line).pop() || headings[0];
    if (scrollY + innerHeight >= document.documentElement.scrollHeight - 2) {
      const named = headings.find((h) => '#' + h.id === location.hash && h.getBoundingClientRect().top < innerHeight);
      if (named) on = named;
      else if (scrollY > 0) on = headings[headings.length - 1];
    }
    const link = [...nav.querySelectorAll('a')].find((a) => a.getAttribute('href') === '#' + on.id);
    if (!link || link === current) return;
    current?.removeAttribute('aria-current');
    current = link;
    link.setAttribute('aria-current', 'true');
    // The contents scroll on their own, so a long list keeps the current link in view; scrollIntoView would move the page too.
    const box = nav.getBoundingClientRect(), r = link.getBoundingClientRect();
    nav.scrollTop += Math.min(0, r.top - box.top) + Math.max(0, r.bottom - box.bottom);
    nav.scrollLeft += Math.min(0, r.left - box.left) + Math.max(0, r.right - box.right);
  };
  const later = () => { frame ||= requestAnimationFrame(mark); };
  addEventListener('scroll', later, { passive: true });
  addEventListener('resize', later, { passive: true });
  addEventListener('hashchange', later);
  mark();
};

// A list whose every item starts with a bold "Label:" becomes rows of label and content. Items stay ul > li and no text node changes, so
// passage notes and drafts find the same text. The wrapper is a span: a div would count as a block of its own and add a space to a quote.
export const labelRows = (ul) => {
  const items = [...ul.children];
  const label = (li) => li.firstChild?.nodeName === 'STRONG' && li.firstChild.textContent.endsWith(':');
  if (items.length < 2 || !items.every(label)) return;
  ul.className = 'm-0 p-0 list-none grid grid-cols-[fit-content(16em)_minmax(0,1fr)] max-sm:grid-cols-[minmax(0,1fr)] gap-x-6 gap-y-3';
  for (const li of items) {
    const rest = el('span', { class: 'min-w-0' });
    while (li.firstChild.nextSibling) rest.append(li.firstChild.nextSibling);
    li.append(rest);
    li.className = 'col-span-full grid grid-cols-subgrid items-baseline max-sm:gap-y-0.5 [&>[data-note]]:col-span-full';
    li.firstChild.className = 'text-[15px] font-semibold text-muted';
  }
};
