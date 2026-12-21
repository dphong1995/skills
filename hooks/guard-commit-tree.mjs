// PreToolUse hook: denies Bash commands that run `git commit-tree`; squashing goes through cook's squash.mjs.
// A workflow guard, not a security boundary: it catches the usual spellings only.
// Text mentions pass; any error exits silently so other commands are never blocked.
const REASON = 'Squash with node ~/.claude/skills/cook/scripts/squash.mjs <repo> <start> <msg-file> (cook workflow-steps.md § Step 6 item 6); raw git commit-tree is blocked.';
const WITH_ARG = new Set(['-C', '-c', '--git-dir', '--work-tree', '--namespace', '--exec-path', '--config-env']);
const SKIP = new Set(['(', '{', 'then', 'do', 'else', 'env', 'command', 'exec', 'time']);

// Splits on ; & | newline and $( outside quotes; drops heredoc bodies. Quote spans stay in the segment.
function segments(command) {
  const out = [];
  let cur = '';
  const heredocs = [];
  const push = () => { out.push(cur); cur = ''; };
  for (let i = 0; i < command.length; i++) {
    const c = command[i];
    if (c === "'" || c === '"') {
      let j = i + 1;
      while (j < command.length && command[j] !== c) j += c === '"' && command[j] === '\\' ? 2 : 1;
      cur += command.slice(i, j + 1);
      i = j;
    } else if (c === '<' && command[i + 1] === '<' && command[i + 2] !== '<') {
      const m = /^<<(-?)\s*(['"]?)([^\s'"<>;&|()]+)\2/.exec(command.slice(i));
      if (m) { heredocs.push({ dash: m[1] === '-', tag: m[3] }); cur += m[0]; i += m[0].length - 1; } else cur += c;
    } else if (c === '\n') {
      push();
      while (heredocs.length) {
        const { dash, tag } = heredocs.shift();
        for (;;) {
          if (i + 1 >= command.length) break;
          let e = command.indexOf('\n', i + 1);
          if (e < 0) e = command.length;
          let line = command.slice(i + 1, e);
          i = e;
          if (dash) line = line.replace(/^\t+/, '');
          if (line === tag) break;
        }
      }
    } else if (c === ';' || c === '&' || c === '|') push();
    else if (c === '$' && command[i + 1] === '(') { push(); i++; } else cur += c;
  }
  push();
  return out;
}

function runsCommitTree(command) {
  for (const part of segments(command)) {
    const tokens = (part.replace(/^[\s({]+/, '').match(/'[^']*'|"[^"]*"|\S+/g) || []).map((t) => t.replace(/^(['"])(.*)\1$/, '$2'));
    let i = 0;
    while (i < tokens.length && (SKIP.has(tokens[i]) || /^[A-Za-z_]\w*=/.test(tokens[i]))) i++;
    if (tokens[i] !== 'git' && !(tokens[i] || '').endsWith('/git')) continue;
    for (i++; i < tokens.length && tokens[i].startsWith('-'); i++) {
      if (WITH_ARG.has(tokens[i])) i++;
    }
    if (tokens[i] === 'commit-tree') return true;
  }
  return false;
}

try {
  let input = '';
  for await (const chunk of process.stdin) input += chunk;
  const { tool_name: tool, tool_input: toolInput } = JSON.parse(input);
  const command = toolInput && toolInput.command;
  if (tool === 'Bash' && typeof command === 'string' && runsCommitTree(command)) {
    process.stdout.write(JSON.stringify({
      hookSpecificOutput: { hookEventName: 'PreToolUse', permissionDecision: 'deny', permissionDecisionReason: REASON },
    }));
  }
} catch {}
process.exit(0);
