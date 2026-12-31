// --serve: the page on 127.0.0.1 under a random token; it takes the answers (printed as ANSWERS, exit 0) and pasted images (saved beside the page), and gives up after eight hours (exit 3).
// With --phone the same server is also reached over the tailnet (phone.mjs): PHONE <url> is printed and no browser opens; 6 when there is no link.
import { execFile } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { constants } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { PhoneError, phoneLink, stopPhone } from './phone.mjs';
import { object } from './round.mjs';

const MAX_BODY = 1024 * 1024;
const MAX_UPLOAD = 20 * 1024 * 1024;
const WAIT_MS = 8 * 60 * 60 * 1000;
// Phone mode: how long the script and `tailscale serve` stay up after the answer, so the response can still reach the phone.
const LINGER_MS = 1000;
const UPLOAD_TYPES = { 'image/png': '.png', 'image/jpeg': '.jpg', 'image/gif': '.gif', 'image/webp': '.webp' };

// Exits 4 when no browser opens.
export const openBrowser = (target) => {
  execFile(process.platform === 'darwin' ? 'open' : 'xdg-open', [target], (err) => {
    if (err) {
      console.error(`Could not open a browser (${err.message})`);
      process.exit(4);
    }
  });
};

// A review note as the page sends it: strings for kind, key and text, other fields strings or absent.
const validNote = (n) => object(n) && ['kind', 'key', 'text'].every((k) => typeof n[k] === 'string')
  && ['section', 'general', 'passage', 'edit'].includes(n.kind) && (n.kind !== 'edit' || typeof n.to === 'string')
  && Object.values(n).every((v) => typeof v === 'string');

const sendHtml = (res, body, headers) => {
  res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store', ...headers });
  res.end(body);
};

