import { app, navigate, routeOf } from '../state/app';

/** The shortcuts of the app. A window that is open keeps the keyboard for itself. */
export function listenForKeys(): void {
  document.addEventListener('keydown', (e) => {
    if (e.altKey || e.defaultPrevented || app.get().phase !== 'ready' || document.querySelector('dialog[open]')) return;
    const key = e.key.toLowerCase();
    if (!(e.metaKey || e.ctrlKey)) { if (app.get().prefs.single_keys && !typing(e) && single(key)) e.preventDefault(); return; }
    if (e.shiftKey && key === 'o') navigate('/app/new');
    else if (!e.shiftKey && key === 'k') {
      if (!focusSearch()) { navigate('/app/'); requestAnimationFrame(focusSearch); }
    } else if (!e.shiftKey && key === 'u' && routeOf(app.get().path).tab === 'chats') document.querySelector<HTMLButtonElement>('.composer .attach')?.click();
    else if (!e.shiftKey && key === ',') navigate('/app/settings');
    else return;
    e.preventDefault();
  });
}
const typing = (e: KeyboardEvent) => e.isComposing || (e.target instanceof HTMLElement && !!e.target.closest('input, textarea, select, [contenteditable], [role="menu"]'));
/** One key alone, for who switched it on. A screen reader or speech control may use the same keys. */
function single(key: string): boolean {
  if (key === 'n') navigate('/app/new');
  else if (key === 's') { if (!focusSearch()) { navigate('/app/'); requestAnimationFrame(focusSearch); } }
  else if (key === '/' || key === 'm') {
    const go = () => (key === 'm' ? document.querySelector<HTMLElement>('[data-opens="model"]')?.click() : document.querySelector<HTMLElement>('.composer textarea')?.focus());
    if (routeOf(app.get().path).chat) go(); else { navigate('/app/new'); requestAnimationFrame(go); }
  } else if (key === '?') navigate('/app/settings/keyboard');
  else return false;
  return true;
}
function focusSearch(): boolean {
  const field = [...document.querySelectorAll<HTMLInputElement>('.chats .search input')].find((el) => el.offsetParent);
  field?.focus();
  return !!field;
}
