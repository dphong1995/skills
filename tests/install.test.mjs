import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const legacy = JSON.parse(readFileSync(join(root, 'tests/fixtures/settings-legacy.json'), 'utf8'));
const skillsFragment = JSON.parse(readFileSync(join(root, 'settings/skills.json'), 'utf8'));
const guard = skillsFragment.hooks.PreToolUse[0];
const chromeGroup = JSON.parse(readFileSync(join(root, 'settings/chrome-devtools.json'), 'utf8')).hooks.PreToolUse[0];
const autoGroup = JSON.parse(readFileSync(join(root, 'settings/auto-approve.json'), 'utf8')).hooks.PermissionRequest[0];
const chromeEntry = JSON.parse(readFileSync(join(root, 'mcp/chrome-devtools.json'), 'utf8'));
const chromeBlock = readFileSync(join(root, 'claude-md/chrome-devtools.md'), 'utf8');
const ITEMS = ['skills', 'subagent', 'vietnamese', 'compact', 'org-skills', 'chrome-devtools', 'cmux', 'hud', 'widget', 'auto-approve'];

function run(args, { home } = {}) {
  home ??= mkdtempSync(join(tmpdir(), 'skills-install-'));
  const r = spawnSync('bash', [join(root, 'install.sh'), ...args], {
    // A lock that does not exist keeps a committed release.lock from reaching the real widget install.
    env: { ...process.env, CLAUDE_HOME: home, SKILLS_INSTALL_DRY_EXTERNAL: '1', SKILLS_WIDGET_LOCK: join(home, 'no-such.lock'), SKILLS_WIDGET_DMG: '' },
    stdio: ['ignore', 'pipe', 'pipe'],
    encoding: 'utf8',
  });
  return { code: r.status, stdout: r.stdout, stderr: r.stderr, home };
}
const settings = (home) => JSON.parse(readFileSync(join(home, 'settings.json'), 'utf8'));
const claudeMd = (home) => (existsSync(join(home, 'CLAUDE.md')) ? readFileSync(join(home, 'CLAUDE.md'), 'utf8') : '');
const ls = (home) => readdirSync(home).filter((n) => n !== 'backups').sort();
const count = (s, sub) => s.split(sub).length - 1;

test('only skills', () => {
  const { code, home } = run(['--only', 'skills']);
  assert.equal(code, 0);
  for (const s of ['brainstorm-pro', 'ck-plan', 'cook', 'routing-bug-fixes-to-cook']) assert.ok(existsSync(join(home, 'skills', s)), s);
  assert.equal(readdirSync(join(home, 'agents')).filter((n) => n.endsWith('.md')).length, 19);
  const md = claudeMd(home);
  assert.ok(md.includes('<!-- skills-repo: web-pages -->'));
  assert.ok(md.includes('<!-- skills-repo: worktrees -->'));
  assert.ok(!md.includes('skills-repo: language'));
  const s = settings(home);
  assert.equal(s.env.CLAUDE_CODE_ENABLE_TODO_TOOLS, '1');
  assert.ok(!('language' in s) && !('skillOverrides' in s));
  assert.deepEqual(Object.keys(s.hooks), ['PreToolUse']);
  assert.equal(s.hooks.PreToolUse.length, 1);
  assert.equal(s.hooks.PreToolUse[0].matcher, guard.matcher);
  assert.equal(s.hooks.PreToolUse[0].hooks[0].command, guard.hooks[0].command);
  assert.deepEqual(readdirSync(join(home, 'hooks')), ['guard-commit-tree.mjs']);
  assert.ok(!existsSync(join(home, 'mods')));
});

test('only vietnamese', () => {
  const { code, home } = run(['--only', 'vietnamese']);
  assert.equal(code, 0);
  assert.ok(existsSync(join(home, 'hooks/reply-language.mjs')));
  const s = settings(home);
  assert.equal(s.language, 'vietnamese');
  assert.equal(s.hooks.Stop.length, 1);
  assert.equal(s.hooks.Stop[0].hooks[0].command, 'node ~/.claude/hooks/reply-language.mjs');
  assert.ok(claudeMd(home).includes('<!-- skills-repo: language -->'));
  assert.ok(!existsSync(join(home, 'skills')));
});

