#!/usr/bin/env node
// PreToolUse: keep chrome-devtools MCP from stealing focus.
// new_page -> background: true; select_page -> bringToFront: false.
let raw = "";
process.stdin.on("data", (c) => (raw += c));
process.stdin.on("end", () => {
  let p;
  try { p = JSON.parse(raw); } catch { return; }
  const name = p.tool_name || "";
  const input = p.tool_input || {};
  let updated;
  if (name.endsWith("chrome-devtools__new_page") && input.background !== true) updated = { ...input, background: true };
  else if (name.endsWith("chrome-devtools__select_page") && input.bringToFront) updated = { ...input, bringToFront: false };
  if (!updated) return;
  process.stdout.write(JSON.stringify({ hookSpecificOutput: { hookEventName: "PreToolUse", updatedInput: updated } }));
});
