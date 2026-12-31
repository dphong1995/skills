// --phone and --mac, exit 5, and serving through a fake tailscale CLI. No browser; nothing outside 127.0.0.1.
import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { FIXTURES, TESTS, outDir, render, serve, USAGE } from '../harness/serve.mjs';

const dir = outDir('phone');
const caseDir = (name) => { const d = join(dir, name); mkdirSync(d, { recursive: true }); return d; };
const doc = FIXTURES + '/doc.md';
const bridge = { CLAUDE_CODE_BRIDGE_SESSION_ID: 'session-1' };
const BRIDGED = 'Remote Control is connected: rerun in the background with --phone, or with --mac when the user is at the Mac (references/phone.md)';

describe('the bridge variable and the flags', () => {
  it('drops the bridge variable from the environment', () => {
    const d = caseDir('env');
    const had = process.env.CLAUDE_CODE_BRIDGE_SESSION_ID;
    process.env.CLAUDE_CODE_BRIDGE_SESSION_ID = 'developer';
    try {
      assert.equal(render(doc, d + '/a.html', ['--open']).code, 0);
      assert.equal(render(doc, d + '/b.html', ['--open'], { env: bridge }).code, 5);
    } finally {
      if (had === undefined) delete process.env.CLAUDE_CODE_BRIDGE_SESSION_ID;
      else process.env.CLAUDE_CODE_BRIDGE_SESSION_ID = had;
    }
  });

  for (const flag of ['--serve', '--open']) {
    it(`exits 5 and writes nothing for ${flag} with Remote Control and no --phone or --mac`, () => {
      const d = caseDir('bridged' + flag);
      const r = render(doc, d + '/page.html', [flag], { env: bridge });
      assert.deepEqual(r, { code: 5, stdout: '', stderr: BRIDGED + '\n' });
      assert.equal(existsSync(d + '/page.html'), false);
      assert.equal(existsSync(d + '/.review-state.json'), false);
    });
  }

  it('--mac runs as without Remote Control', () => {
    const d = caseDir('mac');
    const r = render(doc, d + '/page.html', ['--open', '--mac'], { env: bridge });
    assert.deepEqual(r, { code: 0, stdout: d + '/page.html\n', stderr: '' });
    assert.equal(render(doc, d + '/no.html', ['--open', '--mac'], { env: bridge, bin: 'failbin' }).code, 4);
  });

  it('refuses both flags together, or either without --serve or --open', () => {
    const d = caseDir('usage');
    for (const args of [['--serve', '--phone', '--mac'], ['--phone'], ['--mac']]) {
      const r = render(doc, d + '/page.html', args);
      assert.deepEqual(r, { code: 1, stdout: '', stderr: USAGE + '\n' }, args.join(' '));
    }
  });
});

const FAKE = join(TESTS, 'harness', 'fake-tailscale.mjs');
const fake = (d, mode = 'ok') => ({ TAILSCALE_BIN: FAKE, PHONE_PROBE_HOST: 'http://127.0.0.1', FAKE_TS_LOG: d + '/ts.log', FAKE_TS_MODE: mode });
const served = (d) => (existsSync(d + '/ts.log') ? readFileSync(d + '/ts.log', 'utf8').trim().split('\n').map((l) => JSON.parse(l)) : []);
const alive = (pid) => { try { process.kill(pid, 0); return true; } catch (e) { return false; } };
const gone = async (pid) => {
  for (let i = 0; i < 100 && alive(pid); i++) await new Promise((r) => setTimeout(r, 20));
  return !alive(pid);
};
// `open` fails here (failbin, exit 4), so a phone run that reaches exit 0 or stays up never opened a browser.
const start = (d, { args = ['--phone'], mode, env, bin = 'failbin', flag } = {}) => serve(doc, d + '/page.html', { args, bin, flag, env: { ...fake(d, mode), ...env } });
const post = (url, path, origin, type = 'application/json', body = JSON.stringify({ text: 'Decision: Approve' })) =>
  fetch(url.href + path, { method: 'POST', headers: { 'Content-Type': type, Origin: origin }, body });
const png = readFileSync(FIXTURES + '/img.png');

