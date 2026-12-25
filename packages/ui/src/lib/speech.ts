import { withoutPictures } from './util';

/** Whisper needs 16 kHz mono PCM. Made here, so that the server never has to decode a media format. */
export const RATE = 16_000;
export function encodeWav(pcm: Float32Array): { wav: ArrayBuffer; silent: boolean } {
  const view = new DataView(new ArrayBuffer(44 + pcm.length * 2));
  const text = (at: number, t: string) => { for (let i = 0; i < t.length; i++) view.setUint8(at + i, t.charCodeAt(i)); };
  text(0, 'RIFF'); view.setUint32(4, 36 + pcm.length * 2, true); text(8, 'WAVEfmt '); view.setUint32(16, 16, true);
  view.setUint16(20, 1, true); view.setUint16(22, 1, true); view.setUint32(24, RATE, true); view.setUint32(28, RATE * 2, true);
  view.setUint16(32, 2, true); view.setUint16(34, 16, true); text(36, 'data'); view.setUint32(40, pcm.length * 2, true);
  let peak = 0;
  pcm.forEach((v, i) => { peak = Math.max(peak, Math.abs(v)); view.setInt16(44 + i * 2, Math.max(-1, Math.min(1, v)) * 0x7fff, true); });
  return { wav: view.buffer, silent: peak < 0.01 };
}

/** Puts dictated words where the cursor is, with a space where one is missing. */
export function insertAt(text: string, at: number, words: string): { text: string; at: number } {
  const head = text.slice(0, at);
  const rest = text.slice(at);
  const added = (head && !/\s$/.test(head) ? ' ' : '') + words + (rest && !/^[\s.,;:!?)]/.test(rest) ? ' ' : '');
  return { text: head + added + rest, at: head.length + added.length };
}

/** What is read aloud of a reply: its words, without the signs of its markup, and without code. */
export function spoken(content: string): string {
  return withoutPictures(content, 'Picture.')
    .replace(/^(\s*)(```|~~~)[^\n]*\n[\s\S]*?(\n\s*\2[^\n]*|$(?![\s\S]))/gm, '$1Code block.')
    .replace(/^[ \t]*\|?[ \t:|-]*-{3}[ \t:|-]*\n?/gm, '') // the line below the head of a table, and rules
    .replace(/^[ \t]*\|(.*)\|[ \t]*$/gm, (_, row: string) => row.split('|').map((cell) => cell.trim()).filter(Boolean).join(', ') + '.')
    .replace(/\[([^\]\n]+)\]\([^)\s]*\)/g, '$1')
    .replace(/^ {0,3}(#{1,6}|>)[ \t]*/gm, '')
    .replace(/^[ \t]*[-*+][ \t]+/gm, '')
    .replace(/(\*\*|__|~~)(?=\S)([^\n]*?\S)\1/g, '$2')
    .replace(/(?<![\w*])\*(?=\S)([^*\n]*?\S)\*(?![\w*])/g, '$1')
    .replace(/`([^`\n]+)`/g, '$1')
    .replace(/\n{2,}/g, '\n').trim();
}

/** A long text stops in some browsers, so it is spoken in parts that end where a sentence does. */
export function parts(text: string, most = 220): string[] {
  const out: string[] = [];
  for (const line of text.split('\n')) {
    let now = '';
    for (const sentence of line.match(/[^.!?。！？]+[.!?。！？]*\s*|[.!?。！？]+\s*/g) ?? []) {
      if (now && now.length + sentence.length > most) { out.push(now.trim()); now = ''; }
      now += sentence;
    }
    if (now.trim()) out.push(now.trim());
  }
  return out;
}

/** The marks of sources, such as [1], are for the eyes. */
export const withoutMarks = (text: string) => text.replace(/\s?\[\d{1,2}(?:\s*[,;]\s*\d{1,2})*\](?!\()/g, '');

/** Notices when somebody has finished speaking. How loud a room is differs, so it compares with the quietest it heard. */
export class Quiet {
  floor = 1; // goes to the next one, so that it knows the room from the start
  private spoke = 0; // how long somebody was loud
  private last = 0; // when that was
  private before = 0;
  constructor(private readonly pause = 1300, private readonly most = 9000, floor = 1) { this.floor = floor; }
  /** Whether somebody has begun to speak. */
  get begun(): boolean { return this.spoke > 160; }
  hear(level: number, ms: number): 'ended' | 'nobody' | '' {
    const step = ms - this.before;
    this.before = ms;
    if (ms > 150) this.floor = Math.min(this.floor, Math.max(level, 0.0015)); // a microphone starts with silence
    if (level > Math.max(this.floor * 3.5, 0.008)) { this.spoke += step; this.last = ms; }
    if (this.spoke > 160) return ms - this.last > this.pause ? 'ended' : '';
    return ms > this.most ? 'nobody' : '';
  }
}
