import { api } from '../api/client';
import type { Note } from '../api/types';
import { readStored, store as keep } from '../lib/util';
import { isQuiet } from '../lib/wellbeing';
import { app, navigate } from './app';
import { afterReply, chat } from './chat';
import { createStore } from './store';
import { refreshNeeds, watchNeeds } from './team';

// Alerts of this device: a banner of the system while the app is in the background, and a sound. They have titles only,
// and never the text of an answer, because a banner can be read on a locked screen.

export const device = createStore<{ banners: boolean; sound: boolean }>({ banners: false, sound: false, ...readStored('eai.alerts', {}) });
const save = () => keep('eai.alerts', device.get());
export const bannersHere = () => 'Notification' in window;

export async function setBanners(on: boolean): Promise<string> {
  if (on) {
    if (!bannersHere()) return 'This browser has no banners. On an iPhone, add the app to the Home Screen first.';
    if (await Notification.requestPermission() !== 'granted') return 'Banners are blocked. Allow them for this address in the browser, and in the settings of this device.';
  }
  device.set({ banners: on });
  save();
  return '';
}
export const setSound = (sound: boolean) => { device.set({ sound }); save(); if (sound) chime(); };

let audioCtx: AudioContext | null = null;
/** Two short tones, made here, so that no file has to be loaded. */
export function chime(): void {
  try {
    if (!audioCtx || audioCtx.state === 'closed') audioCtx = new AudioContext();
    const audio = audioCtx;
    if (audio.state === 'suspended') void audio.resume().catch(() => undefined);
    if (audio.state !== 'running') return;
    [660, 880].forEach((pitch, i) => {
      const [tone, level, at] = [audio.createOscillator(), audio.createGain(), audio.currentTime + i * 0.14];
      tone.frequency.value = pitch;
      level.gain.setValueAtTime(0.0001, at);
      level.gain.exponentialRampToValueAtTime(0.12, at + 0.02);
      level.gain.exponentialRampToValueAtTime(0.0001, at + 0.22);
      tone.connect(level).connect(audio.destination);
      tone.start(at); tone.stop(at + 0.24);
    });
  } catch { /* no sound on this device */ }
}

async function tell(title: string, body: string, path: string): Promise<void> {
  if (isQuiet(app.get().wellbeing, new Date())) return;
  if (device.get().sound) chime();
  if (!device.get().banners || !document.hidden || !bannersHere() || Notification.permission !== 'granted') return;
  const worker = await navigator.serviceWorker?.getRegistration('/app/').catch(() => undefined);
  try {
    if (worker?.active) await worker.showNotification(title, { body, tag: path, icon: '/app/icons/icon-192.png', data: { path } }); // the only way on a phone
    else new Notification(title, { body, tag: path }).onclick = () => { window.focus(); navigate(path); };
  } catch { /* the system refused it */ }
}

const PLACES: Record<string, string> = { jobs: '/app/jobs', agent_run: '/app/agents', review: '/app/code-review', team: '/app/agents/team' };
/** A note about a team opens that team. */
export const placeOf = (n: Pick<Note, 'resource_type' | 'resource_id'>) => (n.resource_type === 'team' && n.resource_id ? `/app/agents/team/${n.resource_id}` : PLACES[n.resource_type ?? ''] ?? '/app/dot');
let known: Set<string> | null = null;
let user = '';
async function look(): Promise<void> {
  const { phase, user: who } = app.get();
  if (phase !== 'ready' || !who) { known = null; return; }
  if (!device.get().banners && !device.get().sound) return;
  const all = await api<{ notifications: Note[] | null; unread: number }>('/api/notifications').catch(() => null);
  if (!all || app.get().user?.id !== who.id) return;
  const unread = (all.notifications ?? []).filter((n) => !n.read_at);
  app.set({ unread: all.unread });
  const fresh = known && user === who.id ? unread.filter((n) => !known!.has(n.id)) : []; // what was there before is not news
  known = new Set(unread.map((n) => n.id));
  user = who.id;
  if (fresh[0]) await tell(fresh.length > 1 ? `${fresh.length} new notes` : fresh[0].title, fresh.length > 1 ? fresh.map((n) => n.title).join('\n') : '', placeOf(fresh[0]));
}

export function startAlerts(): void {
  setInterval(() => void look(), 15_000);
  watchNeeds();
  void refreshNeeds();
  navigator.serviceWorker?.addEventListener('message', (e) => {
    const data = e.data as { type?: string; path?: unknown } | null;
    if (data?.type === 'navigate' && typeof data.path === 'string' && data.path.startsWith('/app/')) navigate(data.path);
  });
  afterReply(() => {
    const { conv, temporary } = chat.get();
    if (document.hidden && app.get().notifications.completion_toasts) void tell('The reply is ready', temporary ? '' : conv?.title ?? '', conv ? '/app/c/' + conv.id : '/app/');
  });
}