// page(extra) returns the HTML with the endpoints in its data: `proto` (the prototypes, `protos` by question id), and `send` and `upload`, which the page posts to (absent when `readOnly`).
// readOnly (--open --phone): nothing is taken back, and after eight hours it prints CLOSED and exits 0.
export const serve = ({ src, out, page, onNotes, protos = {}, phone, readOnly }) => {
  const base = `/${randomBytes(16).toString('hex')}/`;
  // The exact origins the page may post from: the local one, plus the Tailscale one in phone mode.
  const origins = new Set();
  let answered = false;
  let html = '';
  const uploads = new Map();
  const server = createServer((req, res) => {
    if (req.method === 'GET' && req.url === base) {
      sendHtml(res, html);
      return;
    }
    if (req.method === 'GET' && req.url.startsWith(base + 'images/')) {
      const file = uploads.get(req.url.slice(base.length + 7));
      if (!file) {
        res.writeHead(404).end();
        return;
      }
      res.writeHead(200, { 'Content-Type': file.type, 'Cache-Control': 'no-store' });
      res.end(readFileSync(file.path));
      return;
    }
    // A question's prototype as its own page, by the question id.
    if (req.method === 'GET' && req.url.startsWith(base + 'proto/')) {
      let id = '';
      try { id = decodeURIComponent(req.url.slice(base.length + 6)); } catch (e) { /* not an id: 404 */ }
      if (!Object.hasOwn(protos, id)) {
        res.writeHead(404).end();
        return;
      }
      // An opaque origin: a prototype cannot read the token page or post answers.
      sendHtml(res, protos[id], { 'Content-Security-Policy': 'sandbox allow-scripts allow-forms allow-modals' });
      return;
    }
    const route = req.method === 'POST' && !readOnly && !answered && { [base + 'answers']: answers, [base + 'image']: upload }[req.url];
    if (!route) {
      res.writeHead(404).end();
      return;
    }
    // Only the page itself may answer: another site open in the browser cannot know the token or send this Origin.
    if (!origins.has(req.headers.origin)) {
      res.writeHead(403).end();
      return;
    }
    route(req, res);
  });
  // The request body, or null once the response is over (413 when it passes `max` bytes).
  const readBody = (req, res, max) => new Promise((done) => {
    const chunks = [];
    let size = 0;
    let over = false;
    req.on('data', (chunk) => {
      if (over) return;
      size += chunk.length;
      if (size > max) {
        over = true;
        res.writeHead(413).end();
        req.destroy();
        done(null);
        return;
      }
      chunks.push(chunk);
    });
    req.on('end', () => done(res.writableEnded ? null : Buffer.concat(chunks)));
  });
  const answers = async (req, res) => {
    if (!/^application\/json\b/.test(req.headers['content-type'] || '')) {
      res.writeHead(415).end();
      return;
    }
    const body = await readBody(req, res, MAX_BODY);
    if (!body) return;
    // Another request's answer may have been taken while this body arrived.
    if (answered) {
      res.writeHead(404).end();
      return;
    }
    let text = null, notes = null;
    try {
      ({ text, notes } = JSON.parse(body.toString('utf8')));
    } catch (e) {
      text = null;
    }
    if (typeof text !== 'string' || !text.trim()) {
      res.writeHead(400).end();
      return;
    }
    if (onNotes && Array.isArray(notes)) {
      try { onNotes(notes.filter(validNote)); } catch (e) { console.error(`Could not save the review notes: ${e.message}`); }
    }
    answered = true;
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end('{"ok":true}', () => {
      process.stdout.write(`ANSWERS ${resolve(src)}\n${text.trim()}\n`, () => {
        if (phone) setTimeout(() => process.exit(0), LINGER_MS);
        else process.exit(0);
      });
    });
  };
  // A pasted or dropped image, saved beside the page as <out>-<n>.<ext>; the page shows it back from images/<name>.
  const upload = async (req, res) => {
    const type = (req.headers['content-type'] || '').split(';')[0].trim().toLowerCase();
    if (!UPLOAD_TYPES[type]) {
      res.writeHead(415).end();
      return;
    }
    const body = await readBody(req, res, MAX_UPLOAD);
    if (!body) return;
    if (!body.length) {
      res.writeHead(400).end();
      return;
    }
    const n = uploads.size + 1;
    const name = `${basename(out).replace(/\.html$/i, '')}-${n}${UPLOAD_TYPES[type]}`;
    const dir = join(dirname(resolve(out)), 'images');
    mkdirSync(dir, { recursive: true });
    const path = join(dir, name);
    writeFileSync(path, body);
    uploads.set(name, { path, type });
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({ n, path, url: `${base}images/${name}` }));
  };
  server.on('error', (e) => {
    console.error(`Cannot serve the page: ${e.message}`);
    process.exit(1);
  });
  const noLink = (reason) => {
    console.error(`No phone link: ${reason}`);
    process.exit(6);
  };
  if (phone) {
    // `tailscale serve` must not outlive the script; a signal becomes an exit, so the 'exit' handler runs.
    process.on('exit', stopPhone);
    for (const signal of ['SIGTERM', 'SIGINT', 'SIGHUP']) process.on(signal, () => process.exit(128 + constants.signals[signal]));
  }
  server.listen(0, '127.0.0.1', async () => {
    const { port } = server.address();
    const origin = `http://127.0.0.1:${port}`;
    origins.add(origin);
    // The served page only needs to know which questions have a prototype; it links to each by its address.
    const has = Object.keys(protos).map((id) => [id, true]);
    html = page({ proto: base + 'proto/', ...(has.length ? { protos: Object.fromEntries(has) } : {}), ...(readOnly ? {} : { send: base + 'answers', upload: base + 'image' }) });
    const url = origin + base;
    console.log(`Serving ${url}`);
    if (!phone) {
      openBrowser(url);
      return;
    }
    try {
      const link = await phoneLink(port, base, (reason) => { if (!answered) noLink(reason); });
      origins.add(link.origin);
      console.log(`PHONE ${link.url}`);
    } catch (e) {
      if (!(e instanceof PhoneError)) throw e;
      noLink(e.message);
    }
  });
  setTimeout(() => {
    console.log(`${readOnly ? 'CLOSED' : 'NO ANSWER'} after ${WAIT_MS / 3600000}h`);
    process.exit(readOnly ? 0 : 3);
  }, WAIT_MS);
};
