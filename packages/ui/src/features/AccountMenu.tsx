import { api } from '../api/client';
import type { User } from '../api/types';
import { Icon, type IconName } from '../shell/Icon';
import { Pop } from '../shell/Pop';
import { app, ask, enter, navigate, signOut, toast } from '../state/app';
import { useStore } from '../state/store';
import type { Secured } from './Security';

const mac = /Mac|iPhone|iPad/.test(navigator.userAgent);
const PLACES: [string, IconName, string, string?][] = [
  ['/app/settings', 'gear', 'Settings', mac ? '⌘ ,' : 'Ctrl ,'],
  ['/app/settings/usage', 'logs', 'Usage'],
  ['/app/planned', 'refresh', 'Planned tasks'],
  ['/app/plugins', 'plugin', 'Tool servers'],
  ['/app/guide', 'book', 'Guide & FAQs'],
  ['/app/computer', 'download', 'Editor and command line'],
  ['/app/models', 'cpu', 'Models and API keys'],
];
/** At this computer a profile without a lock opens by itself again, so signing out would do nothing. A phone has a session to end. */
export const canSignOut = (user: User | null) => user?.locked !== false || !['localhost', '127.0.0.1', '[::1]'].includes(location.hostname);
export const askToSignOut = () =>
  ask({ title: 'Sign out?', text: 'Your chats stay on your Mac.', ok: 'Sign out', run: signOut });

export async function saveEmail(email: string, put: Secured = api) {
  const updated = await put<User>('/api/profile/email', 'PUT', { email });
  await enter(updated);
  toast(`Profile linked to ${updated.email}`);
}
export const askForEmail = (run: (email: string) => void | Promise<void> = (email) => saveEmail(email)) =>
  ask({
    title: 'Set your email',
    text: 'All your chats, memory, settings, images, folders and GitHub access will be stored against this email profile on this computer.' + (app.get().user?.locked === false ? ' No password required.' : ''),
    ok: 'Save email',
    input: app.get().user?.email_set ? app.get().user?.email : '',
    run,
  });

/** At the foot of the sidebar: active local profile or signed-in account, and quick navigation. */
export function AccountMenu() {
  const user = useStore(app, (s) => s.user);
  const display = useStore(app, (s) => s.name);
  const emailSet = user?.email_set !== false;
  const leaves = canSignOut(user);
  const label = display || (emailSet ? user?.email.split('@')[0] : 'Local') || 'Local';
  const who = emailSet ? user?.email : 'Local profile (no email set)';

  return (
    <Pop
      className="account-menu"
      label="Account"
      face={
        <>
          <span className="avatar">{label.slice(0, 2).toUpperCase()}</span>
          <span className="grow">{label}</span>
          <Icon name="chevron" size="xs" />
        </>
      }
      panels={(close) => (
        <div className="pop-panel main" role="menu" aria-label="Account">
          <p className="who">{who}</p>
          {!emailSet && (
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                close();
                askForEmail();
              }}
            >
              <Icon name="shield" size="sm" />
              <span className="grow">Set email for this profile</span>
            </button>
          )}
          {PLACES.map(([to, icon, text, keys]) => (
            <button
              key={to}
              type="button"
              role="menuitem"
              onClick={() => {
                close();
                navigate(to);
              }}
            >
              <Icon name={icon} size="sm" />
              <span className="grow">{text}</span>
              {keys && <kbd aria-hidden="true">{keys}</kbd>}
            </button>
          ))}
          <hr />
          {leaves ? (
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                close();
                askToSignOut();
              }}
            >
              <Icon name="logout" size="sm" />
              <span className="grow">Sign out</span>
            </button>
          ) : (
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                close();
                navigate('/app/security');
              }}
            >
              <Icon name="shield" size="sm" />
              <span className="grow">Profiles &amp; optional lock</span>
            </button>
          )}
        </div>
      )}
    />
  );
}