test('only subagent', () => {
  const { code, home } = run(['--only', 'subagent']);
  assert.equal(code, 0);
  assert.ok(existsSync(join(home, 'hooks/subagent-context-guard.mjs')));
  const s = settings(home);
  assert.equal(s.hooks.PostToolUse.length, 1);
  assert.deepEqual(Object.keys(s), ['hooks']);
  assert.ok(claudeMd(home).includes('<!-- skills-repo: subagent-models -->'));
  assert.ok(!existsSync(join(home, 'skills')) && !existsSync(join(home, 'mods')));
  assert.ok(!existsSync(join(home, 'hooks/reply-language.mjs')));
});

test('only compact', () => {
  const { code, home } = run(['--only', 'compact']);
  assert.equal(code, 0);
  assert.ok(existsSync(join(home, 'mods/main-context-compact')));
  assert.deepEqual(settings(home), { env: { CLAUDE_CODE_PLUGIN_DIRS: '~/.claude/mods/main-context-compact' } });
  assert.equal(claudeMd(home), '');
  assert.ok(!existsSync(join(home, 'skills')) && !existsSync(join(home, 'hooks')));
});

test('only org-skills', () => {
  const { code, home } = run(['--only', 'org-skills']);
  assert.equal(code, 0);
  assert.deepEqual(settings(home), { skillOverrides: legacy.skillOverrides });
  assert.deepEqual(ls(home).sort(), ['.skills-repo-selection', 'settings.json']);
});

test('only auto-approve', () => {
  const home = mkdtempSync(join(tmpdir(), 'skills-install-'));
  for (let i = 0; i < 2; i++) assert.equal(run(['--only', 'auto-approve'], { home }).code, 0);
  assert.ok(existsSync(join(home, 'hooks/auto-approve.mjs')));
  const s = settings(home);
  assert.deepEqual(Object.keys(s.hooks), ['PermissionRequest']);
  assert.equal(s.hooks.PermissionRequest.length, 1);
  assert.equal(s.hooks.PermissionRequest[0].matcher, 'Bash');
  assert.equal(s.hooks.PermissionRequest[0].hooks[0].command, 'node ~/.claude/hooks/auto-approve.mjs');
  assert.ok(!existsSync(join(home, 'auto-approve/on')));
});

test('all', () => {
  const { code, stdout, home } = run(['--all']);
  assert.equal(code, 0);
  for (const n of ['cmux', 'hud']) assert.match(stdout, new RegExp(`would run: .*${n}`), n);
  assert.match(stdout, /widget skipped: no release pinned/);
  assert.deepEqual(settings(home), { ...legacy, hooks: { ...legacy.hooks, PreToolUse: [guard, chromeGroup], PermissionRequest: [autoGroup] } });
});

test('rerun does not duplicate', () => {
  const home = mkdtempSync(join(tmpdir(), 'skills-install-'));
  for (let i = 0; i < 2; i++) assert.equal(run(['--only', 'skills,subagent,vietnamese'], { home }).code, 0);
  const s = settings(home);
  for (const ev of Object.keys(s.hooks)) assert.equal(s.hooks[ev].length, 1, ev);
  const md = claudeMd(home);
  for (const b of ['web-pages', 'worktrees', 'subagent-models', 'language']) assert.equal(count(md, `<!-- skills-repo: ${b} -->`), 1, b);
});

test('old install then new --only does not duplicate', () => {
  const home = mkdtempSync(join(tmpdir(), 'skills-install-'));
  writeFileSync(join(home, 'settings.json'), JSON.stringify(legacy));
  const only = 'skills,subagent,vietnamese,compact,org-skills';
  for (let i = 0; i < 2; i++) assert.equal(run(['--only', only], { home }).code, 0);
  const s = settings(home);
  for (const ev of Object.keys(legacy.hooks)) {
    assert.equal(s.hooks[ev].length, 1, ev);
  }
  const md = claudeMd(home);
  for (const b of ['web-pages', 'worktrees', 'subagent-models', 'language']) assert.equal(count(md, `<!-- skills-repo: ${b} -->`), 1, b);
});

