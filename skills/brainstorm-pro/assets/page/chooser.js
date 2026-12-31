import { btnCls, el, kbd, modal } from './dom.js';
import { say } from './fab.js';
import { cancelWaiting, uploadsRunning, whenUploaded } from './images.js';
import { keyName } from './keys.js';
import { t } from './i18n.js';

// The review page's send chooser: with notes, every send asks Approve or Revise (the dialog takes D and S itself; autofocus on its box means Enter picks nothing).
// `count()` is the number of notes, `send(decision)` sends them, `busy()` is true while a send is running. Returns submit(decision), what the buttons and keys call.
export const sendChooser = ({ count, send, busy }) => {
  const title = el('span', { class: 'text-[18px] font-semibold text-strong' });
  const choose = (decision) => { dialog.close(); send(decision); };
  const dialog = modal('max-w-sm grid gap-3', title,
    el('div', { class: 'flex gap-2' },
      el('button', { type: 'button', class: btnCls('primary'), onclick: () => choose('Approve') }, t('chooserApprove'), kbd('D', 'kbd-xs')),
      el('button', { type: 'button', class: btnCls(), onclick: () => choose('Revise') }, t('chooserRevise'), kbd('S', 'kbd-xs'))),
    el('span', { class: 'text-[15px] text-muted', text: t('chooserExplain') }));
  dialog.firstElementChild.setAttribute('tabindex', '-1');
  dialog.firstElementChild.setAttribute('autofocus', '');
  dialog.addEventListener('keydown', (e) => {
    const k = keyName(e);
    if (k !== 'd' && k !== 's') return;
    e.preventDefault();
    choose(k === 'd' ? 'Approve' : 'Revise');
  });
  document.body.append(dialog);
  const submit = (decision) => {
    if (busy()) return;
    const n = count();
    if (n) {
      // The decision is being picked again: the one waiting for an upload must not go.
      cancelWaiting();
      title.textContent = t('chooserTitle', n);
      dialog.showModal();
    // A photo still on its way may be the first note, so look again once it is there.
    } else if (uploadsRunning()) whenUploaded(() => submit(decision));
    else if (decision === 'Approve') send('Approve');
    else say('warn', t('chooserEmpty'));
  };
  return submit;
};
