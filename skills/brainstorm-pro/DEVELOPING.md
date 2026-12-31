# Developing the brainstorm-pro pages

For Claude and developers; the user never sees this file. The interview and document pages are built by
`assets/render-interview.mjs` into one self-contained HTML file. Edit the sources, never a built page.
Edit in `~/.claude/skills-repo/skills/brainstorm-pro`, test there, then copy to `~/.claude/skills/brainstorm-pro`
and check with `diff -rq -x out <repo skill> <live skill>` (`tests/out/` is output, not source).

## File map

| File | Holds |
|---|---|
| `assets/render-interview.mjs` | CLI: `<round.json \| doc.md> <out.html> [--serve \| --open] [--phone \| --mac] [--lang vi\|en]` (usage errors, exit 1: any other `--lang` value, both `--serve` and `--open`, both `--phone` and `--mac`, either of those two without `--serve` / `--open`); puts `lang` into the page data `D`. With `CLAUDE_CODE_BRIDGE_SESSION_ID` set and neither `--phone` nor `--mac`, `--serve` / `--open` exit 5 before anything is written. `--open --phone` serves a read-only page. Behaviour for Claude: `references/phone.md` |
| `assets/lib/lang.mjs` | `pageLang({ flag, env })`: `--lang` wins, else the `language` of `${CLAUDE_HOME:-~/.claude}/settings.json` (lowercased, diacritics stripped; `viet…` or `vi` is `vi`), else `en` |
| `assets/lib/round.mjs`, `doc.mjs` | Validate a round (`recommendation: { option, why }`, unknown fields refused with a hint); turn a Markdown file into page data and diff review rounds. `reviewRound` keeps in `.review-state.json` the Markdown served and the `base` it is compared with: serving an unchanged, unanswered document again is the same round against the same base |
| `assets/lib/diff.mjs` | `wordDiff`: the word diff behind the `showChanges` toggle, "Show changes" (Xem chỗ đổi) (lines through `alignRows`, words through `lcs`, both from `page/code.js`) |
| `assets/lib/embed.mjs` | Embed code files, `` `path` `` targets and images (data URIs); `InputError`, which the CLI prints as one stderr line (exit 1), and `readInput(path, src, enc, label?)`, a `readFileSync` whose failure is an `InputError` (`<src>: cannot read <label> (<code>)`) |
| `assets/lib/build.mjs` | Bundle `assets/page/` and fill `assets/page/shell.html` into the one HTML |
| `assets/lib/phone.mjs` | `--phone`: finds the CLI (`TAILSCALE_BIN` alone when set, else `tailscale` on `PATH`, `/usr/local/bin/tailscale`, the app bundle; always with `TAILSCALE_BE_CLI=1`), checks `status --json` (running, DNS name, HTTPS certificates), runs `serve --https=<port> http://127.0.0.1:<port>` as a foreground child in its own process group and probes the link for up to 45 s, starting the child again when another page was changing the serve config at that moment. `PhoneError` carries the one-line reason (a failed `status` shows the CLI's stderr); `stopPhone` stops the whole group (a wrapper script and what it runs), and `phoneLink`'s `onLost` argument reports a child that stops after the link was handed out. Never `funnel` |
| `assets/lib/server.mjs` | `--serve`: token URL on 127.0.0.1, `ANSWERS` output, pasted images, 8 h timeout (exit 3), prototypes at `GET <token>/proto/<question id>` under a `sandbox` Content-Security-Policy (opaque origin: no access to the token page, no `localStorage`); the served page's `D.protos` holds `true` per question, not the HTML. In phone mode it prints `PHONE <url>` instead of opening a browser, also accepts the Tailscale `Origin` on POSTs, exits 6 with `No phone link: …` and turns `SIGTERM` / `SIGINT` / `SIGHUP` into an exit so the child is stopped; after `ANSWERS` it stays up 1 s more so the response reaches the phone, answering no further POST. `readOnly` (`--open --phone`) has no POST routes and prints `CLOSED` (exit 0) after 8 h. The review POST body is `{ text, notes? }`; `notes` are saved into `.review-state.json` before `ANSWERS` prints (a failed save is one stderr line, the answers still print) |
| `assets/page/shell.html`, `theme.css`, `tailwind.css` | Page skeleton and styles |
| `assets/page/package.json` | `{"type":"module"}`, so Node reads the page modules `lib/` and the tests import (`strings.js`, `keys.js`, `code.js`) as ESM; `build.mjs` only follows `.js` imports and ignores it |
| `assets/page/main.js` | Picks the mode (interview, review, read-only doc) |
| `assets/page/interview.js`, `doc.js` | Interview cards and send/copy; document sections, notes and the `approve` / `sendNotes` buttons |
| `assets/page/chooser.js` | `sendChooser({ count, send, busy })`: the review page's send chooser (`chooserApprove` / `chooserRevise`, `D` / `S`), returns `submit(decision)` (split out of `doc.js` for the line cap) |
| `assets/page/rounds.js` | Round 2: previous-notes boxes, `showChanges` toggle and diff box, `formatNote` (one note as a line: the answer text, the previous-notes boxes and the alert) and `noteData` (the `notes` payload) (split out of `doc.js`, which hit the build test's line cap) |
| `assets/page/fab.js` | What both modes share: `CARD`, `INTERVIEW_CARD`, `holdPage` (content inert while the answer is posted, undone when the post fails), `lockPage` / `isLocked` (after a send whose tab stays open: content inert, action buttons disabled, message frozen, the shortcuts' action keys off), `roomFor` (scroll padding for the fixed bottom bar, which it hides while a phone's keyboard is open), `sayKept` / `dropKept` (a message typing does not clear), the status message and copy box in one container, `notice`: fixed under the header, and in the flow of the review panel on the document page from 1180 px (`say`, `sayFor`, `copyText`; the box hides once copied by hand), sending (`postText`) and drafts (`storage`) |
| `assets/page/option-grid.js` | `keyOf(i)` and `optionGrid()`: the option cards of one question, side by side with shared rows (subgrid), each holding its choice input; a click on a card picks it |
| `assets/page/doc-layout.js` | `docLayout()` (contents, document and review aside; one column below 1180 px), `spyNav()` (marks the section being read), `labelRows()` (a list whose items all start `**Label:**` becomes label rows; the content is wrapped in a `span`, since `passages.js` treats a `div` as its own block) |
| `assets/page/leave.js` | `guardLeave()` (beforeunload guard until answered and after user activation; `#` links jump with `location.replace`), `markAnswered()`, `closeTab()` (`fab.js` `copyText` calls `markAnswered()` on a successful copy) |
| `assets/page/i18n.js` | `STRINGS` (`vi` and `en`, same keys), `setLang(l)`, `t(key, ...args)` (calls a function value, throws on an unknown key). Every fixed string of the chrome lives here; the answer protocol (text sent to Claude) does not. Until `main.js` calls `setLang(D.lang)`, `t()` reads `D.lang`, so modules that build elements at load (`viewer.js`, `fab.js`) get the right language. `shell.html` holds no text: `main.js` sets `<html lang>`, the title, `#topic` and the `#qnav` label |
| `assets/page/dom.js`, `strings.js`, `text.js`, `code.js` | Class constants, `el()`, `kbd()`, `modal()`, `focusNote()`, `writeClipboard()` (code block Copy; does not end the leave guard), `coarse()` (the one touch-screen check); escaping; `FENCE_OPEN` / `fenceOpen(line)` in `strings.js`, the one definition of a fence opening line (up to 3 spaces, 3+ backticks or tildes) shared by `lib/doc.mjs`, `lib/round.mjs` and `prose()`; inline Markdown; code view helpers, and `lcs(A, B)`, the pure common-subsequence walk under `alignRows` and `wordDiff` |
| `assets/page/markdown.js` | `loadMarked()` (memoised marked load, used by both pages), `decorate(root)` (marked's HTML gets the page's classes, `code` becomes `codeSpan`), `markedParser(marked, extra)` (the one marked setup, raw HTML escaped except what `rawHtml` in `strings.js` keeps: http(s) links and Jira mention spans), `prose(text, lead)` (the no-marked fallback: a fence becomes `codeBlock`, other runs go through `inline()`), `mdBox(text, lead)` (every long field of the interview page: `why`, `reversibleWhy`, `means`, `example`, `recommendation.why`, context `p` / `note` / `list` items; marked with `data-md-box`; prose first, Markdown once marked loads and sets `data-md=""`; `data-md="off"` when marked cannot load) |
| `assets/page/context.js` | `block(b)`: one context block of a question (`p`, `note`, `list` items and the default case are Markdown through `mdBox`; table cells stay `inline`). Lives apart from `blocks.js` because `markdown.js` imports `blocks.js` (no cycle) |
| `assets/page/blocks.js`, `viewer.js`, `images.js`, `passages.js` | Code/diff/mermaid/image/mockup blocks; file viewer (also the Tailwind class carrier); pasted images; selection comments |
| `assets/page/keys.js`, `shortcuts.js`, `interview-keys.js`, `doc-keys.js` | Key rules; ring, `?` dialog and the key listener; per-mode key tables |
| `assets/prototype/harness.html`, `references/prototype.md` | The prototype harness (Emil Kowalski's picker, MIT) Claude copies per question, and the rules for building variants. `round.mjs`/`embed.mjs` (`prototype(q)`) check a question's `prototype` file and put its text into page data `D.protos[<question id>]` (not `files`); `interview.js` shows the "Mở prototype ↗" control: on a served page a link to `D.proto` + the question id (sandboxed, see `server.mjs`), on a file page a button that opens a blob URL, which shares the page origin; acceptable, since Claude wrote the content |
| `tests/` | `unit/` (Node; the server test runs the script, no Chrome), `page/` (headless Chrome), `harness/`, `fixtures/`, `snapshots/`, `out/` |

Short fields (`title`, `stage`, option `label`, `effort`, `pros` / `cons`, `decided`, table cells, block `label`s) stay `inline()` only: `code` and bold, no `mdBox`; `lib/round.mjs` refuses a fence there (`SHORT` table) and refuses a non-string long field (`LONG` table).

## Build and module rules

- `build.mjs` joins `main.js` and what it imports into one IIFE, imports before importers, dropping imports
  and the `export ` prefix. All files share one scope: no two may declare the same top-level name
  (`D`, the injected page data, is taken), and an import cycle fails the build.
- Imports are one line only: `import { a, b } from './x.js';`. Exports are `export const|let|function|class`;
  no `export default`, `export { }`, `export *`.
- Pure modules (`i18n.js`, `strings.js`, `code.js`, `keys.js`) must not touch `document` or `window` at top level:
  `tests/unit/` imports them in Node, and so may `assets/lib/` (`doc.mjs` and `embed.mjs` take `plain` and `PATH` from
  `strings.js`) and the test harness (`keys.js`'s `isTyping`, injected into the page as source, so it stays
  self-contained). `dom.js` has no top-level DOM access either (only `navigator`, available in Node >= 21), so a pure
  module may import it. Everything else is browser-only.
- The build also compiles the joined script, so a redeclaration or syntax error fails with `bundle does not parse`;
  it rejects `</script` and `<!--` in the script, and an imported name the imported file does not declare.
- Tailwind runs in the browser. A class used only by an element built late (dialog, popup, note box) must
  appear in the carrier in `viewer.js`, or its first use rebuilds the whole stylesheet (a visible hitch).

## Tests

Need Google Chrome (`CHROME=<path>` for another), network (CDNs: Tailwind, highlight.js, marked, Mermaid) and Node >= 22.12.
Run from the skill directory:

```
node --test --test-concurrency=1 'tests/**/*.test.mjs'    # all (414 tests), a few minutes; a bare tests/ argument fails on Node 24
node --test 'tests/unit/*.test.mjs'                       # unit only (179 tests), no Chrome, under 2 s
node --test tests/page/shortcuts.test.mjs                 # one file
UPDATE_SNAPSHOTS=1 node --test tests/page/snapshot.test.mjs
```

- After any edit run the tests of that part, then the whole suite. New behaviour gets a test.
- Snapshots (`tests/snapshots/`) change only on a deliberate DOM change; read the diff before keeping it.
- Test output goes to `tests/out/<name>/`. Delete with `fs.rmSync` and absolute paths.
- Shared helpers live in `tests/harness/`: `READY` (what `goto` waits for), `hint()`, `STATUS`, `still(b)` (waits until the page stops scrolling), `CHOOSER` (the send chooser is open), `ADDER(kind)` (selector of a shown adder button), `GUARDED` (synthetic beforeunload, true when guarded) and `COPY_OK` (clipboard stub that records the text in `window.__copied`) in `page-helpers.mjs`; `T.adder()` in `PASSAGE_HELPERS` is `'hidden'`, `'passage'` or `'passage,edit'`;
  `b.resize(width, height)`, `b.handled(key, mods)` (press, then assert the page itself prevented the key) and `b.choose('d' | 's')` (wait for the chooser, press);
  `serve()` returns `answers()`, `serveRound2(dir, round1?)` serves a second review round (`round1(server)` may drive round 1 first; it is killed in a `finally`);
  `serve()`'s `done` (so `answers()`) rejects after `opts.timeout` ms (default 20 s), killing the child, with the last stderr lines; a test that races `s.done` against a short sleep is safe; `b.status()`, `b.twSettle()`, `b.leaveDialogs()` (count of accepted beforeunload dialogs; tests assert it).
  One Chrome per test file (a top-level `before`).
- Phone mode never touches a real Tailscale: `TAILSCALE_BIN` points at `tests/harness/fake-tailscale.mjs` (`status --json` and a foreground `serve`). Its variables: `FAKE_TS_MODE` (`ok`, `stopped`, `nohttps`, `statusfails`, `servefails`, `dies`) and `FAKE_TS_LOG` (one JSON line per `serve`: pid, arguments, `TAILSCALE_BE_CLI`). `PHONE_PROBE_HOST` is for tests only: it moves the link probe (for example to `http://127.0.0.1`) and changes no allowed origin.
- `tests/harness/serve.mjs` drops `CLAUDE_CODE_BRIDGE_SESSION_ID` from the CLI's environment (else a developer with Remote Control gets exit 5), merges `opts.env` on top, and `serve()` also returns `phone`, the `PHONE` link.
- The harness runs the CLI with `CLAUDE_HOME` = `tests/fixtures/claude-home-vi` (`language: vietnamese`) unless `opts.claudeHome` is given, so the page language never follows the developer's own settings; `tests/page/lang.test.mjs` serves with `args: ['--lang', 'en']` and scans for Vietnamese.
- After a handled key assert `__keys.at(-1).pagePrevented` (see macOS beeps): the harness would hide a missing `preventDefault`.

## Keys

Interview: `J K 1-9 N A-D R X E G Cmd+Enter ? Esc`. Document review: `J K 1-9 N C E G Cmd+Enter Cmd+Shift+Enter ? Esc`
(Cmd+Shift+Enter is `approve`; with notes every send opens the chooser, whose `D` `chooserApprove` / `S` `chooserRevise` are dialog-local; bare `d`/`s` outside it are a display-only row in the key table, `D / S` with no `k`, so it binds no key). Read-only document: `J K 1-9 ? Esc`.
`J`/`K` stop at the ends, `N` wraps. Handlers call `preventDefault`. `?` also opens from the header button; the page names its slot with `shortcuts({ helpSlot })`: the end of `#qnav` on the interview (it wraps with the chips, so the chips may wrap one row earlier), and a fixed-width slot on the title row of the document page (the title wraps the same with or without the button). The interview's action bar is an `aside` inside `header .navbar`; the document's is the review `aside` in the right column, its note count and buttons a bar fixed at the bottom below 1180 px (`doc.js` puts the bar's height into `scroll-padding-bottom` on `<html>`, and every place that focuses a note box uses `focusNote` in `dom.js`, which scrolls it clear of the bar). On every resize of the header the engine puts its height in `--head` (`theme.css`; the sticky columns and the fixed message are placed from it; `--page-w` and `--gutter` there are the page's widest width and side padding) and sets `scroll-padding-top` on `<html>` to that height + 12 px (the static `scroll-pt-*` classes are only the first value), so links, `J` and digits never land a heading under the header. `tests/page/header.test.mjs` pins the relative rule: the header is as tall with the button as without it. On phones (below `sm`) the `approve` / `sendNotes` buttons hide their key hints. `X`/`E` check `optOther` /
`optExplain` (never toggle off on a multi card) and focus the box.

## Touch and narrow windows

- Below 640 px (`max-sm:`) the interview page moves the answered count and its buttons from the header into a bar fixed at the bottom; `roomFor` (`fab.js`) puts the bar's height into `scroll-padding-bottom` on `<html>` and, on the interview, `padding-bottom` on `<body>`; its buttons hide their key hints. On a touch screen `roomFor` also hides either fixed bar while the keyboard is open (a note box has the focus and `visualViewport` is under 80% of the tallest height seen at that width), because iOS draws its own buttons over it. The review page's bottom bar already starts below 1180 px (`doc.js`).
- `(pointer: coarse)`: buttons and `#qnav` links are at least 44 px high (`theme.css`; a thumbnail's remove button gets the size from a transparent border), and the selection's `note` / Change to buttons sit 28 px below the selection (4 px with a mouse) to clear the system menu (`passages.js`). On touch the placed range is remembered and the buttons linger 500 ms after the selection collapses, since iOS may clear it on the tap.
- `(pointer: coarse)` on a page that can upload (`D.upload`): `imageInput` (`images.js`) returns an `addImage` button with a hidden file input, which the caller places by the note box; it returns `null` otherwise. Its class `justify-self-start` is in the carrier. While an upload runs the button reads `uploading` (`aria-busy`).
- A send started during any upload waits (`whenUploaded` in `images.js`; the review chooser waits before opening when there is no note yet) and posts by itself; if one of those uploads failed it posts nothing and the failure stays on screen. Opening the chooser again drops the waiting send (`cancelWaiting`).
- The interview does not wait to report what no upload can complete (no choice; "Other" with no text and no upload into its box), and that report drops a waiting send too. Its Copy refuses during an upload. Both pages are inert while the answer is posted (`holdPage`), so no upload starts then.
- `launch({ touch: true })` in `tests/harness/browser.mjs` emulates a phone; `tests/page/touch.test.mjs` covers these rules.

## Traps

- Adder timing (`passages.js`, as in Hypothesis): Chrome fires `selectionchange` after `mouseup`, so the
  `note` button waits 10 ms after `mouseup` and 100 ms after other selection changes.
- `navigator.clipboard.writeText` can hang for a permission never asked, hence the 2 s race in `dom.js` `writeClipboard` (its textarea fallback restores the focus and the selection).
- Smooth scroll vs the current target: while the page scrolls itself, ring tracking is locked and unlocks
  150 ms after the last scroll event (1 s fallback). `scrollend` was flaky with repeated presses. A `wheel` or
  `touchmove`, or a scrolling key outside a text box (PageUp/PageDown/Space/arrows/Home/End), unlocks at once (the user's scroll; a sideways or ctrl+wheel does not), and `sc.hold()` locks for a scroll the page causes by focusing a box.
- IME: ignore keys while `isComposing`, or a shortcut fires mid-composition.
- Headless Chrome needs focus emulation (the harness sets it), or `:focus` and `document.activeElement` lie.
- macOS beeps: observed with headless Chrome on macOS, which plays the system alert for any key event the page does
  not consume. The harness (`browser.mjs`) silences it with a last-in-line window `keydown` listener that prevents
  unconsumed non-editable, non-modifier, non-default-action keys, and records `window.__keys` (`pagePrevented`) so
  tests still see what the page did. Never add key-press loops outside the harness.
- `window.close()` works only while the tab has one history entry, so guarded pages jump `#` links with
  `location.replace` (a plain `#` jump would add an entry and the tab would stay open after sending).
- The beforeunload dialog needs user activation, so the guard acts only when `navigator.userActivation.hasBeenActive`
  (else Chrome logs "Blocked attempt to show a 'beforeunload'…"). A test needs a real input (`b.click('#topic')`, not
  `eval(...click())` or `insertText`) after each `goto` before `GUARDED` is true; it dispatches a synthetic
  `new Event('beforeunload', { cancelable: true })` and reads `defaultPrevented`.
- The harness replaces `window.close` with the `window.__closed` counter, accepts beforeunload dialogs
  (`b.leaveDialogs()`; otherwise `Page.navigate` waits forever after a real click on a guarded page).
- The whole-stylesheet rebuild is counted by `b.twWrites()`; a test asserting 0 catches a missing carrier class.
- The send chooser (review page, with notes) puts autofocus on its box, so `Enter` does nothing (no default pick); the key
  engine ignores keys while any dialog but help is open, and `D`/`S` are handled by the chooser itself.
