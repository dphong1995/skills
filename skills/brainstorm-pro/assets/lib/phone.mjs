// --phone: puts the served page on the user's tailnet with `tailscale serve` (HTTPS, never funnel), as a foreground child that lives as long as the script.
import { execFile, spawn } from 'node:child_process';
import { accessSync, constants } from 'node:fs';
import { delimiter, join } from 'node:path';

const WAIT_MS = 45 * 1000;
// How long a silent `tailscale serve` is given before the probe starts anyway.
const SILENT_MS = 2000;
// Two pages starting at once: tailscale refuses the later change to its serve config and says to try again.
const BUSY = /etag mismatch|another client is changing/i;
const FIXED = ['/usr/local/bin/tailscale', '/Applications/Tailscale.app/Contents/MacOS/Tailscale'];
const ENV = { ...process.env, TAILSCALE_BE_CLI: '1' };

// No link, with the reason and the fix, on one line.
export class PhoneError extends Error {}

let child = null;
// The child leads its own process group, so a wrapper script around the CLI goes with it.
export const stopPhone = () => {
  if (child && child.pid) {
    try { process.kill(-child.pid, 'SIGTERM'); } catch (e) { /* already gone */ }
  }
  child = null;
};

const oneLine = (text) => text.trim().split(/\s*\n\s*/).slice(-4).join(' ');
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

const executable = (path) => {
  try { accessSync(path, constants.X_OK); return true; } catch (e) { return false; }
};

// TAILSCALE_BIN names the CLI and nothing else is tried.
const findCli = () => {
  if (process.env.TAILSCALE_BIN) return process.env.TAILSCALE_BIN;
  const found = [...(process.env.PATH || '').split(delimiter).filter(Boolean).map((dir) => join(dir, 'tailscale')), ...FIXED].find(executable);
  if (!found) throw new PhoneError('the tailscale command is not installed: install Tailscale, sign in and enable HTTPS certificates');
  return found;
};

// The machine's tailnet DNS name, once Tailscale is running with HTTPS certificates on.
const tailnetName = (cli) => new Promise((done, fail) => {
  execFile(cli, ['status', '--json'], { env: ENV, timeout: 15000, maxBuffer: 16 * 1024 * 1024 }, (err, stdout, stderr) => {
    let status;
    try {
      if (err) throw err;
      status = JSON.parse(stdout);
    } catch (e) {
      fail(new PhoneError(`cannot read the status from ${cli} (${oneLine(stderr || '') || e.code || oneLine(e.message)}): open Tailscale and sign in`));
      return;
    }
    const name = ((status.Self && status.Self.DNSName) || '').replace(/\.$/, '');
    if (status.BackendState !== 'Running') fail(new PhoneError(`Tailscale is not running (${status.BackendState}): open Tailscale and sign in`));
    else if (!name) fail(new PhoneError('Tailscale reports no DNS name for this machine: turn on MagicDNS in the admin console'));
    else if (!status.CertDomains || !status.CertDomains.length) fail(new PhoneError('HTTPS certificates are off for the tailnet: enable them on the DNS page of the Tailscale admin console'));
    else done(name);
  });
});

// Resolves { origin, url } once https://<name>:<port><path> answers 200 from this machine.
// onLost(reason) runs when `tailscale serve` stops after the link was handed out.
export const phoneLink = async (port, path, onLost) => {
  const deadline = Date.now() + WAIT_MS;
  const cli = findCli();
  const name = await tailnetName(cli);
  const origin = new URL(`https://${name}:${port}`).origin;

  let output, stopped, linked = false;
  const startServe = () => new Promise((started) => {
    output = '';
    stopped = null;
    const proc = spawn(cli, ['serve', `--https=${port}`, `http://127.0.0.1:${port}`], { env: ENV, stdio: ['ignore', 'pipe', 'pipe'], detached: true });
    child = proc;
    const collect = (chunk) => { output = (output + chunk).slice(-2000); started(); };
    proc.stdout.on('data', collect);
    proc.stderr.on('data', collect);
    proc.on('error', (e) => { output += e.message; });
    proc.on('close', (code, signal) => {
      stopped = `tailscale serve stopped (${signal || 'exit ' + code})${output.trim() ? ': ' + oneLine(output) : ''}`;
      started();
      // stopPhone() clears `child` first, so only a stop from outside is reported.
      if (linked && child === proc) onLost(stopped);
    });
  });
  await Promise.race([startServe(), sleep(SILENT_MS)]);

  // PHONE_PROBE_HOST is for the tests only: it changes where this probe goes, never which origins are allowed.
  const probe = `${process.env.PHONE_PROBE_HOST || `https://${name}`}:${port}${path}`;
  let failure = 'no response';
  while (Date.now() < deadline) {
    if (stopped) {
      if (!BUSY.test(stopped)) break;
      await sleep(200 + Math.random() * 600);
      await Promise.race([startServe(), sleep(SILENT_MS)]);
      continue;
    }
    try {
      const res = await fetch(probe, { signal: AbortSignal.timeout(Math.max(1, Math.min(10000, deadline - Date.now()))) });
      await res.arrayBuffer();
      if (res.status === 200 && !stopped) {
        linked = true;
        return { origin, url: origin + path };
      }
      failure = `HTTP ${res.status}`;
    } catch (e) {
      failure = (e.cause && e.cause.code) || e.name;
    }
    await sleep(500);
  }
  throw new PhoneError(stopped || `the link did not answer within ${WAIT_MS / 1000} s (${failure})${output.trim() ? '; tailscale serve said: ' + oneLine(output) : ''}`);
};
