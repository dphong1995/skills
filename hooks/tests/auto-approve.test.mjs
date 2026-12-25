import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { decide } from '../auto-approve.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '../..');
const hook = join(root, 'hooks/auto-approve.mjs');
const ALLOW = '{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}';

test('rm rule: commands that pass', () => {
  for (const c of [
    'grep -rn "x/${" src',
    'docker run --rm img',
    'rm -rf ~/a/b',
    'rm -rf /Users/u/a/b/',
    "bash -c 'rm -rf /Users/u/a/b/c; npx tsc'",
    'rm -f /private/tmp/s/m/*',
    'rm -rf "/private/tmp/a b/c" 2>/dev/null',
    'rm -rf /tmp/x && rm -rf ~/a/b',
    "bash -c 'rm -rf /Users/u/a/b'",
    'sh -c "rm -rf /tmp/x/y" 2>&1',
    'rm -rf //Users/u/./a//b/. > /dev/null',
    'ls | xargs grep foo',
  ]) assert.equal(decide(c, '/Users/u'), true, c);
});

const passes = (...commands) => {
  for (const c of commands) assert.equal(decide(c, '/Users/u'), true, c);
};
const asks = (...commands) => {
  for (const c of commands) assert.equal(decide(c, '/Users/u'), false, c);
};

test('rm rule: nothing inside or reaching .git outside tmp', () => {
  asks(
    'rm -rf ~/a/b/.git*', 'rm -rf ~/a/b/.gi?', 'rm -rf ~/a/b/.*', 'rm -rf ~/a/b/.g*', 'rm -rf ~/a/b/.git/objects',
    'rm -rf ~/a/b/.git/refs/*', 'rm -rf ~/a/b/.git/hooks', 'rm -rf ~/a/b/.GIT/objects', 'rm -rf ~/a/b/*.git',
    'rm -rf ~/a/b/*git', 'rm -rf ~/a/b/?git', 'rm -rf /tmp/x/.git',
  );
  passes('rm -rf ~/a/b/*', 'rm -f ~/a/b/*.log', 'rm -rf ~/a/b/.next*', 'rm -rf /tmp/x/.git/objects', 'rm -rf /tmp/x/.g*');
});

test('rm rule: a quote closes the string only when the rm is inside it', () => {
  asks(
    `git commit -m "don't" && rm -rf ~/a/b ' ' /etc`, `echo "it's"; rm -rf /tmp/x/y ' ' $B`,
    `echo \\'; rm -rf /tmp/x/y ' ' $B`, `cat <<E\n'\nE\nrm -rf /tmp/x/y ' ' $B`, `# it's\nrm -rf /tmp/x/y ' ' $B`,
    `echo $'a\\'b'; rm -rf /tmp/x/y ' ' $B`, `echo "$(echo '"')"; rm -rf /tmp/x/y ' ' $B`,
  );
  passes(
    `git commit -m "don't" && bash -c 'rm -rf /tmp/x/y'`, `echo "$(date)"; bash -c 'rm -rf /tmp/x/y'`,
    'cat <<E\nx\nE\nrm -rf /tmp/x/y', '# clean\nrm -rf "/tmp/a b/c"',
  );
});

test('rm rule: eval and ssh', () => {
  asks('eval "rm -rf /tmp/x/y" $B', 'eval "rm -rf /tmp/x/y" /', 'ssh host "rm -rf /tmp/x/y" /', '/usr/bin/ssh h rm -rf /tmp/x/y');
  passes('rm -rf /tmp/ssh/eval.log', 'ssh host ls');
});

test('rm rule: gxargs, gparallel, watch and fd in any form', () => {
  asks(
    'cat l | gxargs rm -rf /tmp/x/y', 'fd x /tmp/a -x rm -rf /tmp/x/y', 'fd x -X rm /tmp/x/y',
    'fd x --exec rm /tmp/x/y', 'fdfind x --exec-batch rm /tmp/x/y', 'fd foo / -Hx rm -rf /tmp/x/y',
    'fd -HIx rm -rf /tmp/x/y', 'fd foo ~/a -uX rm -rf /tmp/x/y', 'fd x /tmp/a; rm -rf /tmp/x/y',
    'cat l | gparallel rm -rf /tmp/x/y', 'watch rm -rf /tmp/x/y',
  );
  passes('rm -rf /tmp/fd/watch.log', 'npm test -- --watch; rm -rf /tmp/x/y', 'fd x /tmp/a');
});

