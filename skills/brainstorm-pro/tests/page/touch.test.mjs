// The pages on a phone: 390 x 844 with a coarse pointer. The desktop and file pages get none of the touch-only controls.
import { after, before, describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { launch, sleep } from '../harness/browser.mjs';
import { PASSAGE_HELPERS, READY, ADDER, CHOOSER, COPY_OK, STATUS, still } from '../harness/page-helpers.mjs';
import { FIXTURES, outDir, render, serve } from '../harness/serve.mjs';
import { writeRound } from '../fixtures/round.mjs';

const dir = outDir('touch');
const PNG = FIXTURES + '/img.png';
const PHONE = { width: 390, height: 844, touch: true };
let b;

before(async () => { b = await launch(PHONE); });
after(async () => { await b.close(); });

const interview = async (name, opts) => {
  const s = serve(writeRound(outDir('touch/' + name)), dir + '/' + name + '/round.html', opts);
  await b.goto(await s.url, { ready: READY.interview });
  return s;
};
const review = async (name, opts) => {
  const s = serve(FIXTURES + '/doc.md', dir + '/' + name + '/review-01.html', opts);
  await b.goto(await s.url, { ready: READY.review, doc: true });
  return s;
};
// Sets files on the input a page expression gives, as the system picker does.
const pick = async (expr, files = [PNG]) => {
  const r = await b.send('Runtime.evaluate', { expression: expr });
  assert.ok(r.result.objectId, 'no file input: ' + expr);
  await b.send('DOM.setFileInputFiles', { files, objectId: r.result.objectId });
};
const addButtons = (label) => b.eval(`[...document.querySelectorAll('button')].filter((x) => x.textContent === ${JSON.stringify(label)} && x.checkVisibility()).length`);
const fileInputs = () => b.eval(`document.querySelectorAll('input[type=file]').length`);
// The visible buttons and nav links lower than 44 px.
const small = () => b.eval(`[...document.querySelectorAll('.btn, #qnav a')].filter((x) => x.checkVisibility({ visibilityProperty: true, opacityProperty: true }) && x.getBoundingClientRect().height < 43.5)
  .map((x) => x.textContent + ' ' + x.getBoundingClientRect().height)`);
// The fixed bar: the parent of the panel's buttons.
const BAR = `document.querySelector('aside button').parentElement`;
// On the review page the panel's first button is the general note's.
const REVIEW_BAR = `[...document.querySelectorAll('aside button')].pop().parentElement`;

describe('the interview page on a phone', () => {
  let s;
  before(async () => { s = await interview('interview'); });
  after(() => { s.kill(); });

  it('emulates a coarse pointer', async () => {
    assert.equal(await b.eval(`matchMedia('(pointer: coarse)').matches`), true);
  });

  it('keeps the count and the buttons in a bar at the bottom, not in the header', async () => {
    const r = await b.eval(`(() => { const bar = ${BAR}; const box = (x) => x.getBoundingClientRect();
      const btns = [...document.querySelectorAll('aside button')].filter((x) => x.checkVisibility());
      const count = [...bar.children].find((x) => /câu$/.test(x.textContent));
      return { header: box(document.querySelector('header')).bottom, bar: box(bar).bottom, barTop: box(bar).top, vh: innerHeight, n: btns.length,
        inBar: btns.every((x) => x.parentElement === bar), count: !!count, tops: btns.map((x) => box(x).top), right: Math.max(...btns.map((x) => box(x).right)),
        hints: [...bar.querySelectorAll('kbd')].map((k) => getComputedStyle(k).display) }; })()`);
    assert.ok(r.n >= 3, 'recommendations, copy and send');
    assert.ok(r.inBar && r.count);
    assert.ok(Math.abs(r.bar - r.vh) < 1, `the bar ends at ${r.bar} of ${r.vh}`);
    assert.ok(r.tops.every((t) => t >= r.barTop && t > r.header), 'no button in the header');
    assert.ok(r.right <= 390, `a button ends at ${r.right}`);
    assert.ok(r.hints.length >= 1 && r.hints.every((d) => d === 'none'), 'key hints: ' + r.hints);
  });

  it('the bottom bar never covers a focused box', async () => {
    for (const from of ['0', 'document.documentElement.scrollHeight']) {
      await b.eval(`document.activeElement.blur(); scrollTo({ top: ${from}, behavior: 'instant' }); document.querySelector('#q02-note').focus()`);
      await still(b);
      const r = await b.eval(`({ box: document.querySelector('#q02-note').getBoundingClientRect().bottom, bar: ${BAR}.getBoundingClientRect().top })`);
      assert.ok(r.box <= r.bar, `the box ends at ${r.box}, the bar starts at ${r.bar}`);
    }
    // A box left under the bar is scrolled above it by the page's scroll padding.
    await b.eval(`(() => { document.activeElement.blur(); const t = document.querySelector('#q01-note'); scrollBy({ top: t.getBoundingClientRect().bottom - innerHeight, behavior: 'instant' }); t.focus(); t.scrollIntoView({ block: 'nearest' }); })()`);
    await still(b);
    assert.ok(await b.eval(`document.querySelector('#q01-note').getBoundingClientRect().bottom <= ${BAR}.getBoundingClientRect().top`));
  });

  it('hides the bottom bar while the keyboard is open', async () => {
    const hidden = () => b.eval(`getComputedStyle(${BAR}).visibility === 'hidden'`);
    // The keyboard takes the lower part of the window.
    const keyboard = (open) => b.resize(PHONE.width, open ? 480 : PHONE.height);
    await b.eval(`document.querySelector('#q02-note').focus()`);
    assert.equal(await hidden(), false, 'a focused box without a keyboard');
    try {
      await keyboard(true);
      await b.until(`getComputedStyle(${BAR}).visibility === 'hidden'`);
      await b.eval('document.activeElement.blur()');
      await b.until(`getComputedStyle(${BAR}).visibility !== 'hidden'`, { what: 'the bar in a low window with no focused box' });
      await b.eval(`document.querySelector('#q02-note').focus()`);
      await b.until(`getComputedStyle(${BAR}).visibility === 'hidden'`);
    } finally { await keyboard(false); }
    await b.until(`getComputedStyle(${BAR}).visibility !== 'hidden'`);
    await b.eval('document.activeElement.blur()');
  });

  it('makes every button and question link at least 44 px high', async () => {
    assert.deepEqual(await small(), []);
  });

  it('adds an image from the picker to the note box', async () => {
    assert.equal(await addButtons('Thêm ảnh'), 2, 'one per note box, none for a hidden Other box');
    assert.equal(await b.eval(`document.querySelector('input[type=file]').accept + ' ' + document.querySelector('input[type=file]').multiple`), 'image/png,image/jpeg,image/gif,image/webp true');
    const input = `[...document.querySelectorAll('#card-q02 input[type=file]')].pop()`;
    await pick(input);
    await b.until(`document.querySelector('#q02-note').value === '[Image #1]'`);
    await b.until(`document.querySelector('#card-q02 figure img').naturalWidth > 0`);
    assert.deepEqual(await small(), [], 'with a thumbnail and its remove button');
  });

  it('the picker takes the same photo twice', async () => {
    await pick(`[...document.querySelectorAll('#card-q02 input[type=file]')].pop()`);
    await b.until(`document.querySelector('#q02-note').value === '[Image #1][Image #2]'`);
  });

  it('gives the Other box its own button once it is shown', async () => {
    await b.click('#q02-opt-other');
    assert.equal(await addButtons('Thêm ảnh'), 3);
    await pick(`document.querySelector('#card-q02 input[type=file]')`);
    await b.until(`document.querySelector('#q02-other').value === '[Image #3]'`);
    assert.deepEqual(b.unexpectedErrors(), []);
  });

  it('links the prototype to its served address', async () => {
    const r = await b.eval(`(async () => { const a = document.querySelector('#card-q01 a[target=_blank].btn');
      return { text: a.textContent, path: new URL(a.href).pathname, want: location.pathname + 'proto/q01', status: (await fetch(a.href)).status }; })()`);
    assert.equal(r.text, 'Mở prototype ↗');
    assert.equal(r.path, r.want);
    assert.equal(r.status, 200);
  });
});

describe('the review page on a phone', () => {
  let s;
  before(async () => { s = await review('review'); await b.eval(PASSAGE_HELPERS); });
  after(() => { s.kill(); });

  it('hides the bottom bar while the keyboard is open', async () => {
    const hidden = () => b.eval(`getComputedStyle(${REVIEW_BAR}).visibility === 'hidden'`);
    // The keyboard takes the lower part of the window.
    const keyboard = (open) => b.resize(PHONE.width, open ? 480 : PHONE.height);
    await b.eval(`document.querySelector('[aria-label="Góp ý: Chung"]').focus()`);
    assert.equal(await hidden(), false, 'a focused box without a keyboard');
    try {
      await keyboard(true);
      await b.until(`getComputedStyle(${REVIEW_BAR}).visibility === 'hidden'`);
      await b.eval('document.activeElement.blur()');
      await b.until(`getComputedStyle(${REVIEW_BAR}).visibility !== 'hidden'`, { what: 'the bar in a low window with no focused box' });
      await b.eval(`document.querySelector('[aria-label="Góp ý: Chung"]').focus()`);
      await b.until(`getComputedStyle(${REVIEW_BAR}).visibility === 'hidden'`);
    } finally { await keyboard(false); }
    await b.until(`getComputedStyle(${REVIEW_BAR}).visibility !== 'hidden'`);
    await b.eval('document.activeElement.blur()');
  });

  it('makes every button and section link at least 44 px high', async () => {
    assert.ok(await b.eval(`document.querySelectorAll('#qnav a').length`) > 0);
    assert.deepEqual(await small(), []);
  });

  it('adds an image from the picker to the general note', async () => {
    await pick(`document.querySelector('[aria-label="Góp ý: Chung"]').closest('[data-note]').querySelector('input[type=file]')`);
    await b.until(`document.querySelector('[aria-label="Góp ý: Chung"]').value === '[Image #1]'`);
  });

  it('puts the adder well below a selection, and its comment box survives a tap on add image', async () => {
    const phrase = await b.eval(`(() => { const p = [...document.querySelectorAll('#main > article p')].find((x) => x.textContent.trim().length > 20 && !x.closest('[data-note]'));
      return p.firstChild.textContent.slice(0, 8); })()`);
    await b.twSettle();
    await b.eval(`T.select(${JSON.stringify(phrase)})`);
    await b.until(`!!document.querySelector(${JSON.stringify(ADDER('passage'))})`);
    await sleep(200);
    const gap = await b.eval(`(() => { const rs = getSelection().getRangeAt(0).getClientRects();
      return document.querySelector('body > [data-adders]').getBoundingClientRect().top - rs[rs.length - 1].bottom; })()`);
    assert.ok(gap >= 27.5, 'the gap is ' + gap);
    await b.click(ADDER('passage'));
    await b.until(`!!document.querySelector('[data-hl] textarea')`);
    await b.eval(`HTMLInputElement.prototype.click = function () {}`);
    await b.click('[data-hl] [data-add-image] button');
    await sleep(100);
    assert.equal(await b.eval(`document.querySelectorAll('[data-hl]').length`), 1);
    assert.equal(await b.twWrites(), 0, 'no class first compiled by a late box');
    assert.deepEqual(b.unexpectedErrors(), []);
  });
});

describe('an empty passage comment and the photo picker', () => {
  let s;
  const box = `document.querySelector('[data-hl] textarea')`;
  const input = `document.querySelector('[data-hl] input[type=file]')`;
  const comments = () => b.eval(`document.querySelectorAll('[data-hl]').length`);
  before(async () => { s = await review('picker'); await b.eval(PASSAGE_HELPERS); await b.eval(`HTMLInputElement.prototype.click = function () {}`); });
  after(() => { s.kill(); });

  // A new comment with its picker open and its box blurred, as iOS leaves it.
  const pickerOpen = async () => {
    await b.eval(`[...document.querySelectorAll('[data-hl]')].forEach((h) => h.querySelector('button').click())`);
    const phrase = await b.eval(`[...document.querySelectorAll('#main > article p')].find((x) => x.textContent.trim().length > 20 && !x.closest('[data-note]')).textContent.slice(0, 8)`);
    await b.twSettle();
    await b.eval(`T.select(${JSON.stringify(phrase)})`);
    await b.until(`!!document.querySelector(${JSON.stringify(ADDER('passage'))})`);
    await b.click(ADDER('passage'));
    await b.until(`document.activeElement === ${box}`);
    await b.click('[data-hl] [data-add-image] button');
    await b.eval(`${box}.blur()`);
    await sleep(100);
  };

  it('survives a blur while the picker is open and while the upload runs', async () => {
    await pickerOpen();
    assert.equal(await comments(), 1, 'picker open');
    await b.eval(`(() => { const real = window.fetch; window.fetch = (...a) => new Promise((done) => { window.__upload = () => { window.fetch = real; done(real(...a)); }; }); })()`);
    await pick(input);
    await b.until(`!!window.__upload`);
    await b.eval(`${box}.focus(); ${box}.blur()`);
    await sleep(100);
    assert.equal(await comments(), 1, 'upload running');
    await b.eval(`window.__upload()`);
    await b.until(`/^\\[Image #\\d+\\]$/.test(${box}.value)`);
    assert.deepEqual(b.unexpectedErrors(), []);
  });

  it('goes away when the picker is cancelled', async () => {
    await pickerOpen();
    assert.equal(await comments(), 1);
    await b.eval(`${input}.dispatchEvent(new Event('cancel'))`);
    await b.until(`!document.querySelector('[data-hl]') && !document.querySelector('mark[data-c]')`);
  });

  it('stays when the picker is cancelled with the box focused', async () => {
    await pickerOpen();
    await b.eval(`${box}.focus(); ${input}.dispatchEvent(new Event('cancel'))`);
    await sleep(100);
    assert.equal(await comments(), 1);
  });

  it('goes away when the upload fails', async () => {
    await pickerOpen();
    assert.equal(await comments(), 1);
    await b.eval(`window.fetch = () => Promise.reject(new Error('offline'))`);
    await pick(input);
    await b.until(`!document.querySelector('[data-hl]')`);
  });
});

// Holds every image upload until window.__held[i](ok) releases it (false: the connection drops), and records each request.
const HOLD = `(() => { const real = window.fetch; window.__posts = []; window.__held = []; window.fetch = (url, o) => { window.__posts.push(String(url));
  if (!String(url).endsWith('/image')) return real(url, o);
  return new Promise((done, fail) => window.__held.push((ok) => (ok === false ? fail(new TypeError('offline')) : done(real(url, o))))); }; })()`;
const posted = () => b.eval(`window.__posts.filter((u) => u.endsWith('/answers')).length`);
const asideButton = (start) => `[...document.querySelectorAll('aside button')].find((x) => x.textContent.startsWith(${JSON.stringify(start)}))`;
const busy = () => b.eval(`[...document.querySelectorAll('[data-add-image] button')].filter((x) => x.getAttribute('aria-busy') === 'true').map((x) => x.textContent)`);
const WAITING = 'Đang tải ảnh, xong sẽ tự gửi.';
const NETWORK = 'Không tải được ảnh lên: kiểm tra kết nối (4G, VPN) rồi thử lại.';
const NOT_SENT = NETWORK + ' Chưa gửi gì: bấm gửi lại nếu vẫn muốn gửi.';
const locked = () => b.eval(`({ buttons: [...document.querySelectorAll('aside button')].filter((x) => !x.disabled).map((x) => x.textContent),
  content: document.querySelector('#main').inert, boxes: [...document.querySelectorAll('textarea:not(#out)')].filter((x) => !x.closest('[inert]')).length })`);
const LOCKED = { buttons: [], content: true, boxes: 0 };
// Holds the post of the answers until window.__answer() lets the connection drop.
const HOLD_ANSWERS = `(() => { const real = window.fetch; window.fetch = (url, o) => (String(url).endsWith('/answers')
  ? new Promise((done, fail) => { window.__answer = () => { window.fetch = real; fail(new TypeError('offline')); }; }) : real(url, o)); })()`;
const inert = (expr) => b.eval(`!!${expr}.closest('[inert]')`);
// The server exits with the answer, so a thumbnail asked for just before it may not load.
const errorsBesideThumbs = () => b.unexpectedErrors().filter((e) => !/Failed to load resource.*\/images\//.test(e));

describe('sending while a photo uploads, on the interview page', () => {
  const answered = async (name) => {
    const s = await interview(name);
    await b.eval(HOLD);
    await b.click('#q01-opt-a');
    await b.click('#q02-opt-x');
    await pick(`[...document.querySelectorAll('#card-q02 input[type=file]')].pop()`);
    await b.until(`window.__held.length === 1`);
    return s;
  };

  it('waits, posts by itself with the Image line, then stays locked', async () => {
    const s = await answered('held');
    try {
      assert.deepEqual(await busy(), ['Đang tải ảnh…']);
      await b.eval(`${asideButton('Gửi')}.click()`);
      await b.press('Enter', { meta: true });
      await sleep(300);
      assert.equal(await b.status(), WAITING);
      await b.click('#q02-opt-y');
      assert.equal(await b.status(), WAITING, 'a tap does not clear it');
      assert.equal(await posted(), 0);
      await b.eval(`window.__held[0]()`);
      const a = await s.answers();
      assert.equal(a.code, 0);
      assert.ok(a.lines.some((l) => /^Image #1: .+\.png$/.test(l)), a.lines.join('\n'));
      await b.until(`${STATUS}.startsWith('Đã gửi cho Claude')`);
      assert.deepEqual(await busy(), []);
      assert.equal(await posted(), 1);
      assert.deepEqual(await locked(), LOCKED);
      const state = () => b.eval(`[...document.querySelectorAll('#main input')].map((x) => x.checked).join()`);
      const before = await state();
      await b.click('#q01-opt-b');
      for (const k of ['j', 'a', 'r', 'g']) await b.press(k);
      await b.press('Enter', { meta: true });
      await b.eval(`document.querySelector('#main').dispatchEvent(new Event('input', { bubbles: true }))`);
      assert.equal(await state(), before);
      assert.equal(await b.status(), 'Đã gửi cho Claude. Có thể đóng tab này.');
      assert.deepEqual(errorsBesideThumbs(), []);
    } finally { s.kill(); }
  });

  it('does not send when the upload fails, and leaves the buttons usable', async () => {
    const s = await answered('held-fail');
    try {
      await b.eval(`${asideButton('Gửi')}.click()`);
      await b.eval(`window.__held[0](false)`);
      await b.until(`${STATUS} === ${JSON.stringify(NOT_SENT)}`);
      await b.click('#q02-opt-y');
      assert.equal(await b.status(), NOT_SENT, 'a tap does not clear it');
      assert.equal(await posted(), 0);
      assert.equal(await b.eval(`${asideButton('Gửi')}.disabled`), false);
      await b.eval(`${asideButton('Gửi')}.click()`);
      assert.equal((await s.answers()).code, 0);
    } finally { s.kill(); }
  });
});

describe('what an upload does not delay, on the interview page', () => {
  const uploadingInterview = async (name, box) => {
    const s = await interview(name);
    await b.eval(HOLD);
    await b.click('#q01-opt-a');
    if (box === 'other') await b.click('#q02-opt-other');
    await pick(box === 'other' ? `document.querySelector('#card-q02 input[type=file]')` : `[...document.querySelectorAll('#card-q02 input[type=file]')].pop()`);
    await b.until(`window.__held.length === 1`);
    return s;
  };

  it('reports a question with no choice at once, and sends nothing when the upload ends', async () => {
    const s = await uploadingInterview('held-none', 'note');
    try {
      await b.eval(`${asideButton('Gửi')}.click()`);
      assert.match(await b.status(), /^Câu \d+ chưa chọn phương án\.$/);
      await b.eval(`window.__held[0]()`);
      await b.until(`document.querySelector('#q02-note').value.includes('[Image #')`);
      await sleep(200);
      assert.equal(await posted(), 0);
    } finally { s.kill(); }
  });

  it('reports an empty Other with no upload into its box at once', async () => {
    const s = await uploadingInterview('held-other-empty', 'note');
    try {
      await b.click('#q02-opt-other');
      await b.eval(`${asideButton('Gửi')}.click()`);
      assert.match(await b.status(), /^Câu \d+ chọn "Khác" nhưng chưa gõ phương án\.$/);
      assert.equal(await posted(), 0);
    } finally { s.kill(); }
  });

  it('a report cancels the send already waiting', async () => {
    const s = await uploadingInterview('held-cancel', 'note');
    try {
      await b.click('#q02-opt-x');
      await b.eval(`${asideButton('Gửi')}.click()`);
      assert.equal(await b.status(), WAITING);
      await b.click('#q02-opt-other');
      await b.eval(`${asideButton('Gửi')}.click()`);
      // Not b.click: the report is still scrolling the page.
      await b.eval(`document.querySelector('#q02-opt-x').click()`);
      await b.eval(`window.__held[0]()`);
      await b.until(`document.querySelector('#q02-note').value.includes('[Image #')`);
      await sleep(200);
      assert.equal(await posted(), 0);
    } finally { s.kill(); }
  });

  it('waits for an Other box holding only a photo still uploading', async () => {
    const s = await uploadingInterview('held-other-photo', 'other');
    try {
      await b.eval(`${asideButton('Gửi')}.click()`);
      assert.equal(await b.status(), WAITING);
      await b.eval(`window.__held[0]()`);
      const a = await s.answers();
      assert.ok(a.lines.some((l) => l.includes('Other: [Image #1]')), a.lines.join('\n'));
    } finally { s.kill(); }
  });

  it('copies nothing and says to copy again', async () => {
    const s = await uploadingInterview('held-copy', 'note');
    try {
      await b.click('#q02-opt-x');
      await b.eval(COPY_OK);
      await b.eval(`${asideButton('Copy')}.click()`);
      await sleep(200);
      assert.equal(await b.status(), 'Ảnh đang tải, tải xong thì bấm Copy lại.');
      assert.equal(await b.eval(`window.__copied === null && document.querySelector('#out').hidden`), true);
      await b.eval(`window.__held[0]()`);
      await b.until(`document.querySelector('#q02-note').value.includes('[Image #')`);
      await b.eval(`${asideButton('Copy')}.click()`);
      await b.until(`(window.__copied || '').includes('Image #1: ')`);
    } finally { s.kill(); }
  });

  it('is inert while the answer is posted, and not after the post fails', async () => {
    const s = await interview('held-post');
    try {
      await b.eval(HOLD_ANSWERS);
      await b.click('#q01-opt-a');
      await b.click('#q02-opt-x');
      await b.eval(`${asideButton('Gửi')}.click()`);
      await b.until(`!!window.__answer`);
      assert.equal(await inert(`document.querySelector('#q02-note')`), true);
      await b.eval(`window.__answer()`);
      await b.until(`!${asideButton('Gửi')}.disabled`);
      assert.equal(await inert(`document.querySelector('#q02-note')`), false);
    } finally { s.kill(); }
  });
});

describe('sending while a photo uploads, on the review page', () => {
  const GENERAL = `document.querySelector('[aria-label="Góp ý: Chung"]')`;
  const uploadingReview = async (name, text) => {
    const s = await review(name);
    await b.eval(HOLD);
    if (text) await b.eval(`${GENERAL}.focus(); ${GENERAL}.value = ${JSON.stringify(text)}; ${GENERAL}.dispatchEvent(new Event('input', { bubbles: true }))`);
    await pick(`${GENERAL}.closest('[data-note]').querySelector('input[type=file]')`);
    await b.until(`window.__held.length === 1`);
    return s;
  };

  it('waits after the chooser, posts by itself with the Image line, then stays locked', async () => {
    const s = await uploadingReview('held-review', 'see this ');
    try {
      await b.eval(`${asideButton('Duyệt')}.click()`);
      await b.choose('d');
      await sleep(300);
      assert.equal(await b.status(), WAITING);
      assert.equal(await posted(), 0);
      await b.eval(`window.__held[0]()`);
      const a = await s.answers();
      assert.equal(a.lines[0], 'Decision: Approve');
      assert.ok(a.lines.some((l) => /^Image #1: .+\.png$/.test(l)), a.lines.join('\n'));
      await b.until(`${STATUS}.startsWith('Đã gửi: Duyệt')`);
      const sent = await b.status();
      assert.deepEqual(await locked(), LOCKED);
      await b.click('#topic');
      for (const k of ['j', 'c', 'g']) await b.press(k);
      await b.press('Enter', { meta: true, shift: true });
      assert.equal(await b.status(), sent);
      assert.equal(await b.eval(`!!document.querySelector('dialog[open]')`), false);
      assert.deepEqual(errorsBesideThumbs(), []);
    } finally { s.kill(); }
  });

  it('a send with no note yet waits, then asks about the photo note', async () => {
    const s = await uploadingReview('held-empty');
    try {
      await b.press('Enter', { meta: true, shift: true });
      assert.equal(await b.status(), WAITING);
      assert.equal(await posted(), 0);
      await b.eval(`window.__held[0]()`);
      await b.choose('d');
      assert.ok((await s.answers()).lines.some((l) => l.startsWith('Image #1: ')));
    } finally { s.kill(); }
  });

  it('opening the chooser again cancels the waiting send, and Esc leaves nothing waiting', async () => {
    const s = await uploadingReview('held-reopen', 'see this ');
    try {
      await b.eval(`${asideButton('Duyệt')}.click()`);
      await b.choose('d');
      assert.equal(await b.status(), WAITING);
      await b.eval(`${asideButton('Gửi góp ý')}.click()`);
      await b.until(CHOOSER);
      assert.equal(await b.status(), '');
      await b.eval(`window.__held[0]()`);
      await b.until(`/\\[Image #\\d+\\]/.test(${GENERAL}.value)`);
      await sleep(200);
      assert.equal(await posted(), 0);
      await b.press('Escape');
      await sleep(200);
      assert.equal(await b.eval(`!!document.querySelector('dialog[open]')`), false);
      assert.equal(await posted(), 0);
    } finally { s.kill(); }
  });

  it('is inert while the answer is posted, and not after the post fails', async () => {
    const s = await review('held-post-review');
    try {
      await b.eval(HOLD_ANSWERS);
      await b.eval(`${GENERAL}.focus(); ${GENERAL}.value = 'x'; ${GENERAL}.dispatchEvent(new Event('input', { bubbles: true }))`);
      await b.eval(`${asideButton('Duyệt')}.click()`);
      await b.choose('d');
      await b.until(`!!window.__answer`);
      assert.deepEqual([await inert(`document.querySelector('#main')`), await inert(GENERAL)], [true, true]);
      await b.eval(`window.__answer()`);
      await b.until(`!${asideButton('Duyệt')}.disabled`);
      assert.deepEqual([await inert(`document.querySelector('#main')`), await inert(GENERAL)], [false, false]);
    } finally { s.kill(); }
  });

  it('does not send when the upload fails', async () => {
    const s = await uploadingReview('held-review-fail', 'see this ');
    try {
      await b.eval(`${asideButton('Gửi góp ý')}.click()`);
      await b.choose('s');
      await b.eval(`window.__held[0](false)`);
      await b.until(`${STATUS} === ${JSON.stringify(NOT_SENT)}`);
      assert.equal(await posted(), 0);
      assert.equal(await b.eval(`${asideButton('Gửi góp ý')}.disabled || ${asideButton('Duyệt')}.disabled`), false);
    } finally { s.kill(); }
  });
});

describe('an upload failure stays on screen', () => {
  let s;
  before(async () => { s = await review('failure-stays'); await b.eval(PASSAGE_HELPERS); });
  after(() => { s.kill(); });

  it('after the empty comment it was for is gone', async () => {
    const phrase = await b.eval(`[...document.querySelectorAll('#main > article p')].find((x) => x.textContent.trim().length > 20 && !x.closest('[data-note]')).textContent.slice(0, 8)`);
    await b.twSettle();
    await b.eval(`HTMLInputElement.prototype.click = function () {}; T.select(${JSON.stringify(phrase)})`);
    await b.until(`!!document.querySelector(${JSON.stringify(ADDER('passage'))})`);
    await b.click(ADDER('passage'));
    await b.click('[data-hl] [data-add-image] button');
    await b.eval(`document.querySelector('[data-hl] textarea').blur(); window.__real = window.fetch; window.fetch = () => Promise.reject(new TypeError('offline'))`);
    await pick(`document.querySelector('[data-hl] input[type=file]')`);
    await b.until(`!document.querySelector('[data-hl]')`);
    await sleep(100);
    assert.equal(await b.status(), NETWORK);
  });

  it('after a later photo of the same pick is saved', async () => {
    const general = `document.querySelector('[aria-label="Góp ý: Chung"]')`;
    await b.eval(`(() => { let n = 0; window.fetch = (...a) => (n++ ? window.__real(...a) : Promise.reject(new TypeError('offline'))); })()`);
    await pick(`${general}.closest('[data-note]').querySelector('input[type=file]')`, [PNG, PNG]);
    await b.until(`/^\\[Image #\\d+\\]$/.test(${general}.value)`);
    await sleep(100);
    assert.equal(await b.status(), NETWORK);
  });
});

describe('the adder when the tap has cleared the selection', () => {
  it('still comments on the passage it was placed for', async () => {
    const s = await review('tap-clears');
    try {
      await b.eval(PASSAGE_HELPERS);
      const phrase = await b.eval(`[...document.querySelectorAll('#main > article p')].find((x) => x.textContent.trim().length > 20 && !x.closest('[data-note]')).textContent.slice(0, 8)`);
      await b.twSettle();
      await b.eval(`T.select(${JSON.stringify(phrase)})`);
      await b.until(`!!document.querySelector(${JSON.stringify(ADDER('passage'))})`);
      await sleep(200);
      await b.eval(`getSelection().removeAllRanges()`);
      await sleep(200);
      await b.eval(`document.querySelector(${JSON.stringify(ADDER('passage'))}).click()`);
      await b.until(`!!document.querySelector('[data-hl] textarea')`);
      assert.equal(await b.eval(`document.querySelector('mark[data-c]').textContent`), phrase);
    } finally { s.kill(); }
  });
});

describe('add image, elsewhere', () => {
  it('is named in English with --lang en', async () => {
    const s = await interview('en', { args: ['--lang', 'en'] });
    try { assert.equal(await addButtons('Add image'), 2); } finally { s.kill(); }
  });

  it('is not on a page opened as a file, whose prototype is still a blob button', async () => {
    const out = dir + '/file/round.html';
    assert.equal(render(writeRound(outDir('touch/file')), out).code, 0);
    await b.goto('file://' + out, { ready: READY.interview });
    assert.equal(await fileInputs(), 0);
    const r = await b.eval(`(() => { const c = document.querySelector('#card-q01'); const x = [...c.querySelectorAll('button')].find((y) => y.textContent === 'Mở prototype ↗');
      window.open = (u) => { window.__opened = u; }; x.click(); return { links: c.querySelectorAll('a[target=_blank].btn').length, url: window.__opened }; })()`);
    assert.equal(r.links, 0);
    assert.ok(r.url.startsWith('blob:'));
  });

  it('is not on a desktop page', async () => {
    const d = await launch();
    const s = serve(writeRound(outDir('touch/desktop')), dir + '/desktop/round.html');
    try {
      await d.goto(await s.url, { ready: READY.interview });
      assert.equal(await d.eval(`document.querySelectorAll('input[type=file]').length`), 0);
    } finally { s.kill(); await d.close(); }
  });
});
