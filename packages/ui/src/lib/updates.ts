import type { UpdateState } from '../api/types';

/** What an update does at this moment, in words. Empty while nothing goes on. */
export function doing(u: Pick<UpdateState, 'step' | 'percent'>): string {
  if (u.step === 'loading') return `Downloading… ${u.percent}%`;
  if (u.step === 'waiting') return 'Ready. It waits until the work that is running has ended.';
  if (u.step === 'installing') return 'Installing. The app closes and opens again by itself.';
  return '';
}
/** Whether the line above every page is shown. “Later” hides one version, not the next one. */
export const announces = (u: UpdateState | null, later: string) => !!u && u.newer && (u.step !== 'idle' || !!u.error || u.latest !== later);
