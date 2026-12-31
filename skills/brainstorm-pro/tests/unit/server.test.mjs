import { after, before, describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { FIXTURES, outDir, parseAnswers, render, serve, USAGE } from '../harness/serve.mjs';
import { writeRound } from '../fixtures/round.mjs';

const dir = outDir('server');
const png = readFileSync(FIXTURES + '/img.png');
const caseDir = (name) => { const d = join(dir, 'cases', name); mkdirSync(d, { recursive: true }); return d; };

describe('the served interview page', () => {
  let s, origin, base, round;
  const H = (type, o = origin) => ({ 'Content-Type': type, ...(o ? { Origin: o } : {}) });
  const post = (p, type, body, o) => fetch(origin + base + p, { method: 'POST', headers: H(type, o), body });
  // A rejected oversized body may reach the client as a status or as a reset connection, depending on timing.
  const statusOf = (p) => p.then((r) => r.status, () => 'reset');

  before(async () => {
    const d = caseDir('serve');
    round = writeRound(d);
    s = serve(round, d + '/page.html');
    const url = new URL(await s.url);
    origin = url.origin;
    base = url.pathname;
  });
  after(() => s.kill());

  it('serves the page with its endpoints and keeps them out of the written file', async () => {
    const page = await (await fetch(origin + base)).text();
    assert.ok(page.includes(JSON.stringify(base + 'answers')) && page.includes(JSON.stringify(base + 'image')));
    assert.equal(readFileSync(join(dir, 'cases/serve/page.html'), 'utf8').includes('"upload"'), false);
    assert.equal((await fetch(origin + base + 'nope')).status, 404);
    assert.equal((await fetch(origin + '/' + 'a'.repeat(32) + '/')).status, 404, 'a wrong token');
    assert.equal((await post('nope', 'application/json', '{}')).status, 404);
  });

  it('serves a prototype by question id', async () => {
    const d = caseDir('proto');
    let id;
    const file = writeRound(d, (x) => { const q = x.questions.find((y) => y.prototype); id = q.id = q.id + ' é'; });
    const p = serve(file, d + '/page.html');
    try {
      const url = new URL(await p.url);
      const r = await fetch(url.href + 'proto/' + encodeURIComponent(id));
      assert.equal(r.status, 200);
      assert.equal(r.headers.get('content-type'), 'text/html; charset=utf-8');
      assert.equal(r.headers.get('cache-control'), 'no-store');
      assert.equal(await r.text(), readFileSync(FIXTURES + '/prototype.html', 'utf8'));
      // An opaque origin: the prototype cannot read the token page or post answers.
      assert.equal(r.headers.get('content-security-policy'), 'sandbox allow-scripts allow-forms allow-modals');
      // The served page only says which questions have one; the written file keeps the HTML for its blob button.
      const served = await (await fetch(url.href)).text();
      assert.ok(served.includes('"protos":' + JSON.stringify({ [id]: true })));
      assert.equal(served.includes('proto-picker-highlight'), false);
      assert.ok(readFileSync(d + '/page.html', 'utf8').includes('proto-picker-highlight'));
      for (const bad of ['nope', 'constructor', '%E0%A4%A', '']) assert.equal((await fetch(url.href + 'proto/' + bad)).status, 404, bad);
      assert.ok((await (await fetch(url.href)).text()).includes(JSON.stringify(url.pathname + 'proto/')));
      assert.equal(readFileSync(d + '/page.html', 'utf8').includes(url.pathname + 'proto/'), false);
    } finally { p.kill(); }
  });

  it('saves an upload beside the page and serves it back', async () => {
    const r = await post('image', 'image/png', png);
    assert.equal(r.status, 200);
    const j = await r.json();
    assert.deepEqual(j, { n: 1, path: join(dir, 'cases/serve/images/page-1.png'), url: base + 'images/page-1.png' });
    assert.ok(readFileSync(j.path).equals(png));
    assert.equal((await post('image', 'image/jpeg; charset=x', png)).status, 200, 'a content type with parameters');
    const g = await fetch(origin + j.url);
    assert.equal(g.status, 200);
    assert.equal(g.headers.get('content-type'), 'image/png');
    assert.equal(g.headers.get('cache-control'), 'no-store');
    assert.ok(Buffer.from(await g.arrayBuffer()).equals(png));
    assert.equal((await fetch(origin + base + 'images/nope.png')).status, 404);
    for (const n of ['..%2Fpage.html', '../page.html', '..%2F..%2Fetc%2Fpasswd', '']) assert.equal((await fetch(origin + base + 'images/' + n)).status, 404, 'traversal ' + n);
  });

  it('refuses a wrong origin, a wrong type, an empty body and one that is too big', async () => {
    assert.equal((await post('image', 'image/png', png, 'http://evil.example')).status, 403);
    assert.equal((await post('image', 'image/png', png, null)).status, 403, 'no Origin header');
    assert.equal((await post('answers', 'application/json', '{"text":"x"}', 'http://evil.example')).status, 403);
    assert.equal((await post('image', 'text/plain', png)).status, 415);
    assert.equal((await post('image', 'image/svg+xml', png)).status, 415);
    assert.equal((await post('image', 'image/png', Buffer.alloc(0))).status, 400);
    assert.equal(await statusOf(post('image', 'image/png', Buffer.alloc(21 * 1024 * 1024))), 413);
    assert.equal((await post('answers', 'text/plain', '{"text":"x"}')).status, 415);
    assert.equal((await post('answers', 'application/json', '')).status, 400);
    assert.equal((await post('answers', 'application/json', 'not json')).status, 400);
    assert.equal((await post('answers', 'application/json', '{"text":"   "}')).status, 400);
    assert.equal((await post('answers', 'application/json', '{"text":5}')).status, 400);
    assert.equal(await statusOf(post('answers', 'application/json', JSON.stringify({ text: 'x'.repeat(1024 * 1024 + 10) }))), 413);
  });

  it('prints ANSWERS <source> and the text, then exits 0', async () => {
    const r = await post('answers', 'application/json', JSON.stringify({ text: '  [q01] Which?\nPick: A. Plain add\n ' }));
    assert.equal(r.status, 200);
    assert.deepEqual(await r.json(), { ok: true });
    const done = await s.done;
    assert.equal(done.code, 0);
    assert.equal(done.stdout, `${join(dir, 'cases/serve/page.html')}\nServing ${origin + base}\nANSWERS ${round}\n[q01] Which?\nPick: A. Plain add\n`);
  });
});

describe('the served document page', () => {
  const post = (url, body) => fetch(url.href + 'answers', { method: 'POST', headers: { 'Content-Type': 'application/json', Origin: url.origin }, body: JSON.stringify(body) });

  it('serves a review page and prints ANSWERS <document> the same way', async () => {
    const d = caseDir('doc');
    const s = serve(FIXTURES + '/doc.md', d + '/review-01.html');
    const url = new URL(await s.url);
    const page = await (await fetch(url.href)).text();
    assert.ok(page.includes('"review":true'));
    assert.ok(readFileSync(d + '/review-01.html', 'utf8').includes('"review":true'), 'the written file is the review page too');
    const r = await post(url, { text: 'Decision: Approve' });
    assert.equal(r.status, 200);
    const done = await s.done;
    assert.equal(done.code, 0);
    assert.deepEqual(parseAnswers(done.stdout), { src: FIXTURES + '/doc.md', lines: ['Decision: Approve'] });
  });

  const stateOf = (d) => JSON.parse(readFileSync(d + '/.review-state.json', 'utf8'));

  it('saves the notes the review posts into the state file, dropping malformed items', async () => {
    const d = caseDir('notes');
    const s = serve(FIXTURES + '/doc.md', d + '/review-01.html');
    const url = new URL(await s.url);
    const good = [{ kind: 'section', key: 'Design', text: 'a' },
      { kind: 'passage', key: 'Overview', lines: 'lines 5', quote: 'q', text: 'b' },
      { kind: 'edit', key: 'Overview', lines: 'lines 5', quote: 'q', to: 'z', text: '' }];
    const bad = [null, 'x', 5, [], { kind: 'section', key: 'k' }, { kind: 1, key: 'k', text: 't' }, { kind: 'section', key: 'k', text: 't', lines: 3 },
      { kind: 'other', key: 'k', text: 't' }, { kind: 'edit', key: 'k', quote: 'q', text: '' }, { kind: 'edit', key: 'k', quote: 'q', to: 5, text: '' }];
    assert.equal((await post(url, { text: 'Decision: Revise', notes: [...bad, ...good] })).status, 200);
    const done = await s.done;
    assert.equal(done.code, 0);
    assert.equal(done.stderr, '');
    assert.deepEqual(parseAnswers(done.stdout), { src: FIXTURES + '/doc.md', lines: ['Decision: Revise'] });
    assert.deepEqual(Object.values(stateOf(d))[0].notes, good);
  });

  it('prints ANSWERS and exits 0 with one stderr line when the notes cannot be saved', async () => {
    const d = caseDir('notes-fail');
    const s = serve(FIXTURES + '/doc.md', d + '/review-01.html');
    const url = new URL(await s.url);
    rmSync(d + '/.review-state.json');
    mkdirSync(d + '/.review-state.json');
    assert.equal((await post(url, { text: 'Decision: Approve', notes: [{ kind: 'general', key: 'General', text: 'a' }] })).status, 200);
    const done = await s.done;
    assert.equal(done.code, 0);
    assert.match(done.stderr, /^Could not save the review notes: .+\n$/);
    assert.equal(done.stderr.trim().split('\n').length, 1);
    assert.deepEqual(parseAnswers(done.stdout).lines, ['Decision: Approve']);
  });

  it('a review POST whose notes are not an array leaves the state as written', async () => {
    const d = caseDir('notes-none');
    const s = serve(FIXTURES + '/doc.md', d + '/review-01.html');
    const url = new URL(await s.url);
    assert.equal((await post(url, { text: 'Decision: Approve', notes: 'nope' })).status, 200);
    await s.done;
    assert.equal(Object.values(stateOf(d))[0].notes, undefined);
  });

  it('--open writes a read-only page and exits 0; a failing open exits 4', () => {
    const d = caseDir('open');
    const r = render(FIXTURES + '/doc.md', d + '/page.html', ['--open']);
    assert.equal(r.code, 0, r.stderr);
    assert.equal(r.stdout, d + '/page.html\n');
    assert.ok(readFileSync(d + '/page.html', 'utf8').includes('"review":false'));
    const f = render(FIXTURES + '/doc.md', d + '/fail.html', ['--open'], { bin: 'failbin' });
    assert.equal(f.code, 4);
    assert.match(f.stderr, /Could not open a browser/);
    const g = render(FIXTURES + '/doc.md', d + '/fail2.html', ['--serve'], { bin: 'failbin' });
    assert.equal(g.code, 4);
    assert.match(g.stdout, /^.*fail2\.html\nServing http:\/\/127\.0\.0\.1:\d+\/[0-9a-f]{32}\/\n$/);
  });
});

describe('render-interview.mjs on bad input', () => {
  it('prints the usage and exits 1 without a source, an output or with both --serve and --open', () => {
    const d = caseDir('usage');
    for (const [src, out, args] of [[null, null, []], [FIXTURES + '/doc.md', null, []], [FIXTURES + '/doc.md', d + '/x.html', ['--serve', '--open']]]) {
      const r = render(src, out, args);
      assert.equal(r.code, 1);
      assert.equal(r.stderr.trim(), USAGE);
      assert.equal(r.stdout, '');
    }
  });

  it('refuses a --lang other than vi or en with the usage and exit 1, and writes the page language otherwise', () => {
    const d = caseDir('lang');
    for (const args of [['--lang', 'fr'], ['--lang']]) {
      const r = render(FIXTURES + '/doc.md', d + '/x.html', args);
      assert.equal(r.code, 1);
      assert.equal(r.stderr.trim(), USAGE);
    }
    for (const lang of ['vi', 'en']) {
      const r = render(FIXTURES + '/doc.md', d + '/' + lang + '.html', ['--lang', lang]);
      assert.equal(r.code, 0, r.stderr);
      assert.match(readFileSync(d + '/' + lang + '.html', 'utf8'), new RegExp('"lang":"' + lang + '"'));
    }
  });

  it('writes the page and prints its path for a good round', () => {
    const d = caseDir('good');
    const r = render(writeRound(d), d + '/out/page.html');
    assert.equal(r.code, 0, r.stderr);
    assert.equal(r.stdout, d + '/out/page.html\n');
    const html = readFileSync(d + '/out/page.html', 'utf8');
    assert.ok(html.includes('"Fixture round"') && !html.includes('/*__INTERVIEW_DATA__*/'));
    assert.equal(html.includes('"send"'), false);
  });

  it('rejects invalid JSON in one line', () => {
    const d = caseDir('bad-json');
    writeFileSync(d + '/round.json', '{ "questions": [');
    const r = render(d + '/round.json', d + '/page.html');
    assert.equal(r.code, 1);
    assert.match(r.stderr, /round\.json: not valid JSON: /);
    assert.equal(r.stderr.trim().split('\n').length, 1);
    assert.ok(!/\n\s+at /.test(r.stderr));
  });

  const big = join(dir, 'cases', 'big.png');
  const cases = {
    'empty questions': [(x) => { x.questions = []; }, '"questions" must be a non-empty array'],
    'missing title': [(x) => { delete x.questions[0].title; }, 'questions[0] is missing "title"'],
    'missing options': [(x) => { delete x.questions[1].options; }, 'questions[1] is missing "options"'],
    'the old recommended flag': [(x) => { x.questions[0].options[0].recommended = true; }, 'has "recommended"; name the pick in the question\'s "recommendation"'],
    'a recommendation naming no option': [(x) => { x.questions[0].recommendation.option = 'zzz'; }, 'option "zzz" is not an option id'],
    'an unknown field': [(x) => { x.questions[0].titel = 'x'; }, 'unknown field "titel"; did you mean "title"?'],
    'a missing code file': [(x) => { x.questions[0].context[1].file = '/nonexistent/code.ts'; }, 'cannot read /nonexistent/code.ts (ENOENT)'],
    'relative root': [(x) => { x.root = 'fixtures'; }, '"root" must be an absolute path: fixtures'],
    'relative code file': [(x) => { x.questions[0].context[1].file = 'fixtures/code.ts'; }, 'code "file" must be an absolute path: fixtures/code.ts'],
    'lines outside the file': [(x) => { x.questions[0].context[1].lines = [1, 99]; }, 'lines 1-99 are outside'],
    'code without lines or text': [(x) => { delete x.questions[0].context[1].lines; }, 'needs "lines" or "text"'],
    'image without a file': [(x) => { delete x.questions[0].context[4].file; }, 'img block needs "file"'],
    'image of a wrong type': [(x) => { x.questions[0].context[4].file = 'fixtures/code.ts'; }, 'is not an image the page shows'],
    'image over 3 MB': [(x) => { x.questions[0].context[4].file = big; }, 'is 3.1 MB, over 3 MB; resize a copy first'],
  };
  for (const [name, [mutate, message]] of Object.entries(cases)) {
    it('rejects ' + name, () => {
      mkdirSync(join(dir, 'cases'), { recursive: true });
      if (!existsSync(big)) writeFileSync(big, Buffer.alloc(3.1 * 1048576));
      const d = caseDir(name.replace(/\W+/g, '-'));
      const r = render(writeRound(d, mutate), d + '/page.html');
      assert.equal(r.code, 1);
      assert.ok(r.stderr.includes(message), r.stderr);
      assert.equal(r.stderr.trim().split('\n').length, 1, 'one line');
      assert.ok(!/\n\s+at /.test(r.stderr), 'no stack frame');
      assert.equal(existsSync(d + '/page.html'), false, 'no page is written');
    });
  }
});
