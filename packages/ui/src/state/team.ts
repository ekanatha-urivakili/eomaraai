import { useCallback, useEffect, useRef, useState } from 'react';
import { ApiError, api, messageOf } from '../api/client';
import { app, beforeLeaving } from './app';
import { createStore } from './store';

// ---- What the engine sends ----

export interface Point { kind: 'point'; text: string; state: 'met' | 'not met' | 'unclear'; place: string; why: string; repair: string }
export interface Tests { kind: 'tests'; ok: boolean; known: boolean; text: string; output: string; together?: boolean }
export type Check = Point | Tests | { kind: 'case'; place: string; why: string; repair: string } | { kind: 'cut' | 'allowed' };
export interface FileChange { path: string; state: string; added: number; removed: number }
export interface TeamNote { id: number; text: string; from: number | null; read: boolean; time: string }
export type Column = 'needs' | 'working' | 'todo' | 'later' | 'done' | 'left out';
export interface Card {
  id: string; n: number; title: string; detail: string; role: string; role_name: string; model: string; own_model: string | null; cloud: boolean; effort: string | null;
  paths: string[]; points: string[]; needs: number[]; round: number | null; column: Column; state: string; why: string | null; why_code: string | null; says: string;
  run_id: string | null; steps: number; tries: number; tokens: number | null; quiet_since: string | null; asks: unknown; files: FileChange[]; checks: Check[];
  note: string | null; remark: string | null; tainted: boolean; digest: string | null; also: number[]; fixes: number; notes: TeamNote[];
}
export interface TeamOptions {
  model: string; usual: string; effort: string | null; mode: 'ask' | 'edits' | 'auto'; at_once: number; minutes: number | null; unsaved: boolean; look: boolean; strict: boolean; web: boolean;
  tests: string[]; tests_at_start: string | null; second: boolean; one_test: boolean; things: string[]; bring: string[]; points: string[]; no_limit: boolean;
}
export type PassState = 'queued' | 'running' | 'clear' | 'findings' | 'partial' | 'failed' | 'skipped' | 'canceled';
export interface Pass { id: string; pass: string; name: string; n: number; chosen: string | null; state: PassState; why: string | null; coverage: { read?: string[]; left?: string[]; unread?: string[]; binary?: string[]; deleted?: string[]; dropped?: number; raw?: string }; points: Point[]; facts: string[]; findings: number }
export interface Review { id: string; source: string; base_tree?: string; target_tree?: string; preset: string; model: string; state: 'running' | 'finished' | 'canceled'; created_at: string; stale: boolean; findings: number; passes: Pass[]; found?: Finding[] }
export interface Finding { id: string; pass: string; severity: string; title: string; claim: string; remedy: string; path: string; line: number; side?: 'old' | 'new'; quote: string; same_as: string | null; card_n: number | null }
export type TeamState = 'planning' | 'failed' | 'ready' | 'running' | 'paused' | 'stopped' | 'finished' | 'taken';
export interface Team {
  id: string; name: string; goal: string; kind: string; state: TeamState; why: string | null; why_code: string | null; folder: { path: string; name: string }; options: TeamOptions; rev: number; round: number;
  says: string; done: number; all: number; needs_you: number; places: { used: number; of: number; local: boolean; cloud: boolean }; tokens: { used: number; most: number | null }; ends_at: string | null;
  changed: boolean; digest: string | null; cards: Card[]; events: { id: number; kind: string; text: string; time: string; n: number | null }[]; reviews: Review[];
  rounds: { round: number; goal: string; outcomes: { n: number; title: string; state: string; files: number }[]; tokens_used: number; ended_at: string }[]; held: string[]; mark: string;
}
export interface SmallTeam { id: string; name: string; goal: string; kind: string; state: TeamState; says: string; folder: string; done: number; all: number; needs_you: number; updated_at: string }
export interface Kind { id: string; name: string; about: string }
export interface Ready {
  ready: boolean; findings: { code: string; stops: boolean; text: string; fix: string | null; team?: string }[]; unsaved?: number; secrets?: string[]; files?: { count: number; some: string[] };
  tests?: string | null; bring?: string[]; cloud?: boolean; model?: string | null; mode?: string; sandboxed?: boolean;
}
/** What an agent does this second. text only for the task that is open. */
export interface Pulse { what: string; chars: number; quiet: string | null; text?: string }

// ---- What waits for the person ----

export interface Waiting { team: string | null; team_name: string | null; card: number | null; title: string; says: string | null; since: string; run: string | null }
export interface Paused { team: string; team_name: string; says: string | null; why_code: string; since: string }
export const needs = createStore<{ count: number; items: Waiting[]; teams: Paused[] }>({ count: 0, items: [], teams: [] });
beforeLeaving(() => needs.set({ count: 0, items: [], teams: [] }));
export async function refreshNeeds(): Promise<void> {
  const who = app.get().user?.id;
  if (app.get().phase !== 'ready' || !who) return;
  const got = await api<{ count: number; items: Waiting[]; teams: Paused[] }>('/api/needs-you').catch(() => null);
  if (!got || app.get().user?.id !== who || JSON.stringify(got) === JSON.stringify(needs.get())) return;
  needs.set(got);
}
/** Asks more often while the page is seen. */
export function watchNeeds(): void {
  let beats = 0;
  setInterval(() => { beats += 1; if (!document.hidden || beats % 6 === 0) void refreshNeeds(); }, 5000);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) void refreshNeeds(); });
}

// ---- One team ----

const busy = (t: Team) => t.state === 'planning' || t.state === 'running' || t.cards.some((c) => c.column === 'working') || t.reviews.some((r) => r.state === 'running');
/** How long until the page asks again, in milliseconds. A page that nobody sees asks seldom. */
export const pause = (t: Team | null, hidden: boolean) => (hidden ? 10_000 : !t || busy(t) ? 1200 : 5000);

