// Text helpers with no DOM, so Node can import them.
export const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
// Raw HTML from Markdown, escaped, except the tags a Jira draft (contentFormat html) needs: an http(s) link and Jira's mention span.
const KEEP = /&lt;(a href="https?:\/\/[^"\s<>]*"|span data-type="mention" data-user-id="[\w:-]+"|\/a|\/span)&gt;/g;
export const rawHtml = (s) => esc(s).replace(KEEP, '<$1>');
export const PATH = /^(.+?)(?::(\d+)(?:-(\d+))?)?$/;
// The same text without the markup, for a label drawn by CSS.
export const plain = (text) => String(text ?? '').replace(/`|\*\*/g, '');
export const short = (q) => {
  q = q.replace(/\s+/g, ' ').trim();
  return q.length <= 100 ? q : q.slice(0, 60).replace(/\s+\S*$/, '') + ' … ' + q.slice(-30).replace(/^\S*\s+/, '');
};
