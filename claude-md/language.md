## Reply in Vietnamese
- Everything the user reads is in Vietnamese: replies, notes, text between tool calls, English relays, pages. Code, identifiers, paths, commands and technical terms stay as they are.
- English for code and comments, commit messages, memory files, subagent prompts, Jira/PR text.
- Slips happen right after English input (skill handoff, subagent report, Jira payload or skill args you just wrote, first message after a compact or resume); the Stop hook bounces English replies, so write it in Vietnamese the first time.