export interface Open { team: Team | null; live: Record<string, Pulse>; error: string; gone: boolean; set(t: Team): void; reload(): void }
/** The board of a team, asked for again and again. Only a new board is sent whole. open: the task whose words are shown. */
export function useTeam(id: string, open: number): Open {
  const [team, setTeam] = useState<Team | null>(null);
  const [live, setLive] = useState<Record<string, Pulse>>({});
  const [error, setError] = useState('');
  const [gone, setGone] = useState(false);
  const now = useRef<Team | null>(null);
  const turn = useRef(0);
  const [again, setAgain] = useState(0);
  const put = useCallback((t: Team) => { turn.current += 1; now.current = t; setTeam(t); void refreshNeeds(); }, []);
  useEffect(() => {
    let over = false;
    let timer = 0;
    let inFlight = false;
    let rerun = false;
    if (now.current?.id !== id) { now.current = null; setTeam(null); setLive({}); setError(''); setGone(false); }
    const ask = async () => {
      if (inFlight) { rerun = true; return; }
      inFlight = true;
      clearTimeout(timer);
      const mine = turn.current;
      try {
        const got = await api<(Team | { same: true }) & { live?: Record<string, Pulse> }>(`/api/teams/${id}?live=${open}${now.current ? `&since=${now.current.mark}` : ''}`);
        if (over) return;
        setLive(got.live ?? {});
        setError('');
        // An answer to an action that came meanwhile is newer than this one.
        if (!('same' in got) && mine === turn.current) { now.current = got; setTeam(got); void refreshNeeds(); }
      } catch (err) {
        if (over) return;
        if (err instanceof ApiError && err.status === 404) { setGone(true); return; }
        setError(messageOf(err));
      } finally {
        inFlight = false;
      }
      if (over) return;
      if (rerun) { rerun = false; void ask(); return; }
      clearTimeout(timer);
      timer = window.setTimeout(ask, pause(now.current, document.hidden));
    };
    const seen = () => { if (!document.hidden) { clearTimeout(timer); void ask(); } };
    document.addEventListener('visibilitychange', seen);
    void ask();
    return () => { over = true; clearTimeout(timer); document.removeEventListener('visibilitychange', seen); };
  }, [id, open, again]);
  return { team, live, error, gone, set: put, reload: () => setAgain((n) => n + 1) };
}

// ---- Words ----

export const STATES: Record<TeamState, string> = { planning: 'Makes a plan', failed: 'No plan', ready: 'Ready to start', running: 'Works', paused: 'Paused', stopped: 'Stopped', finished: 'Finished', taken: 'In your folder' };
export const plural = (n: number, one: string, many = one + 's') => `${n} ${n === 1 ? one : many}`;
export const tokens = (n: number) => (n < 10_000 ? n.toLocaleString('en') : n < 1_000_000 ? `${Math.round(n / 1000)},000` : `${(n / 1_000_000).toFixed(1)} million`);
export const clock = (iso: string) => { const d = new Date(iso); return Number.isNaN(d.getTime()) ? '' : d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }); };
/** What a team may do without a question, in one line. */
export const MODES = [
  ['auto', 'Auto', 'Changes and commands run without a question, in the copies and without network. Your folder is not touched.'],
  ['edits', 'Accept edits', 'Changes run without a question, in the copies. Commands ask you first.'],
  ['ask', 'Ask first', 'Each change and each command asks you first.'],
] as const;

export type Act = 'accept' | 'whole' | 'back' | 'retry' | 'keep' | 'drop' | 'stop' | 'allow_tests' | 'team' | 'models';
/** The buttons that solve a problem, the best one first. */
export function solutions(c: Pick<Card, 'state' | 'why_code' | 'column' | 'files' | 'digest'>): [Act, string][] {
  if (c.state === 'review') {
    if (c.why_code === 'tests_ask') return [['allow_tests', 'Run the tests'], ['back', 'Say what to do'], ['drop', 'Leave it out']];
    const good: [Act, string] = ['accept', ['tests', 'points', 'unclear'].includes(c.why_code ?? '') ? 'Take it as it is' : 'It is good'];
    return [good, ['back', 'Say what to do'], ['drop', 'Leave it out']];
  }
  if (c.state !== 'stuck') return [];
  const say: [Act, string] = ['back', 'Say what to do'], drop: [Act, string] = ['drop', 'Leave it out'];
  switch (c.why_code) {
    case 'conflict': return [['retry', 'Try again'], ['whole', 'Keep this version'], drop];
    case 'needs': return [['retry', 'Start it anyway'], drop];
    case 'steps': return [['keep', 'Go on with more steps'], say, drop];
    case 'loop': return [['retry', 'Try again'], ['models', 'Another model'], say, drop];
    default: return [['retry', 'Try again'], ['keep', 'Go on where it was'], say, drop];
  }
}
/** The button that solves what stopped a whole team, besides going on. */
export function wayOut(code: string | null): { text: string; to?: string } | null {
  switch (code) {
    case 'provider_key': return { text: 'Open the keys', to: '/app/models' };
    case 'ollama_down': case 'model_missing': case 'model_off': return { text: 'Look at the models', to: '/app/models' };
    case 'expired': return { text: 'Allow for 8 hours' };
    case 'read_only': return { text: 'Allow changes' };
    case 'cloud_locked': return { text: 'Allow cloud models' };
    case 'tokens': return { text: 'Allow 1 million more tokens' };
    case 'tests_before': return { text: 'Go on without tests' };
    default: return null;
  }
}
