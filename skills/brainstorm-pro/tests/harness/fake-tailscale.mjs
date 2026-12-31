#!/usr/bin/env node
// A stand-in for the tailscale CLI (TAILSCALE_BIN): `status --json` and a foreground `serve`, nothing on the network.
// $FAKE_TS_MODE: ok, stopped, nohttps, statusfails (status exits 1 with a message), servefails (serve exits 1 with a message), busy (the first serve exits 1 because another one is changing the config), dies (serve exits 1 s after start).
// $FAKE_TS_LOG: each serve appends one JSON line with its pid, arguments and TAILSCALE_BE_CLI.
import { appendFileSync, readFileSync } from 'node:fs';

const mode = process.env.FAKE_TS_MODE || 'ok';
const args = process.argv.slice(2);

if (args[0] === 'status') {
  if (mode === 'statusfails') {
    console.error('failed to connect to local Tailscale service');
    process.exit(1);
  }
  console.log(JSON.stringify({
    BackendState: mode === 'stopped' ? 'Stopped' : 'Running',
    Self: { DNSName: 'mac.tail-test.ts.net.' },
    CertDomains: mode === 'nohttps' ? null : ['mac.tail-test.ts.net'],
  }));
} else {
  appendFileSync(process.env.FAKE_TS_LOG, JSON.stringify({ pid: process.pid, args, cli: process.env.TAILSCALE_BE_CLI }) + '\n');
  if (mode === 'servefails') {
    console.error('error: serve is not allowed here');
    process.exit(1);
  }
  if (mode === 'busy' && readFileSync(process.env.FAKE_TS_LOG, 'utf8').trim().split('\n').length === 1) {
    console.error('Another client is changing the serve config; please try again.\nsending serve config: Preconditions failed: etag mismatch');
    process.exit(1);
  }
  console.log('Available within your tailnet:');
  if (mode === 'dies') setTimeout(() => process.exit(1), 1000);
  setInterval(() => {}, 1000);
}
