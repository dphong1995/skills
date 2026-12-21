import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, rmSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const script = join(dirname(fileURLToPath(import.meta.url)), '..', 'scripts', 'squash.mjs');
const root = mkdtempSync(join(tmpdir(), 'squash-test-'));
after(() => rmSync(root, { recursive: true, force: true }));

let n = 0;
const git = (repo, ...a) => {
  const r = spawnSync('git', ['-C', repo, '-c', 'user.name=t', '-c', 'user.email=t@t', ...a], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  return r.stdout.trim();
};

function mkRepo({ branch = 'T6IR-123-demo', commits = 3 } = {}) {
  const repo = join(root, `r${++n}`);
  spawnSync('git', ['init', '-q', '-b', branch, repo]);
  writeFileSync(join(repo, 'a.txt'), 'base\n');
  git(repo, 'add', '.');
  git(repo, 'commit', '-q', '-m', 'base');
  const start = git(repo, 'rev-parse', 'HEAD');
  for (let i = 0; i < commits; i++) {
    writeFileSync(join(repo, `f${i}.txt`), `${i}\n`);
    git(repo, 'add', '.');
    git(repo, 'commit', '-q', '-m', `step ${i}`);
  }
  return { repo, start };
}

function run(repo, start, msg, extra = []) {
  const f = join(root, `m${++n}.txt`);
  writeFileSync(f, msg);
  return spawnSync(process.execPath, [script, repo, start, f, ...extra], { encoding: 'utf8' });
}

const good = 'T6IR-123 - Add the demo flag\n\nThe flag lets us demo.\n\n- Add the flag\n- Wire it up\n\nCo-Authored-By: X <x@y>\n';

function rejects(msg, pattern) {
  const { repo, start } = mkRepo();
  const head = git(repo, 'rev-parse', 'HEAD');
  const r = run(repo, start, msg);
  assert.equal(r.status, 2, r.stdout + r.stderr);
  if (pattern) assert.match(r.stdout, pattern);
  assert.equal(git(repo, 'rev-parse', 'HEAD'), head);
  return r;
}

test('squashes a valid message', () => {
  const { repo, start } = mkRepo();
  const oldTree = git(repo, 'rev-parse', 'HEAD^{tree}');
  const r = run(repo, start, good);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.equal(git(repo, 'rev-list', '--count', `${start}..HEAD`), '1');
  assert.equal(spawnSync('git', ['-C', repo, 'log', '-1', '--format=%B'], { encoding: 'utf8' }).stdout.trim(), good.trim());
  assert.equal(git(repo, 'rev-parse', 'HEAD^{tree}'), oldTree);
  assert.match(r.stdout, /SQUASHED 3 commits into/);
  assert.match(r.stdout, /UNDO: git -C/);
});

test('rejects a subject-only message', () => rejects('T6IR-123 - Add the demo flag\n', /MSG \d+: .*bullet/));
test('rejects a subject without the branch ticket', () => rejects('Add the flag\n\n- one\n', /MSG 1: .*T6IR-123/));
test('rejects a subject over 72 characters', () => rejects(`T6IR-123 - ${'x'.repeat(70)}\n\n- one\n`, /MSG 1: .*72/));
test('rejects a body line over 72 characters', () => rejects(`T6IR-123 - Add\n\n- ${'x'.repeat(80)}\n`, /MSG 3: .*72/));
test('rejects seven bullets', () => rejects(`T6IR-123 - Add\n\n${[1, 2, 3, 4, 5, 6, 7].map((i) => `- b${i}`).join('\n')}\n`, /1-6 bullet/));
test('rejects a Phase line', () => rejects('T6IR-123 - Add\n\n- Phase 2 work\n', /banned/));
test('rejects a missing blank line 2', () => rejects('T6IR-123 - Add\n- one\n', /MSG 2: .*blank/));
test('rejects an unindented continuation line', () => rejects('T6IR-123 - Add\n\n- one\ncontinued\n', /MSG 4: .*two spaces/));

test('reports every violation at once', () => {
  const r = rejects('Add the flag.\n', null);
  assert.ok(r.stdout.trim().split('\n').filter((l) => l.startsWith('MSG ')).length >= 2, r.stdout);
});

test('accepts a continuation line indented by two spaces', () => {
  const { repo, start } = mkRepo();
  const r = run(repo, start, 'T6IR-123 - Add\n\n- one\n  more\n', ['--check']);
  assert.equal(r.status, 0, r.stdout);
});

test('accepts a long trailer line', () => {
  const { repo, start } = mkRepo();
  const msg = `T6IR-123 - Add\n\n- one\n\nCo-Authored-By: ${'Y'.repeat(80)} <y@z>\n`;
  const r = run(repo, start, msg);
  assert.equal(r.status, 0, r.stdout + r.stderr);
});

test('accepts no ticket on a branch without one', () => {
  const { repo, start } = mkRepo({ branch: 'main' });
  const r = run(repo, start, 'Add the demo flag\n\n- one\n');
  assert.equal(r.status, 0, r.stdout + r.stderr);
});

test('skips fewer than two commits', () => {
  const { repo, start } = mkRepo({ commits: 1 });
  const r = run(repo, start, good);
  assert.equal(r.status, 3);
  assert.match(r.stdout, /^SKIP:/);
});

test('skips a range with a merge commit', () => {
  const { repo, start } = mkRepo({ commits: 2 });
  git(repo, 'checkout', '-q', '-b', 'side', start);
  writeFileSync(join(repo, 's.txt'), 's\n');
  git(repo, 'add', '.');
  git(repo, 'commit', '-q', '-m', 'side');
  git(repo, 'checkout', '-q', 'T6IR-123-demo');
  git(repo, 'merge', '-q', '--no-ff', '-m', 'merge', 'side');
  const r = run(repo, start, good);
  assert.equal(r.status, 3, r.stdout + r.stderr);
  assert.match(r.stdout, /^SKIP:/);
});

test('skips a pushed range', () => {
  const { repo, start } = mkRepo();
  const bare = join(root, `bare${++n}.git`);
  spawnSync('git', ['init', '-q', '--bare', bare]);
  git(repo, 'remote', 'add', 'origin', bare);
  git(repo, 'push', '-q', 'origin', 'T6IR-123-demo');
  git(repo, 'fetch', '-q', 'origin');
  const r = run(repo, start, good);
  assert.equal(r.status, 3, r.stdout + r.stderr);
  assert.match(r.stdout, /^SKIP:/);
});

test('--check writes nothing', () => {
  const { repo, start } = mkRepo();
  const head = git(repo, 'rev-parse', 'HEAD');
  const r = run(repo, start, good, ['--check']);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /OK: 3 commits, message valid/);
  assert.equal(git(repo, 'rev-parse', 'HEAD'), head);
});

