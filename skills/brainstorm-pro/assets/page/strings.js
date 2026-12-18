// Text helpers with no DOM, so Node can import them.
export const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
// Raw HTML from Markdown, escaped, except the tags a Jira draft (contentFormat html) needs: an http(s) link and Jira's mention span.
const KEEP = /&lt;(a href="https?:\/\/[^"\s<>]*"|span data-type="mention" data-user-id="[\w:-]+"|\/a|\/span)&gt;/g;
export const rawHtml = (s) => esc(s).replace(KEEP, '<$1>');
// A line that opens a fenced code block (CommonMark: up to 3 spaces, 3+ backticks or tildes, then the info string); group 1 is the fence run, group 2 the info string.
export const FENCE_OPEN = /^ {0,3}(`{3,}|~{3,})(.*)/;
// FENCE_OPEN, but a backtick fence whose info string holds a backtick (a one-line ```x```) is inline code, not a fence.
export const fenceOpen = (line) => { const m = FENCE_OPEN.exec(line); return m && !(m[1][0] === '`' && m[2].includes('`')) ? m : null; };
export const PATH = /^(.+?)(?::(\d+)(?:-(\d+))?)?$/;
// The same text without the markup, for a label drawn by CSS.
export const plain = (text) => String(text ?? '').replace(/`|\*\*/g, '');
export const short = (q) => {
  q = q.replace(/\s+/g, ' ').trim();
  return q.length <= 100 ? q : q.slice(0, 60).replace(/\s+\S*$/, '') + ' … ' + q.slice(-30).replace(/^\S*\s+/, '');
};
