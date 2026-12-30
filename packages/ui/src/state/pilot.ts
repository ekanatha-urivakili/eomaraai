import { api, messageOf } from '../api/client';
import type { PilotState } from '../api/types';
import { atThisComputer } from '../lib/pilot';
import { app, ask, beforeLeaving, navigate, routeOf, toast } from './app';
import { createStore } from './store';

// Whether Pilot is on, and how it was set. The page of Pilot, the settings, the sidebar and the bar on top show the same.

export interface PilotTask { id: string; goal: string; state: string; paused?: boolean }
interface State { pilot: PilotState | null; task: PilotTask | null; error: string }
export const pilotStore = createStore<State>({ pilot: null, task: null, error: '' });
beforeLeaving(() => pilotStore.set({ pilot: null, task: null, error: '' }));

const take = (got: { pilot: PilotState }) => pilotStore.set({ pilot: got.pilot, error: '' });
export async function loadPilot(): Promise<void> {
  const who = app.get().user?.id;
  try {
    const got = await api<{ pilot: PilotState }>('/api/pilot');
    if (app.get().user?.id === who) take(got);
  } catch (err) {
    if (app.get().user?.id === who) pilotStore.set({ error: messageOf(err) });
  }
}
export async function savePilot(b: Partial<PilotState>): Promise<boolean> {
  try { take(await api<{ pilot: PilotState }>('/api/pilot', 'PUT', b)); return true; } catch (err) { toast(messageOf(err)); return false; }
}
export async function pilotOff(): Promise<boolean> {
  try {
    take(await api<{ pilot: PilotState }>('/api/pilot', 'DELETE'));
    pilotStore.set({ task: null });
    toast('Pilot is off');
    return true;
  } catch (err) {
    toast(messageOf(err));
    return false;
  }
}
/** Real apps are switched on only with a clear yes, wherever the button stands. */
export const useReal = (run: () => Promise<void>) => ask({ title: 'Let Pilot use this computer?', text: 'It can then see the text in the windows of your apps and use them when you ask it to. It asks before it uses a new app and before risky steps. You can switch it off at any time, from every device.', ok: 'Switch on', run });

/** The switch in the sidebar and in the settings. It goes on with what was chosen last: the real apps, or the practice computer, and opens the live screen. */
export function switchPilot(on: boolean): void {
  if (!on) { void pilotOff(); return; }
  if (!atThisComputer()) { navigate('/app/pilot'); return; } // that page says where it can be switched on
  const start = async (practice: boolean) => {
    if (await savePilot({ on: true, practice })) {
      toast(practice ? 'Pilot is on, for the practice computer' : 'Pilot is on');
      if (routeOf(app.get().path).section !== 'small') navigate('/app/pilot/live');
    }
  };
  if (pilotStore.get().pilot?.practice) void start(true); else useReal(() => start(false));
}
/** Another device, the command line or the menu bar can have changed it. */
export async function glancePilot(): Promise<void> {
  const who = app.get().user?.id;
  const got = await api<{ on: boolean; task: PilotTask | null }>('/api/pilot?brief=1').catch(() => null);
  if (!got || app.get().user?.id !== who) return;
  const { task, pilot } = pilotStore.get();
  if (task?.id !== got.task?.id || task?.state !== got.task?.state || !!task?.paused !== !!got.task?.paused) pilotStore.set({ task: got.task });
  if (!pilot || pilot.on !== got.on) await loadPilot();
}
export async function stopPilot(): Promise<void> {
  const { task } = pilotStore.get();
  if (!task) return;
  try { await api(`/api/agent/runs/${task.id}/cancel`, 'POST'); pilotStore.set({ task: null }); toast('Pilot stopped'); } catch (err) { toast(messageOf(err)); }
}
