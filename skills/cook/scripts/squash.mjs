#!/usr/bin/env node
// Squash <start>..HEAD into one commit with a validated message.
// Usage: squash.mjs <repo> <start> <msg-file> [--check] [--ticket <ID|none>] [--name <n> --email <e>]
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

const usage = 'usage: squash.mjs <repo> <start> <msg-file> [--check] [--ticket <ID|none>] [--name <user.name> --email <user.email>]';
const fail = (m) => { process.stderr.write(m + '\n'); process.exit(1); };

const args = process.argv.slice(2);
const pos = [];
const seen = new Set();
let check = false, name, email, ticketOpt;
for (let i = 0; i < args.length; i++) {
  if (args[i] === '--check') check = true;
  else if (args[i] === '--name') { seen.add('name'); name = args[++i]; }
  else if (args[i] === '--email') { seen.add('email'); email = args[++i]; }
  else if (args[i] === '--ticket') { seen.add('ticket'); ticketOpt = args[++i]; }
  else pos.push(args[i]);
}
const bad = (k, v) => seen.has(k) && (!v || v.startsWith('--'));
if (pos.length !== 3 || bad('name', name) || bad('email', email) || bad('ticket', ticketOpt) || seen.has('name') !== seen.has('email')) fail(usage);
const [repo, startRef, msgFile] = pos;

const gitWith = (opts, ...a) => execFileSync('git', ['-C', repo, ...a], { encoding: 'utf8', env: opts.env ?? process.env, input: opts.input, stdio: [opts.input === undefined ? 'ignore' : 'pipe', 'pipe', 'pipe'] }).trim();
const git = (...a) => gitWith({}, ...a);

const TRAILER = /^[A-Za-z][A-Za-z-]*: \S/;
const BANNED = /\bPhase \d+\b|Fix review findings|Fix test failures|Apply review cleanup|Update docs|^Revert /;
const len = (s) => [...s].length;

function validate(text, branch) {
  text = text.replace(/\r\n/g, '\n');
  const problems = [];
  const lines = text.replace(/\n+$/, '').split('\n');
  const add = (n, p) => problems.push({ n, p });
  const subject = lines[0] ?? '';
  if (!subject.trim()) add(1, 'subject is empty');
  if (len(subject) > 72) add(1, 'subject is longer than 72 characters');
  if (subject.endsWith('.')) add(1, 'subject ends with a period');
  const ticket = ticketOpt === 'none' ? undefined : ticketOpt ?? branch.match(/[A-Z][A-Z0-9]+-\d+/)?.[0];
  if (ticket && !subject.startsWith(`${ticket} - `)) add(1, `subject must start with "${ticket} - "`);
  if (lines.length > 1 && lines[1] !== '') add(2, 'line 2 must be blank');

  // Trailer paragraph: the last paragraph (not the subject) when every line looks like a trailer.
  let trailerStart = lines.length;
  let p = lines.length;
  while (p > 2 && lines[p - 1] !== '') p--;
  if (p > 2 && lines.slice(p).every((l) => TRAILER.test(l))) trailerStart = p;

  let bullets = 0, prev = 'blank';
  for (let i = 2; i < trailerStart; i++) {
    const l = lines[i];
    if (l === '') { prev = 'blank'; continue; }
    if (l.startsWith('- ')) {
      if (prev === 'why') add(i + 1, 'blank line needed after the why paragraph');
      bullets++; prev = 'bullet';
    }
    else if (prev === 'bullet' || prev === 'cont') {
      if (!l.startsWith('  ')) add(i + 1, 'continuation line must start with two spaces');
      prev = 'cont';
    } else if (bullets > 0) add(i + 1, 'text after the bullets must be a bullet or a trailer');
    else prev = 'why';
    if (len(l) > 72) add(i + 1, 'line is longer than 72 characters');
  }
  if (bullets < 1 || bullets > 6) add(Math.max(lines.length, 2), `body needs 1-6 bullet lines, found ${bullets}`);
  lines.forEach((l, i) => { if (BANNED.test(l)) add(i + 1, 'line matches a banned phrase'); });
  return problems.sort((a, b) => a.n - b.n).map(({ n, p }) => `MSG ${n}: ${p}`);
}

let oldHead, start, count, branch;
try {
  oldHead = git('rev-parse', 'HEAD');
  start = git('rev-parse', '--verify', `${startRef}^{commit}`);
  try { git('merge-base', '--is-ancestor', start, 'HEAD'); } catch { fail(`${startRef} is not an ancestor of HEAD`); }
  count = parseInt(git('rev-list', '--count', `${start}..HEAD`), 10);
  branch = git('rev-parse', '--abbrev-ref', 'HEAD');
} catch (e) { fail(String(e.stderr || e.message).trim()); }

const skip = (r) => { console.log(`SKIP: ${r}`); process.exit(3); };
try {
  if (count < 2) skip(`only ${count} commit(s) in ${startRef}..HEAD`);
  const oldest = git('rev-list', '--reverse', `${start}..HEAD`).split('\n')[0];
  if (git('branch', '-r', '--contains', oldest)) skip('the oldest commit of the range is on a remote');
  if (git('rev-list', '--merges', `${start}..HEAD`)) skip('the range holds a merge commit');
} catch (e) { fail(String(e.stderr || e.message).trim()); }

let text;
try { text = readFileSync(msgFile, 'utf8'); } catch (e) { fail(e.message); }
const problems = validate(text, branch);
if (problems.length) { console.log(problems.join('\n')); process.exit(2); }
if (check) { console.log(`OK: ${count} commits, message valid`); process.exit(0); }

try {
  const env = name ? {
    ...process.env, GIT_AUTHOR_NAME: name, GIT_AUTHOR_EMAIL: email, GIT_COMMITTER_NAME: name, GIT_COMMITTER_EMAIL: email,
  } : undefined;
  const out = gitWith({ env, input: text.replace(/\r\n/g, '\n') }, 'commit-tree', `${oldHead}^{tree}`, '-p', start);
  git('update-ref', '-m', 'cook: squash run', 'HEAD', out, oldHead);
  console.log(`SQUASHED ${count} commits into ${git('rev-parse', '--short', out)}`);
  const q = /^[A-Za-z0-9_./-]+$/.test(repo) ? repo : `'${repo.replaceAll("'", "'\\''")}'`;
  console.log(`UNDO: git -C ${q} update-ref HEAD ${oldHead}`);
} catch (e) { fail(String(e.stderr || e.message).trim()); }
