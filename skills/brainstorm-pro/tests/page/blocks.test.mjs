import { after, before, describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { launch } from '../harness/browser.mjs';
import { READY } from '../harness/page-helpers.mjs';
import { outDir, serve } from '../harness/serve.mjs';
import { writeRound } from '../fixtures/round.mjs';

const dir = outDir('blocks');
let b, s;

const lines = (n, word) => Array.from({ length: n }, (_, i) => `const ${word}${i + 1} = ${i + 1};`).join('\n');
// The fixture round with a long code block, a long diff and a block that cites lines far down a file.
const longRound = () => {
  writeFileSync(dir + '/long.ts', lines(120, 'v') + '\n');
  return writeRound(dir, (data) => {
    data.questions[0].context.push(
      { t: 'code', label: 'Long code', lang: 'ts', text: lines(60, 'a') },
      { t: 'diff', label: 'Long diff', before: { text: lines(60, 'a'), lang: 'ts' }, after: { text: lines(60, 'b'), lang: 'ts' } },
      { t: 'code', label: 'Cited', file: dir + '/long.ts', lines: [80, 82] });
  });
};
const figure = (label) => `[...document.querySelectorAll('#card-q01 figure')].find((f) => f.querySelector('figcaption').textContent.startsWith('${label}'))`;
// The elements of a figure that really scroll up and down.
const SCROLLERS = `(f) => [f, ...f.querySelectorAll('*')].filter((e) => /auto|scroll/.test(getComputedStyle(e).overflowY) && e.scrollHeight > e.clientHeight)`;
const mainBox = `(() => { const m = document.querySelector('main'), r = m.getBoundingClientRect(), c = getComputedStyle(m);
  return { width: r.width, content: r.width - parseFloat(c.paddingLeft) - parseFloat(c.paddingRight), left: r.left, right: document.documentElement.clientWidth - r.right,
    scroll: document.documentElement.scrollWidth }; })()`;

describe('shared blocks', () => {
  before(async () => {
    s = serve(longRound(), dir + '/round.html');
    const url = await s.url;
    b = await launch({ width: 1512, height: 860 });
    await b.goto(url, { ready: READY.interview });
  });
  after(async () => { s.kill(); await b.close(); });

  it('the page fills a 14-inch screen', async () => {
    const r = await b.eval(mainBox);
    assert.equal(r.content, 1448);
    assert.equal(r.scroll, 1512);
  });

  it('caps the page on a wide monitor', async () => {
    await b.resize(2560, 860);
    try {
      const r = await b.eval(mainBox);
      assert.equal(r.width, 1760);
      assert.ok(Math.abs(r.left - r.right) <= 1, JSON.stringify(r));
    } finally { await b.resize(1512, 860); }
  });

  it('long code scrolls inside its block', async () => {
    const code = await b.eval(`(${SCROLLERS})(${figure('Long code')}).map((e) => e.clientHeight)`);
    assert.equal(code.length, 1, JSON.stringify(code));
    assert.ok(code[0] <= 340, String(code[0]));
    const diff = await b.eval(`(() => {
      const all = (${SCROLLERS})(${figure('Long diff')});
      const box = all[0], sides = [...box.querySelectorAll('pre code')];
      const tops = () => sides.map((c) => c.getBoundingClientRect().top);
      const before = tops();
      box.scrollTop = 100;
      const moved = tops().map((y, i) => before[i] - y);
      box.scrollTop = 0;
      return { n: all.length, height: box.clientHeight, sides: sides.length, moved };
    })()`);
    assert.equal(diff.n, 1);
    assert.ok(diff.height <= 340, String(diff.height));
    assert.ok(diff.sides >= 2, 'both sides sit in the one scroll container');
    assert.ok(diff.moved.every((m) => m === 100), JSON.stringify(diff.moved));
  });

  it('code lines are 13 px on 20 px', async () => {
    const r = await b.eval(`[...${figure('Long code')}.querySelectorAll('pre')].map((p) => {
      const c = getComputedStyle(p); return [c.fontSize, c.lineHeight, p.querySelector('span').getBoundingClientRect().height]; })`);
    assert.ok(r.length >= 1);
    for (const x of r) assert.deepEqual(x, ['13px', '20px', 20]);
  });

  it('the file viewer opens on the cited line', async () => {
    await b.eval(`[...${figure('Cited')}.querySelectorAll('button')].find((x) => x.textContent === 'Xem toàn file').click()`);
    const r = await b.eval(`(() => {
      const mark = document.querySelector('dialog[open] .bg-mark');
      let box = mark.parentElement;
      while (box.scrollHeight <= box.clientHeight || !/auto|scroll/.test(getComputedStyle(box).overflowY)) box = box.parentElement;
      const m = mark.getBoundingClientRect(), v = box.getBoundingClientRect();
      return { top: m.top - v.top, bottom: v.bottom - m.bottom, scrolled: box.scrollTop };
    })()`);
    assert.ok(r.scrolled > 0 && r.top >= 0 && r.bottom >= 0, JSON.stringify(r));
    await b.press('Escape');
  });
});