test('selection accumulates', () => {
  const home = mkdtempSync(join(tmpdir(), 'skills-install-'));
  assert.equal(run(['--only', 'skills'], { home }).code, 0);
  assert.equal(run(['--only', 'hud'], { home }).code, 0);
  assert.equal(readFileSync(join(home, '.skills-repo-selection'), 'utf8'), 'skills\nhud\n');
  const r = run(['--update'], { home });
  assert.equal(r.code, 0);
  assert.match(r.stdout, /would run: .*hud/);
  assert.match(r.stdout, /skill  brainstorm-pro/);
  assert.ok(!/would run: .*cmux/.test(r.stdout));
  assert.equal(readFileSync(join(home, '.skills-repo-selection'), 'utf8'), 'skills\nhud\n');
});

test('unknown item installs nothing', () => {
  const { code, stderr, home } = run(['--only', 'skills,nope']);
  assert.equal(code, 2);
  assert.match(stderr, /nope/);
  assert.deepEqual(readdirSync(home), []);
});

test('no flags without a TTY exits 2', () => {
  const { code, home } = run([]);
  assert.equal(code, 2);
  assert.deepEqual(readdirSync(home), []);
});

test('--update without selection and no TTY exits 2', () => {
  assert.equal(run(['--update']).code, 2);
});

test('selection of only unknown names counts as none', () => {
  const home = mkdtempSync(join(tmpdir(), 'skills-install-'));
  spawnSync('bash', ['-c', `printf 'bogus\\n' > "${home}/.skills-repo-selection"`]);
  const r = run(['--update'], { home });
  assert.equal(r.code, 2);
  assert.ok(!existsSync(join(home, 'skills')));
});

test('two flags exit 2', () => {
  const { code, home } = run(['--all', '--only', 'skills']);
  assert.equal(code, 2);
  assert.deepEqual(readdirSync(home), []);
});

test('list', () => {
  const { code, stdout, home } = run(['--list']);
  assert.equal(code, 0);
  const names = stdout.trim().split('\n').map((l) => l.split(/\s+/)[0]);
  assert.deepEqual(names, ITEMS);
  assert.deepEqual(readdirSync(home), []);
});

// ---- chrome-devtools: MCP entry through a fake `claude`, rule block ----
// PATH holds only these and the fake, so no test can reach the real CLI.
const CHROME_TOOLS = ['awk', 'basename', 'bash', 'cat', 'cp', 'date', 'dirname', 'grep', 'mkdir', 'mktemp', 'mv', 'rm', 'tr'];
const marked = `<!-- skills-repo: chrome-devtools -->\n${chromeBlock}<!-- /skills-repo: chrome-devtools -->\n`;

function chromeEnv({ entry, fake = true, fail = '' } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'skills-chrome-'));
  const bin = join(dir, 'bin');
  const user = join(dir, 'home');
  const home = join(user, '.claude');
  mkdirSync(bin);
  mkdirSync(home, { recursive: true });
  for (const t of CHROME_TOOLS) symlinkSync([...SYSTEM_PATH.map((d) => join(d, t))].find((p) => existsSync(p)), join(bin, t));
  symlinkSync(process.execPath, join(bin, 'node'));
  const log = join(dir, 'calls.log');
  if (fake) {
    // One line per argument, `--` between calls. TEST_FAIL is a shell pattern over all arguments.
    writeFileSync(join(bin, 'claude'), `#!/bin/bash\nprintf '%s\\n' "$@" -- >> "${log}"\ncase "$*" in ${fail || "''"}) exit 1 ;; esac\n`);
    chmodSync(join(bin, 'claude'), 0o755);
  }
  const config = join(user, '.claude.json');
  if (entry) writeFileSync(config, JSON.stringify({ mcpServers: { 'chrome-devtools': entry } }));
  const calls = () => (existsSync(log) ? readFileSync(log, 'utf8').split('--\n').filter(Boolean).map((c) => c.slice(0, -1).split('\n')) : []);
  const install = (extra = {}) => {
    const r = spawnSync('/bin/bash', [join(root, 'install.sh'), '--only', 'chrome-devtools'], {
      env: { PATH: bin, HOME: user, ...extra }, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'],
    });
    return { code: r.status, stdout: r.stdout, stderr: r.stderr };
  };
  return { home, config, calls, install };
}
// The json argument of add-json is multi-line: everything after the name.
const added = (call) => {
  assert.deepEqual(call.slice(0, 5), ['mcp', 'add-json', '-s', 'user', 'chrome-devtools']);
  return JSON.parse(call.slice(5).join('\n'));
};
const REMOVE = ['mcp', 'remove', '-s', 'user', 'chrome-devtools'];
const backupFile = (home, name) => {
  const dir = join(home, 'backups');
  const hit = existsSync(dir) && readdirSync(dir).map((d) => join(dir, d, name)).find((p) => existsSync(p));
  return hit ? readFileSync(hit, 'utf8') : null;
};

