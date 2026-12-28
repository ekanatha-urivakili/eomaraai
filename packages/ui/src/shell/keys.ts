import { app, navigate, openDrawer, routeOf } from '../state/app';
import { tools } from '../state/chat';

/** The shortcuts of the app. A window that is open keeps the keyboard for itself. */
export function listenForKeys(): void {
  document.addEventListener('keydown', (e) => {
    if (e.altKey || e.defaultPrevented || app.get().phase !== 'ready' || document.querySelector('dialog[open]')) return;
    const key = e.key.toLowerCase();
    if (!(e.metaKey || e.ctrlKey)) { if (app.get().prefs.single_keys && !typing(e) && single(key)) e.preventDefault(); return; }
    if (e.shiftKey && key === 'o') navigate('/app/new');
    else if (!e.shiftKey && key === 'k') {
      search();
    } else if (!e.shiftKey && key === 'u' && document.querySelector('.composer')) document.querySelector<HTMLInputElement>('.composer input.attach')?.click();
    else if (!e.shiftKey && key === ',') navigate('/app/settings');
    else return;
    e.preventDefault();
  });
}
const typing = (e: KeyboardEvent) => e.isComposing || (e.target instanceof HTMLElement && !!e.target.closest('input, textarea, select, [contenteditable], [role="menu"]'));
/** One key alone, for who switched it on. A screen reader or speech control may use the same keys. */
function single(key: string): boolean {
  if (key === 'n') navigate('/app/new');
  else if (key === 's') search();
  else if (key === '/' || key === 'm') {
    const go = () => (key === 'm' ? document.querySelector<HTMLElement>('[data-opens="model"]')?.click() : document.querySelector<HTMLElement>('.composer textarea')?.focus());
    if (key === 'm') tools.set({ open: true }); // the menu of models is among them
    if (!routeOf(app.get().path).chat) navigate('/app/new');
    requestAnimationFrame(go);
  } else if (key === '?') navigate('/app/settings/keyboard');
  else return false;
  return true;
}
/** The search is in the sidebar, and on a narrow window in the menu that slides in. */
function search(): void {
  const field = () => [...document.querySelectorAll<HTMLInputElement>('.drawer-search input')].find((el) => el.offsetParent);
  if (field()) { field()!.focus(); return; }
  openDrawer();
  requestAnimationFrame(() => field()?.focus());
}
