import { $, btnCls, el, FOCUS, KEY_HINT, kbd, LIST, TEXTAREA } from './dom.js';
import { plain } from './strings.js';
import { inline } from './text.js';
import { mdBox } from './markdown.js';
import { block } from './context.js';
import { keyOf, optionGrid } from './option-grid.js';
import { copyText, fit, holdPage, INTERVIEW_CARD, lockPage, main, notice, postText, roomFor, say, sayFor, sendMode, storage } from './fab.js';
import { cancelWaiting, imageBusy, imageInput, images, imageStrip, imgLines, uploadsRunning, whenUploaded } from './images.js';
import { shortcuts } from './shortcuts.js';
import { interviewKeys } from './interview-keys.js';
import { closeTab, guardLeave } from './leave.js';
import { t } from './i18n.js';

export const interviewPage = () => {
  const OTHER = { id: 'other', label: t('optOther'), means: t('otherMeans') };
  const EXPLAIN = { id: 'explain', label: t('optExplain'), means: t('explainMeans') };
  // Classes decorate() (markdown.js) gives a why box late; here so their first use does not rebuild the Tailwind stylesheet.
  document.body.append(el('div', { hidden: true, class: [LIST, 'list-decimal list-disc list-none pl-0',
    'checkbox checkbox-xs align-[-2px] me-1.5 disabled:opacity-100 disabled:cursor-default',
    'link link-primary'].join(' ') }));
  const Q = D.questions;
  const nums = Q.map((q) => q.n);
  const range = nums.length > 1 ? t('questionRange', Math.min(...nums), Math.max(...nums)) : t('question', nums[0] ?? '');

  guardLeave();
  document.title = range + ' · ' + (D.topic || t('defaultTopic'));
  $('#topic').textContent = D.topic || t('defaultTopic');
  const navLinks = Q.map((q) => el('a', { href: '#card-' + q.id, class: 'btn btn-xs btn-primary btn-outline px-1.5 font-mono font-medium' }));
  $('#qnav').append(...navLinks);

  // A served page links to the prototype's own address (a phone does not open a blob URL reliably); a file page opens a blob.
  const protoControl = (q) => {
    if (D.proto) return el('a', { href: D.proto + encodeURIComponent(q.id), target: '_blank', rel: 'noopener', class: btnCls(), text: t('openPrototype') });
    let url;
    return el('button', { type: 'button', class: btnCls(), text: t('openPrototype'),
      onclick: () => { url ||= URL.createObjectURL(new Blob([D.protos[q.id]], { type: 'text/html' })); window.open(url, '_blank', 'noopener'); } });
  };

  // One section per question: what to read first, the answer last. Its DOM is the answer state.
  const questionCard = (q) => {
    const multi = !!q.multi;
    const own = q.options || [];
    const recId = q.recommendation ? q.recommendation.option : null;
    const options = [...own, OTHER, EXPLAIN];
    const state = el('span', { 'data-state': true, class: 'data-[done=true]:font-semibold data-[done=true]:text-[var(--color-success)]' });
    const inputs = [];
    const otherBox = el('textarea', { id: q.id + '-other', rows: '1', hidden: true, class: TEXTAREA, placeholder: t('yourOption'), 'aria-label': t('yourOptionAria') });
    const note = el('textarea', { id: q.id + '-note', rows: '1', class: TEXTAREA + ' max-sm:min-h-[66px]', placeholder: t('notePlaceholder'), 'aria-label': t('noteAriaQuestion', q.n ?? '') });
    otherBox.addEventListener('input', () => fit(otherBox));
    note.addEventListener('input', () => fit(note));
    const strip = imageStrip([otherBox, note]);
    const otherAdd = imageInput(otherBox);
    const noteAdd = imageInput(note);

    // Picking an option, by a click on its card or by its key: a radio is checked, a checkbox toggles.
    const choose = (id) => {
      const input = inputs.find((x) => x.value === id);
      if (!input) return;
      input.checked = multi ? !input.checked : true;
      input.dispatchEvent(new Event('change', { bubbles: true }));
    };

    // The input of one choice: a radio, or a checkbox on a multi question.
    const choice = (o, i) => {
      const builtin = o === OTHER || o === EXPLAIN;
      const input = el('input', { type: multi ? 'checkbox' : 'radio', name: 'choice-' + q.id, id: q.id + '-opt-' + o.id, value: o.id,
        'aria-label': (builtin ? '' : keyOf(i) + '. ') + plain(o.label) + (o.id === recId ? ' ★' : ''),
        title: builtin ? o.means : o.id === recId ? t('claudeRecommends') : null,
        class: (multi ? 'checkbox checkbox-primary checkbox-sm' : 'radio radio-primary radio-sm') + ' shrink-0 mt-0.5' });
      inputs.push(input);
      input.addEventListener('change', () => {
        if (multi && input.checked) {
          for (const other of inputs) if (other !== input && (o === EXPLAIN || other.value === 'explain')) other.checked = false;
        }
        refresh();
        if (input.checked && o === OTHER) otherBox.focus();
        if (input.checked && o === EXPLAIN) note.focus();
      });
      return input;
    };

    // The option inputs are built first, so `inputs` follows the order of `options`.
    const grid = own.length ? optionGrid({ own, recId, inputFor: choice, choose }) : null;
    const extras = [OTHER, EXPLAIN].map((o) => el('label', { class: 'flex items-start gap-2.5 cursor-pointer', title: o.means }, choice(o), o.label));

    const recI = own.findIndex((o) => o.id === recId);
    const hasUndo = q.reversible != null;
    // The line "easy / hard to change later", with the reason when the round gives one; hard is bold in the warning color.
    const undoLine = () => {
      const lead = el(q.reversible ? 'span' : 'strong', { class: q.reversible ? null : 'text-warning', text: t(q.reversible ? 'easyUndo' : 'hardUndo') + (q.reversibleWhy ? ': ' : '') });
      return el('div', { 'data-undo': true, class: 'text-[15px] text-muted' }, q.reversibleWhy ? mdBox(q.reversibleWhy, lead) : el('p', {}, lead));
    };
    // In reading order: the question, why, the context, the recommendation, the options, the rest of the answer.
    const card = el('article', { class: INTERVIEW_CARD, id: 'card-' + q.id },
      el('header', { class: 'grid gap-1' },
        el('div', { 'data-meta': true, class: 'flex flex-wrap items-baseline gap-x-3 text-[15px] text-muted' },
          el('span', { text: t('question', q.n ?? '') }),
          q.stage ? el('span', { text: q.stage }) : null,
          multi ? el('span', { text: t('chooseMany') }) : null,
          state),
        el('h2', { class: 'text-[27px] leading-[1.3] font-bold tracking-[-.01em] text-balance' }, inline(q.title))),
      q.why ? el('div', { 'data-why': true, class: '-mt-2' }, mdBox(q.why)) : null,
      hasUndo ? undoLine() : null,
      q.context && q.context.length ? el('div', { 'data-context': true, class: 'grid gap-5 min-w-0' }, q.context.map(block)) : null,
      D.protos && D.protos[q.id] ? el('div', { class: 'flex flex-wrap items-center gap-3' },
        protoControl(q),
        el('span', { class: 'text-[15px] text-muted', text: t('prototypeHint', own.length) })) : null,
      q.recommendation ? el('div', { 'data-rec-why': true, class: 'min-w-0' },
        mdBox(q.recommendation.why, el('strong', { class: 'text-primary' }, t('claudeRecommends'), ' ' + keyOf(recI) + '. ', inline(own[recI].label), ': '))) : null,
      grid ? el('div', { class: 'grid gap-2 min-w-0' },
        el('p', { class: 'text-[15px] text-muted', text: t(multi ? 'chooseMany' : 'chooseOne') }),
        grid.node) : null,
      el('div', { 'data-answer': true, class: 'grid grid-cols-[auto_minmax(0,1fr)] items-start gap-x-7 gap-y-3 max-[1001px]:grid-cols-1' },
        el('div', { class: 'grid gap-2.5 pt-2' }, extras),
        el('div', { class: 'grid gap-2 min-w-0' }, otherBox, otherAdd, note, noteAdd, strip)));
    const otherInput = inputs[own.length];

    function refresh() {
      const done = inputs.some((i) => i.checked);
      state.textContent = t(done ? 'chosen' : 'notChosen');
      state.dataset.done = String(done);
      for (const i of inputs) if (grid && grid.cards.has(i.value)) grid.cards.get(i.value).dataset.chosen = String(i.checked);
      otherBox.hidden = !otherInput.checked;
      if (otherAdd) otherAdd.hidden = otherBox.hidden;
      strip.refresh();
      card.classList.remove('attention');
      updateFab();
    }

    const labelOf = (input) => {
      if (input.value === 'other') return 'Other: ' + otherBox.value.trim();
      if (input.value === 'explain') return 'Needs explanation';
      const i = options.findIndex((o) => o.id === input.value);
      return keyOf(i) + '. ' + options[i].label;
    };

    refresh();
    return {
      q, card, note, otherBox, choose,
      ids: own.map((o) => o.id),
      rec: recId,
      // null when complete, else what is missing. `uploading`: a photo on its way into an empty "Other" box counts as its text.
      problem: (uploading) => {
        if (!inputs.some((i) => i.checked)) return t('problemNone');
        if (otherInput.checked && !otherBox.value.trim() && !(uploading && imageBusy(otherBox))) return t('problemOther');
        return null;
      },
      done: () => inputs.some((i) => i.checked),
      text: () => {
        const lines = ['[' + q.id + '] ' + q.title, 'Pick: ' + inputs.filter((i) => i.checked).map(labelOf).join('; ')];
        if (note.value.trim()) lines.push('Note: ' + note.value.trim());
        lines.push(...imgLines((otherInput.checked ? otherBox.value : '') + '\n' + note.value));
        return lines.join('\n');
      },
      // Choose through the change path unless it is already checked, so a multi card never toggles it off.
      pick: (id) => {
        const input = inputs.find((i) => i.value === id);
        if (input && !input.checked) choose(id);
      },
      get: () => ({ c: inputs.filter((i) => i.checked).map((i) => i.value), o: otherBox.value, n: note.value }),
      set: (s) => {
        for (const i of inputs) i.checked = !!s && (s.c || []).includes(i.value);
        otherBox.value = (s && s.o) || '';
        note.value = (s && s.n) || '';
        refresh();
        fit(otherBox);
        fit(note);
      },
    };
  };

  const fabCount = el('span', { class: 'text-[15px] text-muted whitespace-nowrap max-sm:me-auto' });
  let cards = [];

  const store = storage('interview-draft:' + location.pathname);
  const save = () => store.set({ ...Object.fromEntries(cards.map((c) => [c.q.id, c.get()])), _img: Object.fromEntries(images) });

  const acceptBtn = el('button', { type: 'button', class: btnCls(), title: t('acceptTitle'), onclick: () => {
    const todo = cards.filter((c) => !c.done() && c.rec);
    for (const c of todo) c.pick(c.rec);
    say('ok', t('acceptDone', todo.length, sendMode));
  } }, t('accept'));

  function updateFab() {
    fabCount.textContent = t('questionCount', cards.filter((c) => c.done()).length, Q.length);
    acceptBtn.hidden = !cards.some((c) => !c.done() && c.rec);
    cards.forEach((c, k) => {
      const done = c.done();
      navLinks[k].classList.toggle('btn-outline', !done);
      navLinks[k].textContent = t('question', c.q.n ?? '') + (done ? ' ✓' : '');
    });
    say('');
  }

  if (D.decided && D.decided.length) {
    main.append(el('details', { class: 'collapse collapse-arrow bg-base-100 border border-base-300 text-[13px]' },
      el('summary', { class: 'collapse-title min-h-0 py-1.5 ps-3 font-semibold ' + FOCUS, text: t('decided', D.decided.length) }),
      el('div', { class: 'collapse-content px-3 pb-2' }, el('ul', { class: 'm-0 pl-[2em] grid gap-0.5 list-disc' }, D.decided.map((d) => el('li', {}, inline(d)))))));
  }
  cards = Q.map(questionCard);
  for (const c of cards) main.append(c.card);
  main.addEventListener('input', save);
  main.addEventListener('change', save);

  // True when every card is complete, else points at the first one that is not and drops a waiting send.
  const complete = (uploading) => {
    const missing = cards.find((c) => c.problem(uploading));
    if (!missing) return true;
    cancelWaiting();
    missing.card.classList.add('attention');
    missing.card.scrollIntoView({ behavior: 'smooth', block: 'start' });
    say('warn', t('question', missing.q.n ?? '') + ' ' + missing.problem(uploading) + '.');
    return false;
  };
  // The answers of every card, or null when one is not complete.
  const collect = () => (complete() ? cards.map((c) => c.text()).join('\n\n') : null);
  const copyAll = async () => {
    if (uploadsRunning()) return say('warn', t('copyWhileUploading'));
    const text = collect();
    if (text == null) return;
    if (await copyText(text)) sayFor('ok', t('copiedAnswers', cards.length), 4000);
    else say('warn', t('copyFailed'));
  };
  const sendBtn = el('button', { type: 'button', class: btnCls('primary'), onclick: () => sendAll() }, t('sendAnswers'), kbd(KEY_HINT, 'kbd-xs max-sm:hidden'));
  // What no upload can complete is reported now, not after the wait.
  const sendAll = () => (complete(uploadsRunning()) ? whenUploaded(postAll) : null);
  const postAll = async () => {
    if (sendBtn.disabled) return;
    const text = collect();
    if (text == null) return;
    sendBtn.disabled = true;
    // No upload may start while the answers are on their way.
    holdPage(true);
    try {
      await postText(text);
      store.set(null);
      sendBtn.textContent = t('sent');
      say('ok', t('sentToClaude'));
      lockPage();
      closeTab();
    } catch (e) {
      sendBtn.disabled = false;
      holdPage(false);
      say('warn', await copyText(text)
        ? t('sendFailedCopied')
        : t('sendFailedNoCopy'));
    }
  };
  const submit = () => (sendMode ? (sendBtn.disabled ? null : sendAll()) : copyAll());

  // The actions sit in the top bar, or below 640 px in a bar fixed at the bottom of the window; the message and the copy box are fixed under the header (fab.js).
  const bar = el('div', { class: 'contents max-sm:fixed max-sm:inset-x-0 max-sm:bottom-0 max-sm:z-10 max-sm:flex max-sm:flex-wrap max-sm:items-center max-sm:justify-end max-sm:gap-2 max-sm:px-4 max-sm:py-3 max-sm:bg-[var(--color-base-100)] max-sm:border-t max-sm:border-[var(--color-base-300)]' },
    fabCount, acceptBtn,
    sendMode ? [el('button', { type: 'button', class: btnCls(), title: t('copyToPaste'), onclick: copyAll }, 'Copy'), sendBtn]
      : el('button', { type: 'button', class: btnCls('primary'), onclick: copyAll }, t('copyAnswers'), kbd(KEY_HINT, 'kbd-xs max-sm:hidden')));
  roomFor(bar, true);
  // Below 640 px the panel holds only fixed parts, so it takes no room in the header.
  $('header .navbar').append(el('aside', { class: 'flex flex-wrap items-center justify-end gap-x-2 gap-y-1.5 ml-auto max-sm:absolute', 'aria-label': t('sendAnswers') }, notice, bar));
  shortcuts({ targets: () => cards.map((c) => c.card), helpSlot: $('#qnav'), keys: (sc) => interviewKeys(sc, { cards, submit }) });
  updateFab();

  const draft = store.get();
  if (draft && cards.some((c) => { const s = draft[c.q.id]; return s && ((s.c || []).length || s.o || s.n); })) {
    for (const [k, v] of Object.entries(draft._img || {})) images.set(+k, v);
    for (const c of cards) if (draft[c.q.id]) c.set(draft[c.q.id]);
    say('', t('restoredAnswers'), el('button', { type: 'button', class: btnCls('', true) + ' ml-2', onclick: () => {
      images.clear();
      for (const c of cards) c.set(null);
      store.set(null);
      say('');
    } }, t('clearDraft')));
  }
};
