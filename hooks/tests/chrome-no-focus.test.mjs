import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '../..');
const hook = join(root, 'hooks/chrome-no-focus.mjs');

function run(input) {
  const r = spawnSync(process.execPath, [hook], { input: typeof input === 'string' ? input : JSON.stringify(input), encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stderr, '');
  return r.stdout === '' ? null : JSON.parse(r.stdout).hookSpecificOutput;
}
const call = (tool, tool_input) => run({ tool_name: `mcp__chrome-devtools__${tool}`, tool_input });
const updated = (input) => ({ hookEventName: 'PreToolUse', updatedInput: input });

test('new_page is opened in the background, other arguments kept', () => {
  const url = 'https://example.test/';
  assert.deepEqual(call('new_page', { url }), updated({ url, background: true }));
  assert.deepEqual(call('new_page', { url, background: false }), updated({ url, background: true }));
  assert.equal(call('new_page', { url, background: true }), null);
});

test('select_page never brings the tab to the front', () => {
  assert.deepEqual(call('select_page', { pageId: 2, bringToFront: true }), updated({ pageId: 2, bringToFront: false }));
  assert.equal(call('select_page', { pageId: 2, bringToFront: false }), null);
  assert.equal(call('select_page', { pageId: 2 }), null);
});

test('other tools are left alone', () => {
  assert.equal(call('click', { uid: '1', bringToFront: true }), null);
});

test('malformed input is ignored', () => {
  for (const input of ['', 'not json', '{"tool_name":', '{}']) assert.equal(run(input), null, input);
});

test('the settings matcher covers exactly the two tools the hook rewrites', () => {
  const [group] = JSON.parse(readFileSync(join(root, 'settings/chrome-devtools.json'), 'utf8')).hooks.PreToolUse;
  assert.deepEqual(group.matcher.split('|'), ['mcp__chrome-devtools__new_page', 'mcp__chrome-devtools__select_page']);
});