test('rm rule: env that splits a string', () => {
  asks(
    "env -S 'rm -rf /tmp/x/y' /etc", "env -iS 'rm -rf /tmp/x/y'", "/usr/bin/env -S'rm -rf /tmp/x/y'",
    "env -i '-S' 'rm -rf /tmp/x/y'", "env --split-string='rm -rf /tmp/x/y'", "genv --split 'rm -rf /tmp/x/y'",
  );
  passes('env -i FOO=1 ls; rm -rf /tmp/x/y', 'ls -S; rm -rf /tmp/x/y', 'rm -rf /tmp/x/.env; ls -S');
});

test('rm rule: a quote inside ${…} in double quotes', () => {
  asks(
    `echo "\${x#"'"}" ; rm -rf ~/a/b ' ' /etc`, `echo "\${x:-\${y#"'"}}" ; rm -rf ~/a/b ' ' /etc`,
    `echo \${x#\\'} ; rm -rf ~/a/b ' ' /etc`, `echo \${x#"'"} ; rm -rf ~/a/b ' ' /etc`,
  );
  passes(`echo "\${x}"; bash -c 'rm -rf /tmp/x/y'`, `echo \${x#\\'}; bash -c 'rm -rf /tmp/x/y'`, `echo \${x#"'"}; rm -rf "/tmp/a b/c"`);
});

test('rm rule: after -- every argument is a target', () => {
  asks('rm -rf /tmp/x/y -- -foo', "rm -rf -- '-foo' /tmp/x/y", 'rm -rf -- /tmp/x/y --', 'rm -rf --');
  passes('rm -rf -- /tmp/x/y', 'rm -rf -- /tmp/x/-foo', 'rm -rf -- /tmp/x/y && rm -f /tmp/x/z');
});

test('rm rule: the case of rm and its wrappers', () => {
  asks('RM -rf $B', '/bin/RM -rf ~', 'Rmdir x', 'ls | XARGS rm -rf /tmp/x/y');
});

test('rm rule: HOME set in the command', () => {
  asks('HOME=/ ; rm -rf ~/etc/x', 'export HOME=/tmp; rm -rf ~/a/b');
  asks(
    'HOME+=/..; rm -rf ~/etc/x', 'read HOME <<< /; rm -rf ~/etc/x', 'for HOME in /; do rm -rf ~/etc/x; done',
    'unset HOME; rm -rf ~/etc/x', 'printf -v HOME /; rm -rf ~/etc/x',
  );
  passes(
    'XDG_HOME=/x; rm -rf ~/a/b', 'HOME=/ ; rm -rf /tmp/x/y', 'echo $HOME ${HOME} ${HOME:-/x} ${#HOME}; rm -rf ~/a/b',
    'echo $HOMEDIR; rm -rf ~/a/b',
  );
});

test('rm rule: commands that still ask', () => {
  for (const c of [
    'rm -rf /', 'rm -rf ~', 'rm -rf ~/x', 'rm -rf ~/x/*', 'rm -rf /private/tmp', 'rm -rf /private/tmp/*',
    'rm -rf $B/*', 'rm -rf "$B"', 'rm -rf ~/a/b $X', 'rm -rf shots/*', 'ls | xargs rm', 'rm -rf ~/a/b/../..',
    'rm -rf ~/a/*/c', 'rm -rf ~/a/b/{x,y}', 'rm -rf ~/a/b\\ c', 'rm -rf ~/.ssh/x', 'rm -rf ~/Library/Caches/x',
    'rm -rf ~/a/b/.git', '/bin/rm -rf /etc/x', 'rm -rf ~/a/b && rm -rf $B', 'rmdir x',
    'rm -rf ~/a/b "$B"', "rm -rf ~/a/b '$B'", 'rm -rf /tmp/x/y"$B"', 'rm -rf /tmp/x/y$B', 'rm -rf ~/a/b"/../.."',
    'rm -rf ~/a/b &>/dev/null $B', 'rm -rf ~/a/b \\\n $B', 'rm -rf ~/a/b `pwd`', 'rm -rf ~/a/b/.git/*',
    'rm -rf ~/library/Caches/x', "echo \"don't\"; rm -rf ~/a/b '$B'",
    'cat l | xargs rm -rf /tmp/x/y', 'cat l | xargs -n1 rm -rf ~/a/b', 'cat l | parallel rm -rf /tmp/x/y',
  ]) assert.equal(decide(c, '/Users/u'), false, c);
});

// ---- the hook process ----

function setup({ on = true } = {}) {
  const home = mkdtempSync(join(tmpdir(), 'aa-'));
  const dir = join(home, '.claude/auto-approve');
  mkdirSync(dir, { recursive: true });
  if (on) writeFileSync(join(dir, 'on'), '');
  return { home, dir, last: join(dir, 'last.json') };
}

