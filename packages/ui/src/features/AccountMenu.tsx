import { Icon, type IconName } from '../shell/Icon';
import { Pop } from '../shell/Pop';
import { app, ask, navigate, signOut } from '../state/app';
import { useStore } from '../state/store';

const mac = /Mac|iPhone|iPad/.test(navigator.userAgent);
const PLACES: [string, IconName, string, string?][] = [
  ['/app/settings', 'gear', 'Settings', mac ? '⌘ ,' : 'Ctrl ,'], ['/app/settings/usage', 'logs', 'Usage'], ['/app/planned', 'refresh', 'Planned tasks'], ['/app/plugins', 'plugin', 'Tool servers'],
  ['/app/guide', 'book', 'Guide & FAQs'], ['/app/computer', 'download', 'Editor and command line'], ['/app/models', 'cpu', 'Models and API keys'],
];
export const askToSignOut = () => ask({ title: 'Sign out?', text: 'Your chats stay on your Mac.', ok: 'Sign out', run: signOut });

/** At the foot of the sidebar: who is signed in, and the places that are not in the bar. */
export function AccountMenu() {
  const user = useStore(app, (s) => s.user);
  const name = useStore(app, (s) => s.name) || user?.email.split('@')[0] || '';
  return (
    <Pop className="account-menu" label="Account" face={<><span className="avatar">{(name || 'U').slice(0, 2).toUpperCase()}</span><span className="grow">{name}</span><Icon name="chevron" size="xs" /></>}
      panels={(close) => <div className="pop-panel main" role="menu" aria-label="Account">
        <p className="who">{user?.email}</p>
        {PLACES.map(([to, icon, label, keys]) => <button key={to} type="button" role="menuitem" onClick={() => { close(); navigate(to); }}><Icon name={icon} size="sm" /><span className="grow">{label}</span>{keys && <kbd aria-hidden="true">{keys}</kbd>}</button>)}
        <hr /><button type="button" role="menuitem" onClick={() => { close(); askToSignOut(); }}><Icon name="logout" size="sm" /><span className="grow">Sign out</span></button>
      </div>} />
  );
}
