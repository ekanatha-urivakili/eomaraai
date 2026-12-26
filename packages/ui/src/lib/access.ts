import type { AgentRun } from '../api/types';

/** How long a permission lasts, in hours. The engine enforces the end. 0 is until it is removed. */
export const TIMES = [['1', 'For 1 hour'], ['8', 'For 8 hours'], ['24', 'For 1 day'], ['168', 'For 7 days'], ['720', 'For 30 days']] as const;
export const NO_END = ['0', 'Until I remove it'] as const;
export const USUAL = '8';

/** The time that is left, in words. Without an end, there are none. */
export function timeLeft(end: string | null | undefined, now = Date.now()): string {
  if (!end) return '';
  const minutes = Math.ceil((new Date(end).getTime() - now) / 60_000);
  if (!(minutes > 0)) return 'Ended';
  if (minutes < 60) return `${minutes} min left`;
  const hours = Math.floor(minutes / 60);
  if (hours < 48) return `${hours} h${minutes % 60 && hours < 10 ? ` ${minutes % 60} min` : ''} left`;
  return `${Math.floor(hours / 24)} days left`;
}

/** What an agent does right now, in one sentence. */
export function workingOn(run: AgentRun): string {
  const last = run.steps.at(-1);
  const does = last?.says || last?.tool || '';
  if (run.pending_approval?.question) return 'Waits for your answer to its question';
  if (run.state === 'awaiting_approval') return `Waits for your answer: ${does || run.pending_approval?.tool || ''}`;
  if (run.state === 'waiting') return 'Waits for its turn. Another task uses the local model, and two at once would both be slower';
  if (run.state === 'executing' && does) return does;
  if (run.state === 'thinking') return last ? `Reads the result and decides what comes next. Last: ${does}` : 'Reads your goal and decides how to start';
  return does;
}
