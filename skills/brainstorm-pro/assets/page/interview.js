import { $, btnCls, el, FOCUS, KEY_HINT, kbd, LIST, TEXTAREA, PC } from './dom.js';
import { plain } from './strings.js';
import { inline } from './text.js';
import { mdBox } from './markdown.js';
import { block, codeBlock, mockBlock } from './blocks.js';
import { copyText, fabMsg, fit, INTERVIEW_CARD, main, out, postText, say, sayFor, sendMode, storage } from './fab.js';
import { imageInput, images, imageStrip, imgLines } from './images.js';
import { shortcuts } from './shortcuts.js';
import { interviewKeys } from './interview-keys.js';
import { closeTab, guardLeave } from './leave.js';
import { t } from './i18n.js';

export const interviewPage = () => {
  const KEYS = 'ABCDEFGHIJ';
  const keyOf = (i) => KEYS[i] || String(i + 1);
  const OTHER = { id: 'other', label: t('optOther'), means: t('otherMeans') };
  const EXPLAIN = { id: 'explain', label: t('optExplain'), means: t('explainMeans') };
  // Classes decorate() (markdown.js) gives a why box late; here so their first use does not rebuild the Tailwind stylesheet.
  document.body.append(el('div', { hidden: true, class: [LIST, 'list-decimal list-disc list-none pl-0 border-l-[3px] border-base-300 pl-3 text-muted',
    'checkbox checkbox-xs align-[-2px] me-1.5 disabled:opacity-100 disabled:cursor-default', 'table table-sm text-[13px] [&_thead]:whitespace-normal [&_th]:align-top [&_td]:align-top',
    'bg-base-200 text-base-content overflow-x-auto rounded-box link link-primary'].join(' ') }));
  const Q = D.questions;
  const nums = Q.map((q) => q.n);
  const range = nums.length > 1 ? t('questionRange', Math.min(...nums), Math.max(...nums)) : t('question', nums[0] ?? '');

  guardLeave();
  document.title = range + ' · ' + (D.topic || t('defaultTopic'));
  $('#topic').textContent = D.topic || t('defaultTopic');
  const navLinks = Q.map((q) => el('a', { href: '#card-' + q.id, class: 'btn btn-xs btn-primary btn-outline font-mono font-medium' }));
  $('#qnav').append(...navLinks);

  // One card per question: what to read first, the answer strip last. The card's DOM is the answer state.
  const questionCard = (q) => {
    const multi = !!q.multi;
    const own = q.options || [];
    const recId = q.recommendation ? q.recommendation.option : null;
    const options = [...own, OTHER, EXPLAIN];
    const state = el('span', { class: 'badge badge-sm ml-auto normal-case tracking-normal' });
    const inputs = [];
    const optCards = new Map();
    const otherBox = el('textarea', { id: q.id + '-other', rows: '1', hidden: true, class: TEXTAREA + ' flex-[1_1_18rem]', placeholder: t('yourOption'), 'aria-label': t('yourOptionAria') });
    const note = el('textarea', { id: q.id + '-note', rows: '1', class: TEXTAREA + ' flex-[1_1_18rem]', placeholder: t('notePlaceholder'), 'aria-label': t('noteAriaQuestion', q.n ?? '') });
    otherBox.addEventListener('input', () => fit(otherBox));
    note.addEventListener('input', () => fit(note));
    const strip = imageStrip([otherBox, note]);
    imageInput(otherBox, strip);
    imageInput(note, strip);

    // Option cards sit side by side and share rows (subgrid), so each part lines up across options.
    const parts = own.map((o, i) => [
      el('div', { class: 'flex flex-wrap items-baseline gap-x-2 gap-y-0.5' },
        el('span', { class: 'font-mono font-semibold text-primary', text: keyOf(i) + '.' }),
        el('span', { class: 'font-semibold' }, inline(o.label)),
        o.id === recId ? el('span', { class: 'badge badge-xs badge-primary font-mono tracking-[.06em] uppercase', text: t('recommended') }) : null,
        o.effort ? el('span', { class: 'ml-auto text-[12px] text-muted' }, t('effort'), inline(o.effort)) : null),
      o.means ? el('p', {}, inline(o.means)) : null,
      o.mockup ? mockBlock(o.mockup) : null,
      o.code ? codeBlock(o.code) : null,
      o.example ? el('p', { class: 'text-[13px] bg-base-200 rounded-md px-2 py-1 whitespace-pre-line' }, el('strong', { text: t('example') }), inline(o.example)) : null,
      (o.pros && o.pros.length) || (o.cons && o.cons.length) ? el('ul', { class: 'grid gap-px content-start text-[13px]' },
        (o.pros || []).map((p) => el('li', { class: PC + " before:content-['+'] before:text-[var(--color-success)]" }, inline(p))),
        (o.cons || []).map((c) => el('li', { class: PC + " before:content-['–'] before:text-[var(--color-error)]" }, inline(c)))) : null,
    ]);
    const used = [0, 1, 2, 3, 4, 5].filter((s) => parts.some((p) => p[s]));
    // Picking an option, by a click on its card or by its key: a radio is checked, a checkbox toggles.
    const choose = (id) => {
      const input = inputs.find((x) => x.value === id);
      if (!input) return;
      input.checked = multi ? !input.checked : true;
      input.dispatchEvent(new Event('change', { bubbles: true }));
    };
    // A click on the card picks the option like its button in the answer strip, unless it lands on a control or ends a text selection.
    const optCard = (o, i) => {
      const box = el('div', { class: 'card border px-3 py-2.5 grid grid-rows-subgrid min-w-0 cursor-pointer transition-[border-color,background-color] duration-150 motion-reduce:transition-none hover:border-[var(--color-primary)] data-[chosen=true]:bg-tint data-[chosen=true]:border-[var(--color-primary)] data-[chosen=true]:[box-shadow:inset_0_0_0_1px_var(--color-primary)] '
        + (o.id === recId ? 'border-primary' : 'border-base-300'), style: 'grid-row: span ' + used.length,
        onclick: (e) => {
          if (e.target.closest('a, button, input, textarea, iframe') || String(getSelection())) return;
          choose(o.id);
        } },
        used.map((s) => parts[i][s] || el('div')));
      optCards.set(o.id, box);
      return box;
    };

    // Each choice is a daisyUI button that is itself the radio (or checkbox); its label is drawn from aria-label.
    const choice = (o, i) => {
      const builtin = o === OTHER || o === EXPLAIN;
      const input = el('input', { type: multi ? 'checkbox' : 'radio', name: 'choice-' + q.id, id: q.id + '-opt-' + o.id, value: o.id,
        'aria-label': (builtin ? '' : keyOf(i) + '. ') + plain(o.label) + (o.id === recId ? ' ★' : ''),
        title: builtin ? o.means : o.id === recId ? t('claudeRecommends') : null,
        class: 'btn btn-sm font-medium checked:font-semibold' + (builtin ? ' btn-dash checked:bg-tint checked:text-[var(--color-primary)] checked:border-[var(--color-primary)]' : '') });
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

    const recI = own.findIndex((o) => o.id === recId);
    const hasUndo = q.reversible != null;
    let protoUrl;
    const undoText = t(q.reversible ? 'easyUndo' : 'hardUndo');
    const card = el('article', { class: INTERVIEW_CARD, id: 'card-' + q.id },
      el('header', { class: 'grid gap-1' },
        el('div', { class: 'flex flex-wrap items-center gap-1.5 font-mono tracking-[.06em] uppercase' },
          el('span', { class: 'badge badge-sm badge-primary badge-outline', text: t('question', q.n ?? '') }),
          q.stage ? el('span', { class: 'badge badge-sm badge-ghost text-muted', text: q.stage }) : null,
          hasUndo ? el('span', { class: 'badge badge-sm normal-case tracking-normal ' + (q.reversible ? 'badge-success badge-outline' : 'badge-warning badge-soft font-semibold'),
            title: q.reversibleWhy || null, text: undoText }) : null,
          state),
        el('h2', { class: 'text-[18px] leading-[1.35] font-bold text-balance' }, inline(q.title))),
      q.why || (hasUndo && q.reversibleWhy) ? el('div', { class: 'alert alert-soft alert-info block text-base-content text-[14px] leading-normal px-3 py-1.5 [&_strong]:text-[var(--color-info)]' },
        q.why ? mdBox(q.why, el('strong', { text: t('whyDecide') })) : null,
        hasUndo && q.reversibleWhy ? mdBox(q.reversibleWhy, el('strong', { text: undoText + ': ' })) : null) : null,
      D.protos && D.protos[q.id] ? el('div', { class: 'flex flex-wrap items-center gap-2' },
        el('button', { type: 'button', class: 'btn btn-sm', text: t('openPrototype'),
          onclick: () => { protoUrl ||= URL.createObjectURL(new Blob([D.protos[q.id]], { type: 'text/html' })); window.open(protoUrl, '_blank', 'noopener'); } }),
        el('span', { class: 'text-[12px] text-muted', text: t('prototypeHint', own.length) })) : null,
      q.context && q.context.length ? el('div', { class: 'grid gap-2 min-w-0' }, q.context.map(block)) : null,
      own.length ? el('div', { class: 'grid gap-x-2 gap-y-1.5 grid-cols-[repeat(auto-fit,minmax(min(100%,15rem),1fr))]'
        + (own.length === 4 ? ' max-[1060px]:grid-cols-[repeat(auto-fit,minmax(min(100%,22rem),1fr))]' : '') }, own.map(optCard)) : null,
      q.recommendation ? el('p', { class: 'border-l-[3px] border-primary px-2.5 py-0.5' },
        el('strong', { class: 'text-primary' }, t('claudeRecommends'), ' ' + keyOf(recI) + '. ', inline(own[recI].label), ': '),
        inline(q.recommendation.why)) : null,
      el('div', { class: 'border-t border-dashed border-base-300 pt-2.5 grid gap-2' },
        el('div', { class: 'flex items-baseline gap-2' },
          el('span', { class: 'font-mono text-[11px] font-medium tracking-[.06em] uppercase text-muted', text: t('answerLabel') }),
          el('span', { class: 'text-[12px] text-muted', text: t(multi ? 'chooseMany' : 'chooseOne') })),
        el('div', { class: 'flex flex-wrap gap-1.5' }, options.map(choice)),
        el('div', { class: 'flex flex-wrap gap-2' }, otherBox, note),
        strip));
    const otherInput = inputs[own.length];

    function refresh() {
      const done = inputs.some((i) => i.checked);
      state.textContent = t(done ? 'chosen' : 'notChosen');
      state.classList.toggle('badge-success', done);
      state.classList.toggle('badge-soft', done);
      state.classList.toggle('badge-ghost', !done);
      for (const i of inputs) if (optCards.has(i.value)) optCards.get(i.value).dataset.chosen = String(i.checked);
      otherBox.hidden = !otherInput.checked;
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
      // null when complete, else what is missing.
      problem: () => {
        if (!inputs.some((i) => i.checked)) return t('problemNone');
        if (otherInput.checked && !otherBox.value.trim()) return t('problemOther');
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

  const fabCount = el('span', { class: 'font-mono text-[12px] text-muted whitespace-nowrap' });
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

  // The answers of every card, or null after pointing at the first card that is not complete.
  const collect = () => {
    const missing = cards.find((c) => c.problem());
    if (missing) {
      missing.card.classList.add('attention');
      missing.card.scrollIntoView({ behavior: 'smooth', block: 'start' });
      say('warn', t('question', missing.q.n ?? '') + ' ' + missing.problem() + '.');
      return null;
    }
    return cards.map((c) => c.text()).join('\n\n');
  };
  const copyAll = async () => {
    const text = collect();
    if (text == null) return;
    if (await copyText(text)) sayFor('ok', t('copiedAnswers', cards.length), 4000);
    else say('warn', t('copyFailed'));
  };
  const sendBtn = el('button', { type: 'button', class: btnCls('primary'), onclick: () => sendAll() }, t('sendAnswers'), kbd(KEY_HINT, 'kbd-xs'));
  const sendAll = async () => {
    const text = collect();
    if (text == null) return;
    sendBtn.disabled = true;
    try {
      await postText(text);
      store.set(null);
      sendBtn.textContent = t('sent');
      say('ok', t('sentToClaude'));
      closeTab();
    } catch (e) {
      sendBtn.disabled = false;
      say('warn', await copyText(text)
        ? t('sendFailedCopied')
        : t('sendFailedNoCopy'));
    }
  };
  const submit = () => (sendMode ? (sendBtn.disabled ? null : sendAll()) : copyAll());

  document.body.append(el('aside', { class: 'toast toast-end z-10 items-end', 'aria-label': t('sendAnswers') }, fabMsg, out,
    el('div', { class: 'flex items-center gap-1.5 bg-base-100 border border-base-300 rounded-box py-1 pr-1 pl-3 shadow-lg' }, fabCount, acceptBtn,
      sendMode ? [el('button', { type: 'button', class: btnCls(), title: t('copyToPaste'), onclick: copyAll }, 'Copy'), sendBtn]
        : el('button', { type: 'button', class: btnCls('primary'), onclick: copyAll }, t('copyAnswers'), kbd(KEY_HINT, 'kbd-xs')))));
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