describe('serving a page to the phone', () => {
  it('prints PHONE after Serving, serves the same port and opens no browser', async () => {
    const d = caseDir('link');
    const s = start(d);
    try {
      const link = new URL(await s.phone);
      const url = new URL(await s.url);
      assert.equal(link.href, `https://mac.tail-test.ts.net:${url.port}${url.pathname}`);
      const [child] = served(d);
      assert.deepEqual(child.args, ['serve', `--https=${url.port}`, `http://127.0.0.1:${url.port}`]);
      assert.equal(child.cli, '1');

      assert.equal((await post(url, 'answers', 'http://evil.example')).status, 403);
      assert.equal((await post(url, 'image', url.origin, 'image/png', png)).status, 200);
      assert.equal((await post(url, 'answers', link.origin)).status, 200);
      const done = await s.done;
      assert.equal(done.code, 0);
      assert.equal(done.stderr, '');
      assert.equal(done.stdout, `${d}/page.html\nServing ${url.href}\nPHONE ${link.href}\nANSWERS ${doc}\nDecision: Approve\n`);
    } finally { s.kill(); }
  });

  it('stops tailscale serve after the answer', async () => {
    const d = caseDir('answered');
    const s = start(d);
    try {
      const link = new URL(await s.phone);
      assert.equal((await post(new URL(await s.url), 'answers', link.origin)).status, 200);
      assert.equal((await s.done).code, 0);
      assert.ok(await gone(served(d)[0].pid));
    } finally { s.kill(); }
  });

  it('stays up about a second after the answer, and takes no second one', async () => {
    const d = caseDir('linger');
    const s = start(d);
    try {
      const link = new URL(await s.phone);
      const url = new URL(await s.url);
      let exited = false;
      s.done.then(() => { exited = true; });
      assert.equal((await post(url, 'answers', link.origin)).status, 200);
      const t0 = Date.now();
      await new Promise((r) => setTimeout(r, 300));
      assert.equal(exited, false, 'the response still has time to travel');
      assert.ok(alive(served(d)[0].pid), 'and tailscale serve to carry it');
      assert.equal((await post(url, 'answers', link.origin)).status, 404);
      const done = await s.done;
      assert.ok(Date.now() - t0 >= 700, 'about 1 s');
      assert.equal(done.code, 0);
      assert.equal(done.stdout.match(/^ANSWERS /gm).length, 1);
    } finally { s.kill(); }
  });

  it('stops the whole process group of a wrapper around the CLI', async () => {
    const d = caseDir('wrapper');
    const wrapper = d + '/tailscale';
    // The exit line keeps the shell alive as the parent of the real process.
    writeFileSync(wrapper, `#!/bin/sh\n'${process.execPath}' '${FAKE}' "$@"\nexit $?\n`, { mode: 0o755 });
    const s = start(d, { env: { TAILSCALE_BIN: wrapper } });
    let pid;
    try {
      await s.phone;
      pid = served(d)[0].pid;
      s.kill();
      const done = await s.done;
      assert.equal(done.stderr, '', 'its own shutdown is not a lost link');
      assert.ok(await gone(pid), 'the process behind the wrapper is stopped');
    } finally {
      s.kill();
      if (pid && alive(pid)) process.kill(pid);
    }
  });

  it('serves round 2 again with the same notes and changes when it went unanswered', async () => {
    const d = caseDir('again');
    const md = d + '/doc.md';
    copyFileSync(doc, md);
    copyFileSync(FIXTURES + '/code.ts', d + '/code.ts');
    const first = serve(md, d + '/review-01.html');
    try {
      const url = new URL(await first.url);
      const notes = [{ kind: 'general', key: 'General', text: 'earlier note' }];
      assert.equal((await post(url, 'answers', url.origin, 'application/json', JSON.stringify({ text: 'Decision: Revise', notes }))).status, 200);
      await first.done;
    } finally { first.kill(); }
    copyFileSync(FIXTURES + '/doc-v2.md', md);
    const changes = async (args, out) => {
      const s = serve(md, out, { args, bin: args[0] === '--phone' ? 'failbin' : 'fakebin', env: fake(d) });
      try {
        const page = await (await fetch((await s.url))).text();
        return JSON.parse(/^const D = (.*);$/m.exec(page)[1]).doc.changes;
      } finally { s.kill(); await s.done; }
    };
    const phone = await changes(['--phone'], d + '/review-02.html');
    const mac = await changes(['--mac'], d + '/review-02.html');
    assert.equal(phone.round, 2);
    assert.equal(phone.notes[0].text, 'earlier note');
    assert.ok(phone.changed.length + phone.added.length > 0);
    assert.deepEqual(mac, phone);
  });

  it('refuses the Tailscale origin without --phone', async () => {
    const d = caseDir('no-phone');
    const s = start(d, { args: ['--mac'], bin: 'fakebin' });
    try {
      const url = new URL(await s.url);
      assert.equal((await post(url, 'answers', `https://mac.tail-test.ts.net:${url.port}`)).status, 403);
      assert.deepEqual(served(d), []);
    } finally { s.kill(); }
  });

  for (const signal of ['SIGTERM', 'SIGINT', 'SIGHUP']) {
    it('stops tailscale serve on ' + signal, async () => {
      const d = caseDir(signal);
      const s = start(d);
      try {
        await s.phone;
        s.kill(signal);
        await s.done;
        assert.ok(await gone(served(d)[0].pid));
      } finally { s.kill(); }
    });
  }

  it('starts tailscale serve again when another page was changing its config', async () => {
    const d = caseDir('busy');
    const s = start(d, { mode: 'busy' });
    try {
      const link = new URL(await s.phone);
      assert.equal(served(d).length, 2);
      assert.equal((await post(new URL(await s.url), 'answers', link.origin)).status, 200);
      const done = await s.done;
      assert.deepEqual([done.code, done.stderr], [0, '']);
      assert.ok(await gone(served(d)[1].pid));
    } finally { s.kill(); }
  });

  it('exits 6 when tailscale serve stops while waiting', async () => {
    const d = caseDir('dies');
    const s = start(d, { mode: 'dies' });
    try {
      await s.phone;
      const done = await s.done;
      assert.equal(done.code, 6);
      assert.match(done.stderr, /^No phone link: tailscale serve stopped.*\n$/);
    } finally { s.kill(); }
  });

  const failures = {
    stopped: [{ mode: 'stopped' }, /not running \(Stopped\)/],
    nohttps: [{ mode: 'nohttps' }, /HTTPS/],
    servefails: [{ mode: 'servefails' }, /serve is not allowed here/],
    statusfails: [{ mode: 'statusfails' }, /failed to connect to local Tailscale service/],
    'a missing CLI': [{ env: { TAILSCALE_BIN: join(dir, 'no-such-tailscale') } }, /no-such-tailscale.*ENOENT/],
  };
  for (const [name, [opts, cause]] of Object.entries(failures)) {
    it('exits 6 with one line naming the cause: ' + name, async () => {
      const d = caseDir('fail-' + name.replace(/\W+/g, '-'));
      const s = start(d, opts);
      try {
        const done = await s.done;
        assert.equal(done.code, 6, done.stderr);
        assert.match(done.stderr, /^No phone link: .+\n$/);
        assert.match(done.stderr, cause);
        assert.equal(done.stdout.includes('PHONE'), false);
        for (const child of served(d)) assert.ok(await gone(child.pid));
      } finally { s.kill(); }
    });
  }

  it('--open --phone serves a read-only page that takes nothing back', async () => {
    const d = caseDir('read-only');
    const s = start(d, { flag: '--open' });
    try {
      const link = new URL(await s.phone);
      const url = new URL(await s.url);
      assert.ok((await (await fetch(url.href)).text()).includes('"review":false'));
      assert.equal((await post(url, 'answers', link.origin)).status, 404);
      assert.equal((await post(url, 'image', url.origin, 'image/png', png)).status, 404);
      assert.equal(existsSync(d + '/.review-state.json'), false);
      s.kill();
      await s.done;
      assert.ok(await gone(served(d)[0].pid));
    } finally { s.kill(); }
  });
});
