# Phone Mode

The one place that describes how a page reaches the user on their iPhone. Question rounds, reviews and
read-only documents keep the rules of `html-interview.md` and `html-doc.md`; this file changes how the
page is run and how the user gets it. The server stays on `127.0.0.1`; `tailscale serve` puts it on the
user's own Tailscale network while the script runs (never `tailscale funnel`).

## Choosing the mode

- Exit 5 (stderr `Remote Control is connected: …`) means Remote Control is connected. Nothing was
  written. Rerun the same command in the background with `--phone`, and pass `--phone` directly for
  later pages, until the user says they are at the Mac.
- The user's words win over that until the end of the session, or until they say otherwise:
  - "mở trang" or "đang ở Mac" (open the page, I am at the Mac) → `--mac`: the page runs as without
    Remote Control (foreground, opens in the Mac's browser).
  - "đang dùng điện thoại" (I am on the phone) → `--phone`, with or without Remote Control.
- A page is waiting when the user switches → stop it (`TaskStop`) and serve it again in the new mode,
  with the same input and `<out.html>`. An unchanged, unanswered document stays the same review round.
  Answers typed but not sent stay in the browser they were typed in: say so in the message.

## Running

Run the command with `run_in_background: true`. A foreground call blocks the turn, so the link would
never reach the user.

```bash
node ~/.claude/skills/brainstorm-pro/assets/render-interview.mjs <round.json | file.md> <out.html> --serve --phone
```

Then read the task's output until the `PHONE` line shows or the command exits (up to 60 s; the first
link on a machine waits for its certificate). The output, in order:

```text
<out.html>
Serving http://127.0.0.1:<port>/<token>/     <- the Mac link
PHONE https://<machine>.<tailnet>.ts.net:<port>/<token>/     <- the iPhone link
```

No browser opens on the Mac. Neither line `PHONE` nor an exit after 60 s → stop the command and treat it
as exit 6.

## Questions and reviews

End the turn with a message that holds, in the user's language:

- the question titles, or the document name;
- the iPhone link (the `PHONE` URL);
- the Mac link (the `Serving` URL);
- "không mở được thì bật Tailscale, hoặc nhắn để hỏi trong chat" (if it does not open, turn on
  Tailscale, or reply to be asked in chat).

The answer arrives as the task's notification: read the output from the `ANSWERS` line, as in
`html-interview.md` § Reading the answer. If the user asks to be asked in chat instead, stop the
command and follow `html-interview.md` § Fallback.

Exit 1 or 3 in this mode → do not `open` the page file, the user is not at the Mac: say what happened in
one line and ask in chat.

## Read-only documents

```bash
node ~/.claude/skills/brainstorm-pro/assets/render-interview.mjs <file.md> <out.html> --open --phone
```

In the background too. Put the iPhone link (and the Mac link) in the next message and go on; do not
wait. The page takes nothing back. After 8 hours the command prints `CLOSED` and exits 0: no action, and
no message about the page. Exit 1, or exit 6 before the link was sent: post a summary (§ No phone link);
exit 6 after it was sent: one line saying the link has closed. It may stay running while a question or review page waits.

## No phone link (exit 6)

The command prints `No phone link: <reason and fix>` on stderr and stops everything. This can also
happen after the link was sent, when `tailscale serve` stops while the page waits.

- Ask in chat, as `html-interview.md` § Fallback says, and take the answer from chat.
- State each reason once per session.
- Try the link again for the next page: do not stay in chat for good.
- A document to approve: post its Summary, Look closely and Decisions sections (Tóm tắt, Cần bạn xem
  kỹ, Quyết định), a summary when it has none of them; post other sections on request.
- A read-only document: post a summary; post sections on request.

## Subagents

A subagent never sends a link and never serves a page while Remote Control is connected or the user is
on their phone. It returns its questions (or the path
of the document) to the main session, which asks them. This includes a subagent that gets exit 5.
