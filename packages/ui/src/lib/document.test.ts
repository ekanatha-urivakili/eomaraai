import { afterEach, expect, it, vi } from 'vitest';
import { fileNameOf, leadOf, makePdf, titleOfDocument, withDiagram } from './document';

const DOC = '# Shop *platform*\n\nSmall services.\n\n```mermaid\nflowchart TB\n  a --> b\n```\n\n```rust\n# no title\n```\n\n```mermaid\nsequenceDiagram\n  a->>b: x\n```\n\nEnd.';
afterEach(() => vi.unstubAllGlobals());

it('names a document', () => {
  expect(titleOfDocument(DOC)).toBe('Shop platform');
  expect(titleOfDocument('```sh\n# a comment\n```\ntext')).toBe('Document');
  expect(fileNameOf('Shop: Größe & more!')).toBe('shop-größe-more');
  expect(fileNameOf('***')).toBe('document');
  expect(leadOf(DOC)).toBe('Small services.');
});

it('puts a changed diagram in place of the old one, and only that', () => {
  const now = withDiagram(DOC, 'flowchart TB\n  a --> b', '<mxfile>$&</mxfile>');
  expect(now).toContain('```drawio\n<mxfile>$&</mxfile>\n```');
  expect(now).toContain('sequenceDiagram');
  expect(withDiagram(DOC, 'something else', 'x')).toBe(DOC);
  // CRLF and embedded triple backticks stay intact without breaking the fence.
  const crlf = DOC.replace(/\n/g, '\r\n');
  const safe = withDiagram(crlf, 'flowchart TB\n  a --> b', '<mxfile>```</mxfile>');
  expect(safe).toContain('````drawio\n<mxfile>```</mxfile>\n````');
});

it('sends the diagrams of a PDF as pictures, and keeps the text of one that cannot be drawn', async () => {
  const sent = vi.fn(async (_url: string, _init: RequestInit) => new Response('%PDF-', { headers: { 'x-left-out': '2' } }));
  vi.stubGlobal('fetch', sent);
  const pdf = await makePdf(DOC, async (code) => { if (code.startsWith('sequence')) throw new Error('no'); return 'data:image/jpeg;base64,AA=='; });
  const body = JSON.parse(sent.mock.calls[0]![1].body as string);
  expect(body.pictures).toEqual(['data:image/jpeg;base64,AA==']);
  expect(body.markdown).toContain('Small services.\n\n![Diagram](picture:0)\n\n```rust');
  expect(body.markdown).toContain('sequenceDiagram');
  expect(pdf.name).toBe('shop-platform.pdf');
  expect(pdf.note).toBe('1 diagram could not be drawn and is in the PDF as text. 2 signs, such as emoji, are not in the PDF.');
});
