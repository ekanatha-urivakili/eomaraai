import { diagramAsJpeg, isDiagram } from '../markdown/draw';
import { ApiError, asMe } from '../api/client';
import { saveFile } from './util';

// A long answer as a document: its name, and saving it as Markdown or PDF.

const FENCE = /^ {0,3}(`{3,}|~{3,})[ \t]*([\w+#.-]*)[ \t]*\n([\s\S]*?)\n {0,3}\1[`~]*[ \t]*$/gm;
const norm = (s: string) => s.replace(/\r\n?/g, '\n');

export function titleOfDocument(text: string): string {
  let code = false;
  for (const line of norm(text).split('\n')) {
    if (/^ {0,3}(?:```|~~~)/.test(line)) code = !code;
    const heading = code ? null : /^#{1,3}\s+(.+?)\s*#*$/.exec(line);
    if (heading) return heading[1]!.replace(/[*_`]/g, '');
  }
  return 'Document';
}
export const fileNameOf = (title: string) => title.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').slice(0, 60).replace(/^-+|-+$/g, '') || 'document';
/** The first paragraph, for the card in the chat. */
export function leadOf(text: string): string {
  const lead = text.split(/\n{2,}/).map((p) => p.trim()).find((p) => p && !/^(#|```|\||[-*+] |\d+\. |!\[)/.test(p)) ?? '';
  return lead.length > 260 ? lead.slice(0, 260).trimEnd() + '…' : lead;
}
/** Puts a changed diagram in place of the old one, as the engine does for a saved chat. */
export function withDiagram(content: string, before: string, after: string): string {
  let done = false;
  const maxRun = [...after.matchAll(/`+/g)].reduce((m, r) => Math.max(m, r[0].length), 0);
  const fence = '`'.repeat(Math.max(3, maxRun + 1));
  return norm(content).replace(FENCE, (all, _ticks, _lang, code: string) => {
    if (done || code.trim() !== norm(before).trim()) return all;
    done = true;
    return `${fence}drawio\n${after}\n${fence}`;
  });
}

/** With a mouse, saving a document puts it into the downloads. On a phone the share sheet is the way to Files. */
export const saveDocument = (blob: Blob, name: string) => saveFile(blob, name, matchMedia('(pointer: coarse)').matches);
export const saveMarkdown = (text: string) => saveDocument(new Blob([text.trimEnd() + '\n'], { type: 'text/markdown' }), fileNameOf(titleOfDocument(text)) + '.md');

/** Draws the diagrams here, because only the page can, and lets the engine write the PDF. The note says what is missing in it. */
export async function makePdf(text: string, draw = diagramAsJpeg): Promise<{ blob: Blob; name: string; note: string }> {
  const clean = norm(text);
  const pictures: string[] = [];
  let failed = 0;
  let markdown = '';
  let last = 0;
  for (const m of clean.matchAll(FENCE)) {
    if (!isDiagram(m[2]!, m[3]!)) continue;
    markdown += clean.slice(last, m.index);
    last = m.index + m[0].length;
    try { const picture = await draw(m[3]!.trim()); markdown += `![Diagram](picture:${pictures.push(picture) - 1})`; }
    catch { failed++; markdown += m[0]; }
  }
  markdown += clean.slice(last);
  const title = titleOfDocument(clean);
  const resp = await fetch('/api/documents/pdf', { method: 'POST', credentials: 'same-origin', headers: { ...asMe(), 'Content-Type': 'application/json' }, body: JSON.stringify({ title, markdown, pictures }) });
  if (!resp.ok) throw new ApiError(((await resp.json().catch(() => null)) as { error?: string } | null)?.error ?? `HTTP ${resp.status}`, resp.status);
  const left = Number(resp.headers.get('x-left-out'));
  const note = [
    failed ? `${failed} diagram${failed > 1 ? 's' : ''} could not be drawn and ${failed > 1 ? 'are' : 'is'} in the PDF as text.` : '',
    left ? `${left} sign${left > 1 ? 's' : ''}, such as emoji, ${left > 1 ? 'are' : 'is'} not in the PDF.` : '',
  ].filter(Boolean).join(' ');
  return { blob: await resp.blob(), name: fileNameOf(title) + '.pdf', note };
}
