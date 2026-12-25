#!/usr/bin/env node
// PermissionRequest hook (Bash): approves the prompts of bypassPermissions sessions while
// ~/.claude/auto-approve/on exists, unless an rm in the command has a target that is not plainly safe.
// Also answers the same request in the cmux Feed, so cmux's own hook does not keep Claude waiting.
// Anything else, errors included: no output, exit 0, and Claude Code asks as usual.
import { existsSync, lstatSync, readFileSync, realpathSync, renameSync, writeFileSync } from 'node:fs';
import { createConnection } from 'node:net';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ALLOW = { hookSpecificOutput: { hookEventName: 'PermissionRequest', decision: { behavior: 'allow' } } };
const FEED_MS = 2000;
const POLL_MS = 100;
// A Feed item older than this when the hook starts belongs to an earlier prompt.
const STALE_MS = 10_000;
// Matched without case, as the default macOS filesystem finds `RM` too. A split spelling (`r''m`) is out of scope.
const RM = /(?<![\w-])(?:rm|rmdir)(?![\w-])/gi;
// They add arguments to an rm, or run it on text that is not in this command, so no rm beside them can be checked.
// fd is refused in any form: telling which of its options run a command means parsing them (-Hx, -uX, …).
const WRAPPERS = /(?<![\w.-])(?:xargs|gxargs|parallel|gparallel|watch|fd|fdfind|eval|ssh)(?![\w./-])/i;
// `env -S` splits one string into a command. Any later option word that looks like it counts.
const ENV = /(?<![\w.-])g?env(?![\w./-])/i;
const SPLIT_OPTION = /(?<![^\s'"])(?:-[A-Za-z0-9]*S|--s)/;
// HOME as a bare word (`HOME=`, `HOME+=`, `read HOME`, `unset HOME`, `for HOME in`), not `$HOME` or `${HOME…}`.
const HOME_WORD = /(?<![\w$])(?<!\$\{[#!]?)HOME(?!\w)/;

const segments = (path) => path.split('/').filter((s) => s && s !== '.');

// Whether a glob in the last part can name `.git`. A bare `*` cannot: it skips dotfiles.
function reachesGit(glob) {
  if (!/[*?]/.test(glob) || /^\*+$/.test(glob)) return false;
  const re = glob.replace(/[.+^$()|[\]\\]/g, '\\$&').replaceAll('*', '.*').replaceAll('?', '.');
  return new RegExp(`^${re}$`, 'i').test('.git');
}

function safeTarget(target, home) {
  const path = target.startsWith('~/') ? home + target.slice(1) : target;
  if (!path.startsWith('/') || /[{}]/.test(path)) return false;
  const seg = segments(path);
  if (seg.includes('..') || seg.slice(0, -1).some((s) => /[*?]/.test(s))) return false;
  // A glob in the last part removes entries of its directory, so the directory is what has to be deep enough.
  const dir = /[*?]/.test(seg.at(-1) ?? '') ? seg.slice(0, -1) : seg;
  // Names are compared without case: the default macOS filesystem ignores it.
  if (dir.at(-1)?.toLowerCase() === '.git') return false;
  const full = `/${dir.join('/')}/`;
  for (const tmp of ['/private/tmp/', '/tmp/']) if (full.startsWith(tmp)) return full !== tmp;
  const base = segments(home);
  if (!full.startsWith(`/${base.join('/')}/`)) return false;
  if (seg.some((s) => s.toLowerCase() === '.git') || reachesGit(seg.at(-1))) return false;
  const below = dir.slice(base.length);
  return below.length >= 2 && !below[0].startsWith('.') && below[0].toLowerCase() !== 'library';
}

// The quote open at `end` ('' for none), or null where this scan cannot tell: after a heredoc, a comment, `$'…'`, or a
// substitution or `${…}` with quotes of its own inside double quotes.
function quoteAt(command, end) {
  const plain = /\$\([^()'"`]*\)|\$\{[^{}()'"`\\]*\}|`[^`'"]*`/y;
  let quote = '';
  for (let i = 0; i < end; i++) {
    const c = command[i];
    if (quote === "'") {
      if (c === "'") quote = '';
    } else if (c === '\\') i++;
    else if (c === '"') quote = quote ? '' : '"';
    else if (quote) {
      plain.lastIndex = i;
      if (plain.test(command)) i = plain.lastIndex - 1;
      else if (c === '`' || command.startsWith('$(', i) || command.startsWith('${', i)) return null;
    } else if (c === "'") {
      if (command[i - 1] === '$') return null;
      quote = c;
    } else if (command.startsWith('<<', i) || (c === '#' && /^[\s;&|()]?$/.test(command[i - 1] ?? ''))) return null;
  }
  return quote;
}

// True when the quote at `at` closes the string the rm sits in (bash -c '…'), not opens an argument; null when unknown.
function closesString(command, at, rmAt) {
  if (!/^(?:[\s;&|)]|$)/.test(command.slice(at + 1))) return false;
  const quote = quoteAt(command, rmAt);
  return quote === null ? null : quote === command[at];
}

// Reads the arguments of the rm at `rmAt` with a whitelist: whatever it cannot read refuses.
function safeArguments(command, rmAt, start, home, homeSet) {
  let i = start;
  let targets = 0;
  let options = true;
  const take = (re) => {
    re.lastIndex = i;
    const m = re.exec(command);
    if (m) i = re.lastIndex;
    return m;
  };
  for (;;) {
    take(/[ \t]+/y);
    // Before the terminator test: `&>/dev/null` does not end the command.
    if (take(/(?:\d|&)?>{1,2}(?:[ \t]*\/dev\/null|&\d)(?=[\s;&|)'"]|$)/y)) continue;
    const c = command[i];
    if (c === undefined || ';&|\n)'.includes(c)) break;
    if (c === '"' || c === "'") {
      const closes = closesString(command, i, rmAt);
      if (closes === null) return false;
      if (closes) break;
    }
    let target;
    const quoted = take(/(['"])([^'"$`\\\n]+)\1(?=[\s;&|)]|$)/y);
    if (quoted) target = quoted[2];
    else {
      const bare = take(/[\w./~@%+=:,*?-]+/y);
      if (!bare) return false;
      target = bare[0];
      const next = command[i];
      const ends = next === undefined || /[\s;&|)]/.test(next) || ((next === '"' || next === "'") && closesString(command, i, rmAt));
      if (!ends) return false;
    }
    if (options && target.startsWith('-')) {
      options = target !== '--';
      continue;
    }
    // With HOME changed in the command, `~` may not be the home that is checked here.
    if ((homeSet && target.startsWith('~/')) || !safeTarget(target, home)) return false;
    targets++;
  }
  return targets > 0;
}

export function decide(command, home) {
  const rms = [...command.matchAll(RM)];
  if (!rms.length) return true;
  if (WRAPPERS.test(command)) return false;
  const env = ENV.exec(command);
  if (env && SPLIT_OPTION.test(command.slice(env.index + env[0].length))) return false;
  const homeSet = HOME_WORD.test(command);
  return rms.every((m) => safeArguments(command, m.index, m.index + m[0].length, home, homeSet));
}

function record(dir, input) {
  const command = Array.from(input.tool_input.command.replace(/\s+/g, ' ').trim()).slice(0, 120).join('');
  const entry = {
    at: new Date().toISOString(),
    command,
    session_id: input.session_id,
    cwd: input.cwd,
    agent: input.agent_type ?? null,
  };
  const tmp = join(dir, `last.json.${process.pid}.tmp`);
  writeFileSync(tmp, JSON.stringify(entry) + '\n', { mode: 0o600 });
  renameSync(tmp, join(dir, 'last.json'));
}

function socketPath(home) {
  const path = process.env.CMUX_SOCKET_PATH
    || readFileSync(join(home, 'Library/Application Support/cmux/last-socket-path'), 'utf8').split('\n')[0].trim();
  // lstat: only a socket of this user, never a symlink to one.
  const stat = lstatSync(path);
  return stat.isSocket() && stat.uid === process.getuid() ? path : null;
}

// One connection per request: one JSON line out, one JSON line back.
function request(path, method, params, deadline) {
  return new Promise((resolve, reject) => {
    const socket = createConnection(path);
    let reply = '';
    const finish = (settle, value) => {
      clearTimeout(timer);
      socket.destroy();
      settle(value);
    };
    const timer = setTimeout(() => finish(reject, new Error('timeout')), Math.max(0, deadline - Date.now()));
    socket.setEncoding('utf8');
    socket.on('error', (e) => finish(reject, e));
    socket.on('close', () => finish(reject, new Error('closed')));
    socket.on('data', (data) => {
      reply += data;
      const end = reply.indexOf('\n');
      if (end < 0) return;
      try {
        finish(resolve, JSON.parse(reply.slice(0, end)));
      } catch (e) {
        finish(reject, e);
      }
    });
    socket.write(JSON.stringify({ id: String(process.pid), method, params }) + '\n');
  });
}

function matches(item, input) {
  if (item.kind !== 'permissionRequest' || item.source !== 'claude' || item.tool_name !== 'Bash') return false;
  if ((item.status ?? 'pending') !== 'pending') return false;
  const parts = String(item.workstream_id).split(':');
  if (parts.length !== 3 || Buffer.from(parts[2], 'base64').toString('utf8') !== input.session_id) return false;
  const toolInput = typeof item.tool_input === 'string' ? JSON.parse(item.tool_input) : item.tool_input;
  return toolInput?.command === input.tool_input.command;
}

// The request can reach the Feed a moment after this hook starts, so poll for it.
async function answerFeed(home, input, started) {
  const deadline = Date.now() + FEED_MS;
  const path = socketPath(home);
  if (!path) return;
  while (Date.now() < deadline) {
    const list = await request(path, 'feed.list', { pending_only: true }, deadline);
    const found = (list.result?.items ?? []).filter((item) => {
      try {
        // An unreadable `created_at` parses to NaN, which is never too old.
        return matches(item, input) && !(Date.parse(item.created_at) < started - STALE_MS);
      } catch {
        return false;
      }
    });
    let answered = false;
    for (const item of found) {
      try {
        const reply = await request(path, 'feed.permission.reply', { request_id: item.request_id, mode: 'once' }, deadline);
        answered ||= reply.ok === true;
      } catch {}
    }
    if (answered) return;
    await new Promise((resolve) => setTimeout(resolve, POLL_MS));
  }
}

async function main() {
  const started = Date.now();
  const home = homedir();
  const dir = join(home, '.claude/auto-approve');
  let raw = '';
  for await (const chunk of process.stdin.setEncoding('utf8')) raw += chunk;
  const input = JSON.parse(raw);
  const command = input.tool_input?.command;
  if (!existsSync(join(dir, 'on')) || input.tool_name !== 'Bash' || input.permission_mode !== 'bypassPermissions') return;
  if (typeof command !== 'string' || !decide(command, home)) return;
  try {
    record(dir, input);
  } catch {}
  process.stdout.write(JSON.stringify(ALLOW));
  if (process.env.CMUX_SURFACE_ID && input.session_id) await answerFeed(home, input, started);
}

const isEntry = () => {
  try {
    return realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url));
  } catch {
    return false;
  }
};

if (isEntry()) await main().catch(() => {});