const request = (extra = {}) => ({
  session_id: 'sess-1', cwd: '/work', permission_mode: 'bypassPermissions', tool_name: 'Bash',
  tool_input: { command: 'grep -rn "x/${" src' }, ...extra,
});

// The env is built from scratch so no test can reach the real cmux socket.
function run(home, input, env = {}) {
  return new Promise((resolve) => {
    const started = Date.now();
    const child = spawn(process.execPath, [hook], { env: { HOME: home, PATH: process.env.PATH, ...env } });
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (d) => (stdout += d));
    child.stderr.on('data', (d) => (stderr += d));
    child.on('close', (code) => resolve({ code, stdout, stderr, ms: Date.now() - started }));
    child.stdin.end(typeof input === 'string' ? input : JSON.stringify(input));
  });
}

test('approves a bypass Bash command and records it', async () => {
  const { home, dir, last } = setup();
  const command = 'echo a\n' + 'b'.repeat(300);
  const r = await run(home, request({ tool_input: { command } }));
  assert.deepEqual([r.code, r.stdout, r.stderr], [0, ALLOW, '']);
  const rec = JSON.parse(readFileSync(last, 'utf8'));
  assert.deepEqual(Object.keys(rec).sort(), ['agent', 'at', 'command', 'cwd', 'session_id']);
  assert.equal(rec.command, ('echo a ' + 'b'.repeat(300)).slice(0, 120));
  assert.deepEqual([rec.session_id, rec.cwd, rec.agent], ['sess-1', '/work', null]);
  assert.equal(rec.at, new Date(rec.at).toISOString());
  assert.equal(statSync(last).mode & 0o777, 0o600);
  assert.deepEqual(readdirSync(dir).sort(), ['last.json', 'on']);
  await run(home, request({ agent_id: 'a1', agent_type: 'executor' }));
  assert.equal(JSON.parse(readFileSync(last, 'utf8')).agent, 'executor');
});

test('stays silent', async () => {
  const cases = [
    ['no on file', { on: false }, request()],
    ['default mode', {}, request({ permission_mode: 'default' })],
    ['acceptEdits mode', {}, request({ permission_mode: 'acceptEdits' })],
    ['other tool', {}, request({ tool_name: 'Read' })],
    ['refused rm', {}, request({ tool_input: { command: 'rm -rf $B' } })],
    ['malformed stdin', {}, '{"tool_name":'],
  ];
  for (const [name, opts, input] of cases) {
    const { home, last } = setup(opts);
    const r = await run(home, input);
    assert.deepEqual([r.code, r.stdout, r.stderr], [0, '', ''], name);
    assert.ok(!existsSync(last), name);
  }
});

test('a last.json that cannot be written does not stop the approval', async () => {
  const { home, last } = setup();
  mkdirSync(join(last, 'x'), { recursive: true });
  const r = await run(home, request());
  assert.deepEqual([r.code, r.stdout], [0, ALLOW]);
});

// ---- Feed ----

const b64 = (s) => Buffer.from(s).toString('base64');
const item = ({ id = 'req-1', session = 'sess-1', command = request().tool_input.command, asString = true, createdAt } = {}) => ({
  created_at: createdAt,
  kind: 'permissionRequest', source: 'claude', status: 'pending', request_id: id, tool_name: 'Bash',
  tool_input: asString ? JSON.stringify({ command }) : { command },
  workstream_id: `cmux-feed-v1:${b64('claude')}:${b64(session)}`,
});

// `lists(n)` gives the items of the n-th feed.list; null means the server never answers.
async function fakeFeed(home, lists, { path = join(home, 's'), ok = () => true } = {}) {
  const calls = [];
  const sockets = new Set();
  let connections = 0;
  let listed = 0;
  let replied = 0;
  const server = createServer((socket) => {
    connections++;
    sockets.add(socket);
    socket.on('error', () => {});
    let buf = '';
    socket.on('data', (d) => {
      buf += d;
      if (!buf.includes('\n')) return;
      const req = JSON.parse(buf.slice(0, buf.indexOf('\n')));
      calls.push(req);
      if (!lists) return;
      const result = req.method === 'feed.list' ? { items: lists(++listed) } : {};
      const accepted = req.method === 'feed.list' || ok(++replied);
      if (accepted === null) return socket.end();
      socket.end(JSON.stringify({ ok: accepted, result, id: req.id }) + '\n');
    });
  });
  await new Promise((resolve) => server.listen(path, resolve));
  const close = () => {
    for (const s of sockets) s.destroy();
    server.close();
  };
  return {
    env: { CMUX_SOCKET_PATH: path, CMUX_SURFACE_ID: 'surface-1' },
    close,
    connections: () => connections,
    replies: () => calls.filter((c) => c.method === 'feed.permission.reply').map((c) => c.params),
    lists: () => calls.filter((c) => c.method === 'feed.list'),
  };
}

