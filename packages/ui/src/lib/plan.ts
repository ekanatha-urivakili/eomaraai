import type { ElicitField, PlanStep } from '../api/types';

/** Builds the JSON object sent back for an MCP elicitation form, or null if invalid/incomplete. */
export function buildElicitPayload(fields: ElicitField[], values: Record<string, string | boolean>): Record<string, unknown> | null {
  const out: Record<string, unknown> = {};
  for (const f of fields) {
    const raw = values[f.name];
    if (f.kind === 'boolean') {
      out[f.name] = Boolean(raw);
      continue;
    }
    const str = typeof raw === 'string' ? raw.trim() : '';
    if (!str) {
      if (f.required) return null;
      continue;
    }
    if (f.kind === 'integer' || f.kind === 'number') {
      const n = Number(str);
      if (!Number.isFinite(n) || (f.kind === 'integer' && !Number.isInteger(n))) return null;
      out[f.name] = n;
    } else {
      out[f.name] = str;
    }
  }
  return out;
}

export const STATE_WORDS: Record<PlanStep['state'], string> = { todo: 'to do', doing: 'in work', done: 'done', dropped: 'not needed' };

/** How far a plan is. A step that turned out to be unnecessary does not count. */
export function doneOf(plan: PlanStep[]): string {
  const left = plan.filter((p) => p.state !== 'dropped');
  return `${left.filter((p) => p.state === 'done').length} of ${left.length} done`;
}

/** The limits for the tokens of one task. Empty is without a limit. */
export const LIMITS = [['', 'No limit'], ['20000', '20,000 tokens'], ['100000', '100,000 tokens'], ['500000', '500,000 tokens'], ['2000000', '2 million tokens']] as const;

/** What a task has used, beside its limit when there is one. */
export function tokensOf(run: { input_tokens?: number; output_tokens?: number; token_limit?: number }): string {
  const used = (run.input_tokens ?? 0) + (run.output_tokens ?? 0);
  if (!used) return '';
  const say = (n: number) => n.toLocaleString('en-GB');
  return run.token_limit ? `${say(used)} of ${say(run.token_limit)} tokens` : `${say(used)} tokens`;
}
