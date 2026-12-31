// Usage: node render-interview.mjs <round.json | document.md> <out.html> [--serve | --open] [--phone | --mac] [--lang vi|en]
// Puts one round of questions (references/html-interview.md), or a Markdown document (references/html-doc.md), into one self-contained page built from page/ by lib/build.mjs.
// Code with a "file" (code blocks, both sides of a diff, an option's code), file paths written as `inline code` and a document's links to local files get the whole file embedded, for the page's file viewer; images get embedded as data URIs.
// --serve then serves the page on 127.0.0.1 under a random token (also taking the images it uploads, saved beside <out.html>), opens it, prints the answers (or the document review) the page sends back and exits (4 when no browser opens).
// --open opens the written page as a file and exits: a document to read only.
// --phone serves --serve's or --open's page through `tailscale serve` too (lib/phone.mjs) and prints its PHONE link instead of opening a browser (6 when there is no link); --open --phone takes nothing back.
// With Remote Control connected (CLAUDE_CODE_BRIDGE_SESSION_ID), --serve and --open exit 5 unless --phone or --mac says where the user is.
// --lang picks the page's language (lib/lang.mjs: else the `language` setting, Vietnamese only when it says so).
// Layout: lib/round.mjs and lib/doc.mjs load the input (lib/embed.mjs reads the files it points at), lib/build.mjs builds the page, lib/server.mjs serves it.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { buildPage, bundle } from './lib/build.mjs';
import { loadDoc, reviewRound } from './lib/doc.mjs';
import { InputError } from './lib/embed.mjs';
import { pageLang } from './lib/lang.mjs';
import { loadRound } from './lib/round.mjs';
import { openBrowser, serve } from './lib/server.mjs';

const args = process.argv.slice(2);
const serving = args.includes('--serve');
const open = args.includes('--open');
const langAt = args.indexOf('--lang');
const flag = langAt < 0 ? undefined : args[langAt + 1];
const phone = args.includes('--phone');
const mac = args.includes('--mac');
const rest = args.filter((a, i) => !['--serve', '--open', '--phone', '--mac', '--lang'].includes(a) && !(langAt >= 0 && i === langAt + 1));
const [src, out] = rest;
if (!src || !out || (serving && open) || (phone && mac) || ((phone || mac) && !serving && !open) || (langAt >= 0 && flag !== 'vi' && flag !== 'en')) {
  console.error('Usage: node render-interview.mjs <round.json | document.md> <out.html> [--serve | --open] [--phone | --mac] [--lang vi|en]');
  process.exit(1);
}
// Before anything is written or a review round is saved: the run is repeated with a flag.
if ((serving || open) && !phone && !mac && process.env.CLAUDE_CODE_BRIDGE_SESSION_ID) {
  console.error('Remote Control is connected: rerun in the background with --phone, or with --mac when the user is at the Mac (references/phone.md)');
  process.exit(5);
}
const isDoc = /\.(md|markdown)$/i.test(src);

let data, saveRound = null, saveNotes = null;
try {
  data = isDoc ? loadDoc(src, { review: serving }) : loadRound(src);
  if (isDoc && serving) {
    const round = reviewRound(out, src, data.doc.md);
    data.doc.changes = round.changes;
    saveRound = round.save;
    saveNotes = round.saveNotes;
  }
} catch (e) {
  if (!(e instanceof InputError)) throw e;
  console.error(e.message);
  process.exit(1);
}

data.lang = pageLang({ flag });
const bundled = bundle();
mkdirSync(dirname(resolve(out)), { recursive: true });
writeFileSync(out, buildPage(data, { bundled }));
if (saveRound) saveRound();
console.log(out);

if (open && !phone) openBrowser(resolve(out));
if (serving || (open && phone)) serve({ src, out, onNotes: saveNotes, protos: data.protos, phone, readOnly: !serving, page: (extra) => buildPage({ ...data, ...extra }, { bundled }) });
