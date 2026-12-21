import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const hook = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'guard-commit-tree.mjs');
const REASON = 'Squash with node ~/.claude/skills/cook/scripts/squash.mjs <repo> <start> <msg-file> (cook workflow-steps.md § Step 6 item 6); raw git commit-tree is blocked.';

const run = (input) => spawnSync('node', [hook], { input, encoding: 'utf8' });
const bash = (command) => run(JSON.stringify({ tool_name: 'Bash', tool_input: { command } }));

const denied = [
  'git commit-tree HEAD^{tree} -p abc -m x',
  "git -C '/a b/repo' commit-tree 'HEAD^{tree}' -p abc -F /tmp/m",
  'cd /r && new=$(git -c user.name=x commit-tree HEAD^{tree} -p abc -m x) && git update-ref HEAD "$new"',
  'git --no-pager commit-tree HEAD^{tree} -m x',
  '(git commit-tree x)',
  'env git commit-tree x',
  '/usr/bin/git commit-tree x',
  'if true; then git commit-tree x; fi',
  'git --config-env=a=B commit-tree x',
  'git --config-env a=B commit-tree x',
];
for (const command of denied) {
  test('denies ' + command, () => {
    const r = bash(command);
    assert.equal(r.status, 0);
    const out = JSON.parse(r.stdout).hookSpecificOutput;
    assert.equal(out.hookEventName, 'PreToolUse');
    assert.equal(out.permissionDecision, 'deny');
    assert.equal(out.permissionDecisionReason, REASON);
  });
}

const allowed = [
  'grep -n commit-tree file',
  'rg "git commit-tree" skills',
  'node ~/.claude/skills/cook/scripts/squash.mjs /r abc /tmp/m',
  'git commit -m "mention commit-tree"',
  'git log',
  "git commit -F - <<'EOF'\nBlock raw `git commit-tree` with a hook\nEOF",
  "git commit -m 'Note; git commit-tree is blocked'",
];
for (const command of allowed) {
  test('allows ' + command, () => {
    const r = bash(command);
    assert.equal(r.status, 0);
    assert.equal(r.stdout, '');
  });
}

test('ignores non-Bash tools', () => {
  const r = run(JSON.stringify({ tool_name: 'Edit', tool_input: { command: 'git commit-tree x' } }));
  assert.equal(r.status, 0);
  assert.equal(r.stdout, '');
});

test('malformed JSON exits 0 silently', () => {
  const r = run('not json');
  assert.equal(r.status, 0);
  assert.equal(r.stdout, '');
});
