// Diagrams are drawn by the page at /app/diagrams/, in a hidden frame that has no origin, no session and no network.
// What comes back is only ever used as the source of an <img>, where nothing in it can run.

export interface Drawing { src: string; file: string } // file: for draw.io
interface Frame { to: Window; close(): void }
interface Answer { id?: number; ready?: boolean; svg?: string; file?: string; error?: string }

const WAIT = 10_000;
const LOAD = 60_000; // the viewer has 1.8 MB, and a phone may be on a slow connection
const KEEP = 60;
const drawn = new Map<string, Drawing>();
const waiting = new Map<number, (answer: Answer) => void>();
let frame: Promise<Frame> | null = null;
let last = 0;

export const isDiagram = (lang: string, code: string) =>
  /^mermaid$/i.test(lang) || (/^(drawio|xml)$/i.test(lang) && /^\s*<(mxfile|mxGraphModel)[\s>]/.test(code));

const late = (what: string, wait = WAIT) => new Promise<never>((_, reject) => setTimeout(() => reject(new Error(what)), wait));

function openFrame(): Promise<Frame> {
  const el = document.createElement('iframe');
  el.setAttribute('sandbox', 'allow-scripts');
  el.setAttribute('aria-hidden', 'true');
  el.tabIndex = -1;
  el.title = 'Draws diagrams';
  el.className = 'diagram-frame';
  el.src = '/app/diagrams/index.html';
  let hear: (e: MessageEvent<Answer>) => void;
  // A frame that does not answer is given up, and the next diagram tries again. This closes only this one: a drawing
  // that is late must not close the frame that replaced it.
  const close = () => { removeEventListener('message', hear); el.remove(); if (frame === opened) frame = null; };
  const ready = new Promise<Frame>((resolve, reject) => {
    hear = (e) => {
      if (e.source !== el.contentWindow || !e.data || typeof e.data !== 'object') return;
      if (e.data.ready === true) resolve({ to: el.contentWindow!, close });
      else if (e.data.ready === false) reject(new Error('the diagram viewer is not part of this build'));
      else if (e.data.id !== undefined) waiting.get(e.data.id)?.(e.data);
    };
    addEventListener('message', hear);
  });
  document.body.append(el);
  const opened = Promise.race([ready, late('the diagram viewer did not load', LOAD)]).catch((err) => { close(); throw err; });
  return opened;
}

/** The picture of a diagram that was drawn before. */
export const drawnBefore = (code: string) => drawn.get(code);

async function request(code: string, plain: boolean): Promise<Drawing> {
  const { to, close } = await (frame ??= openFrame());
  const id = ++last;
  const answer = await Promise.race([
    new Promise<Answer>((resolve) => { waiting.set(id, resolve); to.postMessage({ id, code, plain }, '*'); }), // a page without an origin cannot be named
    late('drawing took too long'),
  ]).catch((err) => { close(); throw err; }).finally(() => waiting.delete(id));
  if (!answer.svg) throw new Error(answer.error || 'the diagram could not be read');
  const bytes = new TextEncoder().encode(answer.svg);
  return { src: 'data:image/svg+xml;base64,' + btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join('')), file: answer.file ?? '' };
}

export async function drawDiagram(code: string): Promise<Drawing> {
  const known = drawn.get(code);
  if (known) return known;
  const drawing = await request(code, false);
  drawn.set(code, drawing);
  if (drawn.size > KEEP) drawn.delete(drawn.keys().next().value!);
  return drawing;
}

const JPEG = 0.9;
/** The same picture as a JPEG, for a PDF. Its text is plain SVG text, because Safari does not hand out a picture with HTML in it. */
export async function diagramAsJpeg(code: string): Promise<string> {
  const { src } = await request(code, true);
  const img = new Image();
  img.src = src;
  await img.decode();
  const scale = Math.min(2, 4000 / Math.max(img.naturalWidth, img.naturalHeight, 1)); // twice the size, so that it is sharp in print
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(img.naturalWidth * scale));
  canvas.height = Math.max(1, Math.round(img.naturalHeight * scale));
  const g = canvas.getContext('2d')!;
  g.fillStyle = '#ffffff';
  g.fillRect(0, 0, canvas.width, canvas.height);
  g.drawImage(img, 0, 0, canvas.width, canvas.height);
  return canvas.toDataURL('image/jpeg', JPEG);
}
