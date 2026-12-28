import { api } from '../api/client';
import type { User } from '../api/types';
import { app, ask, enter, signOut, toast } from '../state/app';
import type { Secured } from './Security';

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