test('only chrome-devtools', () => {
  const env = chromeEnv();
  const r = env.install();
  assert.equal(r.code, 0, r.stderr);
  assert.deepEqual(ls(env.home), ['.skills-repo-selection', 'CLAUDE.md', 'hooks', 'settings.json']);
  assert.deepEqual(readdirSync(join(env.home, 'hooks')), ['chrome-no-focus.mjs']);
  assert.deepEqual(settings(env.home), { hooks: { PreToolUse: [chromeGroup] } });
  assert.equal(claudeMd(env.home), marked);
  assert.match(r.stdout, /chrome:\/\/inspect\/#remote-debugging/);
  assert.ok(!/warning/.test(r.stderr), r.stderr);
});

test('chrome-devtools: no entry adds it once', () => {
  const env = chromeEnv();
  assert.equal(env.install().code, 0);
  assert.equal(env.calls().length, 1);
  assert.deepEqual(added(env.calls()[0]), chromeEntry);
  assert.ok(!existsSync(env.config), 'the installer never writes .claude.json itself');
});

test('chrome-devtools: an equal entry is left alone, a second run duplicates nothing', () => {
  const env = chromeEnv({ entry: chromeEntry });
  const before = readFileSync(env.config, 'utf8');
  for (let i = 0; i < 2; i++) assert.equal(env.install().code, 0);
  assert.deepEqual(env.calls(), []);
  assert.equal(readFileSync(env.config, 'utf8'), before);
  assert.equal(claudeMd(env.home), marked);
  assert.equal(settings(env.home).hooks.PreToolUse.length, 1);
});

test('chrome-devtools: a different entry is backed up, then replaced', () => {
  const old = { type: 'stdio', command: 'npx', args: ['chrome-devtools-mcp@1'], env: {} };
  const env = chromeEnv({ entry: old });
  const r = env.install();
  assert.equal(r.code, 0, r.stderr);
  assert.deepEqual(env.calls()[0], REMOVE);
  assert.equal(env.calls().length, 2);
  assert.deepEqual(added(env.calls()[1]), chromeEntry);
  assert.deepEqual(JSON.parse(backupFile(env.home, 'chrome-devtools-mcp.json')), old);
});

test('chrome-devtools: a failed replace puts the old entry back', () => {
  const old = { type: 'stdio', command: 'old-server', args: [], env: {} };
  const env = chromeEnv({ entry: old, fail: '*autoConnect*' });
  const r = env.install();
  assert.equal(r.code, 0, r.stderr);
  assert.equal(env.calls().length, 3);
  assert.deepEqual(added(env.calls()[2]), old);
  assert.match(r.stdout, /Skipped:\n\s+chrome-devtools: .*add-json/);
  assert.ok(existsSync(join(env.home, 'hooks/chrome-no-focus.mjs')));
});

test('chrome-devtools: a failing add does not abort the run', () => {
  const env = chromeEnv({ fail: '*' });
  const r = env.install();
  assert.equal(r.code, 0, r.stderr);
  assert.match(r.stdout, /Skipped:\n\s+chrome-devtools: .*add-json/);
  assert.match(r.stdout, /Installed into/);
});

test('chrome-devtools: without claude the rest is installed and the command is listed', () => {
  const env = chromeEnv({ fake: false });
  const r = env.install();
  assert.equal(r.code, 0, r.stderr);
  assert.match(r.stdout, /Skipped:\n\s+chrome-devtools: .*claude mcp add-json -s user chrome-devtools '\{.*--autoConnect.*\}'/);
  assert.ok(existsSync(join(env.home, 'hooks/chrome-no-focus.mjs')));
  assert.equal(claudeMd(env.home), marked);
});

test('chrome-devtools: an unreadable .claude.json is not touched', () => {
  const env = chromeEnv();
  writeFileSync(env.config, '{ broken');
  const r = env.install();
  assert.equal(r.code, 0, r.stderr);
  assert.deepEqual(env.calls(), []);
  assert.match(r.stdout, /Skipped:\n\s+chrome-devtools: cannot read/);
});

test('chrome-devtools: dry run calls nothing', () => {
  const env = chromeEnv();
  const r = env.install({ SKILLS_INSTALL_DRY_EXTERNAL: '1' });
  assert.equal(r.code, 0, r.stderr);
  assert.match(r.stdout, /would run: claude mcp add-json -s user chrome-devtools/);
  assert.deepEqual(env.calls(), []);
});

test('chrome-devtools: another CLAUDE_HOME warns that claude mcp ignores it', () => {
  const env = chromeEnv();
  const r = env.install({ CLAUDE_HOME: join(env.home, 'other') });
  assert.equal(r.code, 0, r.stderr);
  assert.match(r.stderr, /warning: .*not to CLAUDE_HOME/);
});

test('chrome-devtools: an equal unmarked rule section is replaced by the block', () => {
  for (const [before, rest] of [
    [`# Mine\n\n${chromeBlock}\n## Next\n- kept\n`, '# Mine\n\n## Next\n- kept\n'],
    [`# Mine\n\n${chromeBlock}`, '# Mine\n'],
  ]) {
    const env = chromeEnv({ entry: chromeEntry });
    writeFileSync(join(env.home, 'CLAUDE.md'), before);
    for (let i = 0; i < 2; i++) assert.equal(env.install().code, 0);
    assert.equal(claudeMd(env.home), `${rest}\n${marked}`);
    assert.equal(backupFile(env.home, 'CLAUDE.md'), before);
  }
});

test('chrome-devtools: an unmarked rule section with other text stays, with a warning', () => {
  const env = chromeEnv({ entry: chromeEntry });
  const before = `${chromeBlock}- my own extra line\n`;
  writeFileSync(join(env.home, 'CLAUDE.md'), before);
  const r = env.install();
  assert.equal(r.code, 0, r.stderr);
  assert.match(r.stderr, /warning: .*## Chrome DevTools MCP/);
  assert.equal(claudeMd(env.home), `${before}\n${marked}`);
});

// ---- widget: pinned, verified release dmg ----
const SYSTEM_PATH = ['/usr/bin', '/bin', '/usr/sbin', '/sbin'];
const WIDGET_TOOLS = ['awk', 'basename', 'cat', 'codesign', 'cp', 'cut', 'date', 'dirname', 'ditto', 'env', 'grep', 'hdiutil', 'head', 'ln', 'ls', 'mkdir', 'mktemp', 'mv', 'plutil', 'readlink', 'rm', 'sed', 'shasum', 'sleep', 'sort', 'tail', 'touch', 'tr', 'uname'];
const mac = process.platform === 'darwin' ? test : test.skip;

function makeDmg(dir, name, { bundleId = 'local.claude-sessions', version = '2.0.0-rc.1', sign = true } = {}) {
  const src = join(dir, `src-${name}`);
  const app = join(src, 'ClaudeSessions.app');
  mkdirSync(join(app, 'Contents/MacOS'), { recursive: true });
  writeFileSync(join(app, 'Contents/Info.plist'), `<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>${bundleId}</string>
<key>CFBundleExecutable</key><string>ClaudeSessions</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
</dict></plist>
`);
  writeFileSync(join(app, 'Contents/MacOS/ClaudeSessions'), '#!/bin/sh\nexit 0\n');
  chmodSync(join(app, 'Contents/MacOS/ClaudeSessions'), 0o755);
  if (sign) assert.equal(spawnSync('codesign', ['--force', '-s', '-', app]).status, 0);
  const dmg = join(dir, `${name}.dmg`);
  assert.equal(spawnSync('hdiutil', ['create', '-quiet', '-volname', 'ClaudeSessions', '-srcfolder', src, '-format', 'UDZO', dmg]).status, 0);
  return { dmg, sha: createHash('sha256').update(readFileSync(dmg)).digest('hex') };
}

function widgetEnv(dmgs) {
  const dir = mkdtempSync(join(tmpdir(), 'skills-widget-'));
  const bin = join(dir, 'bin');
  mkdirSync(bin);
  for (const t of WIDGET_TOOLS) {
    const found = SYSTEM_PATH.map((d) => join(d, t)).find((p) => existsSync(p));
    assert.ok(found, t);
    symlinkSync(found, join(bin, t));
  }
  const stub = (name, body) => {
    writeFileSync(join(bin, name), `#!/bin/bash\necho "${name} $*" >> "${dir}/calls.log"\n${body}\n`);
    chmodSync(join(bin, name), 0o755);
  };
  stub('curl', 'out=""; while [ $# -gt 0 ]; do if [ "$1" = "-o" ]; then out="$2"; fi; shift; done\n[ -z "$TEST_CURL_FAIL" ] || exit 22\ncp "$TEST_DMG" "$out"');
  stub('open', 'exit 0');
  // The widget counts as running while <dir>/running exists; quitting it (osascript) removes the file.
  stub('osascript', `rm -f "${dir}/running"`);
  stub('pgrep', `[ -e "${dir}/running" ]`);
  stub('pkill', 'exit 0');
  assert.ok(!existsSync(join(bin, 'swift')) && !existsSync(join(bin, 'cargo')));
  const home = join(dir, 'home');
  mkdirSync(join(home, 'Applications'), { recursive: true });
  return { dir, bin, home, stub, claude: join(dir, 'claude'), calls: () => (existsSync(join(dir, 'calls.log')) ? readFileSync(join(dir, 'calls.log'), 'utf8') : '') };
}

function runWidget(env, { sha, tag = 'widget-v2.0.0-rc.1', dmg, curlFail = false, local = false, extra = {} }) {
  const lock = join(env.dir, 'release.lock');
  writeFileSync(lock, `tag=${tag}\nsha256=${sha}\n`);
  const e = {
    PATH: env.bin, HOME: env.home, CLAUDE_HOME: env.claude, SKILLS_WIDGET_LOCK: lock, TEST_DMG: dmg, ...extra,
  };
  if (curlFail) e.TEST_CURL_FAIL = '1';
  if (local) e.SKILLS_WIDGET_DMG = dmg;
  const r = spawnSync('/bin/bash', [join(root, 'install.sh'), '--only', 'widget'], { env: e, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
  return { code: r.status, out: r.stdout + r.stderr };
}

const installedApp = (env) => join(env.home, 'Applications/ClaudeSessions.app');
const markExisting = (env, version = '1.0.0') => {
  const app = installedApp(env);
  mkdirSync(join(app, 'Contents'), { recursive: true });
  writeFileSync(join(app, 'Contents/Info.plist'), `<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>local.claude-sessions</string><key>CFBundleShortVersionString</key><string>${version}</string></dict></plist>
`);
  writeFileSync(join(app, 'OLD'), 'old');
};

mac('widget installs from pinned release dmg', () => {
  const env = widgetEnv();
  const good = makeDmg(env.dir, 'good');
  const r = runWidget(env, { sha: good.sha, dmg: good.dmg });
  assert.equal(r.code, 0, r.out);
  assert.ok(existsSync(join(installedApp(env), 'Contents/MacOS/ClaudeSessions')), r.out);
  assert.equal(env.calls().split('\n').filter((l) => l.startsWith('open ')).length, 1);
  assert.match(env.calls(), /curl .*https:\/\/github\.com\/dphong1995\/skills\/releases\/download\/widget-v2\.0\.0-rc\.1\/ClaudeSessions\.dmg/);
  assert.ok(!existsSync(join(env.home, 'Applications/.ClaudeSessions.app.new')));
});

mac('widget: every verification failure leaves the app and still finishes the run', () => {
  const env = widgetEnv();
  const good = makeDmg(env.dir, 'good');
  const unsigned = makeDmg(env.dir, 'unsigned', { sign: false });
  const wrongId = makeDmg(env.dir, 'wrongid', { bundleId: 'evil.app' });
  const cases = [
    ['checksum mismatch', { sha: '0'.repeat(64), dmg: good.dmg }, /checksum/],
    ['curl failing', { sha: good.sha, dmg: good.dmg, curlFail: true }, /download/],
    ['unsigned app', { sha: unsigned.sha, dmg: unsigned.dmg }, /signature/],
    ['wrong bundle id', { sha: wrongId.sha, dmg: wrongId.dmg }, /bundle id/],
  ];
  for (const [name, opts, cause] of cases) {
    markExisting(env);
    const r = runWidget(env, opts);
    assert.equal(r.code, 0, `${name}: ${r.out}`);
    assert.match(r.out, new RegExp(`Skipped:\\n\\s+widget: .*${cause.source}`), name);
    assert.ok(existsSync(join(installedApp(env), 'OLD')), `${name}: existing app untouched`);
    assert.ok(!env.calls().split('\n').some((l) => l.startsWith('open ')), name);
    assert.match(r.out, /Installed into/, `${name}: run finished`);
    assert.equal(readFileSync(join(env.claude, '.skills-repo-selection'), 'utf8'), 'widget\n', name);
  }
});

mac('widget: same version installed does nothing', () => {
  const env = widgetEnv();
  const good = makeDmg(env.dir, 'good');
  markExisting(env, '2.0.0-rc.1');
  const r = runWidget(env, { sha: good.sha, dmg: good.dmg });
  assert.equal(r.code, 0, r.out);
  assert.match(r.out, /widget already 2\.0\.0-rc\.1/);
  assert.ok(existsSync(join(installedApp(env), 'OLD')));
  assert.ok(!/^(open|osascript|pkill) /m.test(env.calls()));
});

mac('widget: local dmg of the installed version says the local dmg is installed', () => {
  const env = widgetEnv();
  const good = makeDmg(env.dir, 'good');
  markExisting(env, '2.0.0-rc.1');
  const r = runWidget(env, { sha: good.sha, dmg: good.dmg, local: true });
  assert.equal(r.code, 0, r.out);
  assert.match(r.out, /The widget in the local dmg is already installed/);
  assert.ok(!/pinned widget release is already installed/.test(r.out), r.out);
});

mac('widget off macOS is skipped: needs macOS', () => {
  const env = widgetEnv();
  const good = makeDmg(env.dir, 'good');
  rmSync(join(env.bin, 'uname'));
  env.stub('uname', 'echo Linux');
  const r = runWidget(env, { sha: good.sha, dmg: good.dmg });
  assert.equal(r.code, 0, r.out);
  assert.match(r.out, /widget skipped: needs macOS/);
  assert.match(r.out, /Skipped:\n\s+widget: needs macOS/);
  assert.ok(!/no release pinned/.test(r.out), r.out);
  assert.ok(!existsSync(installedApp(env)));
});

mac('widget: lock version already installed skips the download', () => {
  const env = widgetEnv();
  const good = makeDmg(env.dir, 'good');
  markExisting(env, '2.0.0-rc.1');
  const r = runWidget(env, { sha: good.sha, dmg: good.dmg });
  assert.equal(r.code, 0, r.out);
  assert.ok(!/^(curl|hdiutil) /m.test(env.calls()));
  assert.match(r.out, /already installed/);
});

mac('widget: dry run with a lock present does no download, quit or copy', () => {
  const env = widgetEnv();
  const good = makeDmg(env.dir, 'good');
  markExisting(env);
  writeFileSync(join(env.dir, 'running'), '');
  const r = runWidget(env, { sha: good.sha, dmg: good.dmg, extra: { SKILLS_INSTALL_DRY_EXTERNAL: '1' } });
  assert.equal(r.code, 0, r.out);
  assert.match(r.out, /would install pinned widget-v2\.0\.0-rc\.1/);
  assert.match(r.out, /Dry run: nothing was downloaded, built, quit or reopened/);
  assert.ok(!/verified the pinned widget release/.test(r.out), r.out);
  assert.equal(env.calls(), '');
  assert.ok(existsSync(join(env.dir, 'running')));
  assert.ok(existsSync(join(installedApp(env), 'OLD')));
});

mac('widget: a running old app is quit, then the new one is opened', () => {
  const env = widgetEnv();
  const good = makeDmg(env.dir, 'good');
  markExisting(env);
  writeFileSync(join(env.dir, 'running'), '');
  const r = runWidget(env, { sha: good.sha, dmg: good.dmg });
  assert.equal(r.code, 0, r.out);
  const calls = env.calls().split('\n');
  const quit = calls.findIndex((l) => l.startsWith('osascript '));
  const open = calls.findIndex((l) => l.startsWith('open '));
  assert.ok(quit >= 0 && open > quit, env.calls());
  assert.ok(!existsSync(join(installedApp(env), 'OLD')));
  assert.ok(existsSync(join(installedApp(env), 'Contents/MacOS/ClaudeSessions')));
});

mac('widget: a failed swap restores the old app and reopens it', () => {
  const env = widgetEnv();
  const good = makeDmg(env.dir, 'good');
  markExisting(env);
  writeFileSync(join(env.dir, 'running'), '');
  rmSync(join(env.bin, 'mv'));
  env.stub('mv', 'case "$1" in *.ClaudeSessions.app.new) exit 1 ;; esac\nexec /bin/mv "$@"');
  const r = runWidget(env, { sha: good.sha, dmg: good.dmg });
  assert.equal(r.code, 0, r.out);
  assert.match(r.out, /Skipped:\n\s+widget: cannot move the new app into place/);
  assert.ok(existsSync(join(installedApp(env), 'OLD')));
  assert.ok(!existsSync(join(env.home, 'Applications/.ClaudeSessions.app.old')));
  const calls = env.calls().split('\n');
  assert.ok(calls.findIndex((l) => l.startsWith('open ')) > calls.findIndex((l) => l.startsWith('osascript ')));
  assert.equal(calls.filter((l) => l.startsWith('open ')).length, 1);
});

mac('widget: SKILLS_WIDGET_DMG skips download and checksum', () => {
  const env = widgetEnv();
  const good = makeDmg(env.dir, 'good');
  const r = runWidget(env, { sha: '0'.repeat(64), dmg: good.dmg, local: true });
  assert.equal(r.code, 0, r.out);
  assert.match(r.out, /skipping download and checksum/);
  assert.ok(!/^curl /m.test(env.calls()));
  assert.ok(existsSync(join(installedApp(env), 'Contents/MacOS/ClaudeSessions')));
  assert.ok(!/verified the pinned widget release/.test(r.out), r.out);
  assert.match(r.out, /installed the widget from the local dmg/);
});

test('widget without a lock is skipped: no release pinned', () => {
  const home = mkdtempSync(join(tmpdir(), 'skills-install-'));
  for (const dry of [{}, { SKILLS_INSTALL_DRY_EXTERNAL: '1' }]) {
    const r = spawnSync('bash', [join(root, 'install.sh'), '--only', 'widget'], {
      env: { ...process.env, CLAUDE_HOME: home, HOME: home, ...dry, SKILLS_WIDGET_LOCK: join(home, 'no-such.lock'), SKILLS_WIDGET_DMG: '' },
      encoding: 'utf8',
    });
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, /widget skipped: no release pinned/);
    assert.match(r.stdout, /widget: no release pinned/);
    assert.ok(!/swift|build\.sh/.test(r.stdout), r.stdout);
  }
});