async function withFeed(lists, fn, options) {
  const { home } = setup();
  const feed = await fakeFeed(home, lists, options);
  try {
    await fn(home, feed);
  } finally {
    feed.close();
  }
}

test('answers the matching Feed item', async () => {
  for (const asString of [true, false]) {
    await withFeed(() => [item({ asString })], async (home, feed) => {
      const r = await run(home, request(), feed.env);
      assert.equal(r.stdout, ALLOW);
      assert.deepEqual(feed.lists()[0].params, { pending_only: true });
      assert.deepEqual(feed.replies(), [{ request_id: 'req-1', mode: 'once' }]);
    });
  }
});

test('answers a Feed item that arrives late', async () => {
  await withFeed((n) => (n < 3 ? [] : [item()]), async (home, feed) => {
    await run(home, request(), feed.env);
    assert.equal(feed.lists().length, 3);
    assert.deepEqual(feed.replies(), [{ request_id: 'req-1', mode: 'once' }]);
  });
});

test('leaves the same command of another session alone', async () => {
  const items = [
    item({ id: 'other', session: 'sess-2' }),
    item({ id: 'longer', command: request().tool_input.command + ' x' }),
    { ...item({ id: 'question' }), kind: 'question' },
    item({ id: 'mine' }),
  ];
  await withFeed(() => items, async (home, feed) => {
    await run(home, request(), feed.env);
    assert.deepEqual(feed.replies(), [{ request_id: 'mine', mode: 'once' }]);
  });
});

test('keeps polling until a reply is ok', async () => {
  await withFeed(() => [item()], async (home, feed) => {
    await run(home, request(), feed.env);
    assert.equal(feed.lists().length, 2);
    assert.equal(feed.replies().length, 2);
  }, { ok: (n) => n > 1 });
});

test('a reply that fails does not skip the other items', async () => {
  await withFeed(() => [item({ id: 'a' }), item({ id: 'b' })], async (home, feed) => {
    await run(home, request(), feed.env);
    assert.deepEqual(feed.replies().map((r) => r.request_id), ['a', 'b']);
    assert.equal(feed.lists().length, 1);
  }, { ok: (n) => (n === 1 ? null : true) });
});

test('leaves an item from an older prompt alone', async () => {
  const at = (ms) => new Date(Date.now() - ms).toISOString();
  const old = item({ id: 'old', createdAt: at(60_000) });
  await withFeed((n) => (n < 2 ? [old] : [old, item({ id: 'new', createdAt: at(0) })]), async (home, feed) => {
    await run(home, request(), feed.env);
    assert.deepEqual(feed.replies(), [{ request_id: 'new', mode: 'once' }]);
  });
  await withFeed(() => [item({ createdAt: 'soon' })], async (home, feed) => {
    await run(home, request(), feed.env);
    assert.deepEqual(feed.replies(), [{ request_id: 'req-1', mode: 'once' }]);
  });
});

test('a silent socket does not hold the approval', async () => {
  await withFeed(null, async (home, feed) => {
    const r = await run(home, request(), feed.env);
    assert.deepEqual([r.code, r.stdout], [0, ALLOW]);
    assert.ok(r.ms < 3000, `${r.ms} ms`);
    assert.equal(feed.connections(), 1);
  });
});

test('skips Feed outside cmux', async () => {
  await withFeed(() => [item()], async (home, feed) => {
    const r = await run(home, request(), { CMUX_SOCKET_PATH: feed.env.CMUX_SOCKET_PATH });
    assert.equal(r.stdout, ALLOW);
    assert.equal(feed.connections(), 0);
  });
});

test('reads the socket path from last-socket-path', async () => {
  const { home } = setup();
  const feed = await fakeFeed(home, () => [item()]);
  const support = join(home, 'Library/Application Support/cmux');
  mkdirSync(support, { recursive: true });
  writeFileSync(join(support, 'last-socket-path'), feed.env.CMUX_SOCKET_PATH + '\n');
  try {
    await run(home, request(), { CMUX_SURFACE_ID: 'surface-1' });
    assert.deepEqual(feed.replies(), [{ request_id: 'req-1', mode: 'once' }]);
  } finally {
    feed.close();
  }
});

test('the settings fragment gives the hook longer than its Feed work', () => {
  const s = JSON.parse(readFileSync(join(root, 'settings/auto-approve.json'), 'utf8'));
  assert.equal(s.hooks.PermissionRequest[0].hooks[0].timeout, 10);
});
