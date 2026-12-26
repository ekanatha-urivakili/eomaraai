import type { Fit, Sources } from './types';

export interface Reply { text: string; thinking: string; error: string; fit: Fit | null; savedId: string; running: boolean; document: boolean; step: Step | null; sources: Sources | null; searching: boolean; files: string }
/** Which part of a long document is being written. */
export interface Step { label: string; at: number; of: number }
export type Outcome = 'done' | 'cancelled' | 'error' | 'lost';
export interface StreamHandlers { change(reply: Reply): void; end(outcome: Outcome, reply: Reply): void }

/** What is done with the attached files before the answer starts. */
function reading(d?: Record<string, unknown>): string {
  if (d?.stage === 'reading') return `Reading page ${Number(d.at) || 1} of ${Number(d.of) || 1} of ${typeof d.name === 'string' ? d.name : 'the file'}…`;
  if (d?.stage === 'looking') return 'Looking at the colours and fonts…';
  if (d?.stage === 'reading_video') return 'Inspecting frames from your video…';
  if (d?.stage === 'fetching_web') return 'Reading the link you shared…';
  if (d?.stage === 'searching_web') return 'Searching the web…';
  return '';
}

/** Follows a reply. The browser reconnects by itself and names the last event it got. */
export function followStream(url: string, on: StreamHandlers, open: (url: string) => EventSource = (u) => new EventSource(u)): () => void {
  const reply: Reply = { text: '', thinking: '', error: '', fit: null, savedId: '', running: false, document: false, step: null, sources: null, searching: false, files: '' };
  const source = open(url);
  let live = true;
  const close = () => { live = false; source.close(); };
  const end = (outcome: Outcome) => { if (!live) return; close(); on.end(outcome, reply); };
  const listen = (name: string, fn: (data: Record<string, unknown>) => void) =>
    source.addEventListener(name, (e) => {
      if (!live) return;
      try { fn(JSON.parse((e as MessageEvent<string>).data)); }
      catch { reply.error = 'Received malformed stream data.'; end('error'); }
    });
  const text = (v: unknown) => (typeof v === 'string' ? v : '');
  const inner = (e: Record<string, unknown>) => (e.data ?? {}) as Record<string, unknown>;
  const saved = (d: Record<string, unknown>) => { reply.savedId = text((d.saved as Record<string, unknown> | undefined)?.message_id); };

  const step = (d?: Record<string, unknown>) => { reply.searching = d?.stage === 'searching'; reply.files = reading(d); if (d?.stage === 'writing') reply.step = { label: text(d.label), at: Number(d.at) || 0, of: Number(d.of) || 0 }; };

  // A snapshot replaces what came before. It has its fields at the top, unlike the other events.
  listen('snapshot', (e) => {
    reply.text = text(e.content); reply.thinking = text(e.thinking); reply.running = e.status === 'running'; reply.document = e.document === true;
    if (e.context) reply.fit = e.context as Fit;
    if (e.sources) reply.sources = e.sources as Sources;
    step(e.progress as Record<string, unknown> | undefined);
    on.change(reply);
  });
  listen('progress', (e) => {
    const d = inner(e);
    reply.running = true;
    step(d);
    on.change(reply);
  });
  listen('document', () => { reply.document = true; on.change(reply); });
  listen('sources', (e) => { reply.sources = inner(e) as unknown as Sources; on.change(reply); }); // once before the answer, and again with the check
  listen('context', (e) => { reply.fit = inner(e) as Fit; });
  listen('thinking', (e) => { reply.thinking += text(inner(e).delta); on.change(reply); });
  listen('token', (e) => { reply.text += text(inner(e).delta); on.change(reply); });
  listen('done', (e) => { saved(inner(e)); end('done'); });
  listen('cancelled', (e) => { saved(inner(e)); end('cancelled'); });
  // The gateway sends "error" events with data. The browser uses the same name, without data, for the connection.
  source.addEventListener('error', (e) => {
    const data = (e as MessageEvent<string>).data;
    if (data) {
      try { const d = inner(JSON.parse(data)); reply.error = text(d.error) || 'The reply failed.'; saved(d); }
      catch { reply.error = 'The reply failed.'; }
      end('error');
    }
    else if (source.readyState === 2) end('lost');
  });
  return close;
}

function pageRanges(pages: number[]): string {
  const runs: [number, number][] = [];
  for (const p of pages) {
    const last = runs.at(-1);
    if (last && p === last[1] + 1) last[1] = p; else runs.push([p, p]);
  }
  return runs.map(([a, b]) => (a === b ? a : `${a}–${b}`)).join(', ');
}

export function describeFit(fit: Fit): string {
  const parts = (fit.excerpts ?? []).map((x) => `${x.name} was excerpted to fit context${x.pages ? ` (pages ${pageRanges(x.pages)})` : ''}.`);
  if (fit.unread_files?.length) parts.push(`${fit.unread_files.join(', ')} did not fit.`);
  if (fit.unread_pages?.length) parts.push(`These pages are pictures that were not read: ${fit.unread_pages.join('; ')}. A model with vision can read them, up to 60 for each question.`);
  if (fit.unread_videos?.length) parts.push(`No model looked at ${fit.unread_videos.join(', ')}. That needs a model with vision, and ffmpeg.`);
  if (fit.unread_links?.length) parts.push(`Links that were not read: ${fit.unread_links.join('; ')}.`);
  if (fit.search_empty) parts.push('The web search brought nothing, so this answer comes from the model alone.');
  if (fit.dropped_messages) parts.push(`${fit.dropped_messages} oldest message(s) did not fit${fit.recalled_messages ? `; parts of ${fit.recalled_messages} earlier message(s) were looked up for this answer` : ''}.`);
  if (fit.shortened_messages) parts.push(`A long earlier message was shortened${fit.recalled_messages && !fit.dropped_messages ? ', and the parts that match were looked up for this answer' : ''}.`);
  const { memories = 0, past_chats: chats = [] } = fit;
  if (memories) parts.push(`Used ${memories} saved ${memories === 1 ? 'memory' : 'memories'}.`);
  if (chats.length) parts.push(`Looked at ${chats.map((c) => `“${c.title}”`).join(', ')}.`);
  return parts.join(' ');
}