test('keeps uncommitted changes', () => {
  const { repo, start } = mkRepo();
  writeFileSync(join(repo, 'a.txt'), 'changed\n');
  writeFileSync(join(repo, 'new.txt'), 'new\n');
  const before = git(repo, 'status', '--porcelain');
  const r = run(repo, start, good);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.equal(git(repo, 'status', '--porcelain'), before);
  assert.equal(readFileSync(join(repo, 'a.txt'), 'utf8'), 'changed\n');
});

test('rejects a start that is not an ancestor of HEAD', () => {
  const { repo } = mkRepo();
  git(repo, 'checkout', '-q', '-b', 'other', 'HEAD~3');
  writeFileSync(join(repo, 'o.txt'), 'o\n');
  git(repo, 'add', '.');
  git(repo, 'commit', '-q', '-m', 'other');
  const other = git(repo, 'rev-parse', 'HEAD');
  git(repo, 'checkout', '-q', 'T6IR-123-demo');
  const r = run(repo, other, good);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /is not an ancestor of HEAD/);
});

test('--ticket uses the given id instead of the branch one', () => {
  const { repo, start } = mkRepo();
  const msg = 'ABC-9 - Add\n\n- one\n';
  assert.equal(run(repo, start, msg, ['--check']).status, 2);
  assert.equal(run(repo, start, msg, ['--check', '--ticket', 'ABC-9']).status, 0);
  assert.equal(run(repo, start, good, ['--check', '--ticket', 'ABC-9']).status, 2);
});

test('--ticket none drops the ticket rule', () => {
  const { repo, start } = mkRepo();
  const r = run(repo, start, 'Add the flag\n\n- one\n', ['--check', '--ticket', 'none']);
  assert.equal(r.status, 0, r.stdout + r.stderr);
});

test('rejects a why paragraph without a blank line before the bullets', () =>
  rejects('T6IR-123 - Add\n\nWhy it matters.\n- one\n', /MSG 4: blank line needed after the why paragraph/));

test('usage errors exit 1', () => {
  const { repo, start } = mkRepo();
  for (const extra of [['--name', 'Zed'], ['--email', 'z@e.com'], ['--name'], ['--ticket'], ['--check', '--name', '--email', 'x']]) {
    const r = run(repo, start, good, extra);
    assert.equal(r.status, 1, extra.join(' '));
    assert.match(r.stderr, /usage:/);
  }
  const none = spawnSync(process.execPath, [script], { encoding: 'utf8' });
  assert.equal(none.status, 1);
  assert.match(none.stderr, /usage:/);
});

test('normalizes CRLF in the message', () => {
  const { repo, start } = mkRepo();
  const r = run(repo, start, good.replace(/\n/g, '\r\n'));
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.ok(!git(repo, 'log', '-1', '--format=%B').includes('\r'));
});

test('quotes a repo path with spaces in the UNDO line', () => {
  const { repo, start } = mkRepo();
  const spaced = join(root, `sp ace's${++n}`);
  spawnSync('mv', [repo, spaced]);
  const r = run(spaced, start, good);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  const undo = r.stdout.split('\n').find((l) => l.startsWith('UNDO: '));
  assert.ok(undo.includes("'\\''") && undo.includes('sp ace'), undo);
});

test('applies --name and --email', () => {
  const { repo, start } = mkRepo();
  const r = run(repo, start, good, ['--name', 'Zed', '--email', 'zed@example.com']);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.equal(git(repo, 'log', '-1', '--format=%an|%ae|%cn|%ce'), 'Zed|zed@example.com|Zed|zed@example.com');
});
