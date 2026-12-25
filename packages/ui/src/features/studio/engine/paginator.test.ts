import { describe, expect, it } from 'vitest';
import { contrastRatio, readableInk } from './contrast';
import { buildSlidesPdf, buildZip } from './exporter';
import { autoPaginateText } from './paginator';
import { parseRawText } from './parser';

describe('Carousel Studio parser & auto-paginator', () => {
  it('detects markdown headings, numbered steps, quotes, code, stats, comparisons and CTAs', () => {
    const sample = `# Launch Faster Locally

A practical guide for builders.

## 01. Pick Small Models
Fast 4B models draft outlines in seconds.

\`\`\`rust
fn main() { println!("hi"); }
\`\`\`

> "Simplicity is prerequisite for reliability." — Edsger Dijkstra

---
Old Way:
- Send code to cloud
- Wait in queues

New Way:
- Run on your own laptop
- Zero telemetry

---
87%
Teams prefer private local inference.

---
Save this post and follow for more tips!`;

    const blocks = parseRawText(sample);
    expect(blocks.map((b) => b.layout)).toEqual([
      'cover_hook',
      'numbered_step',
      'code_snippet',
      'quote_callout',
      'comparison_split',
      'big_stat',
      'cta_closing',
    ]);
    expect(blocks[1]?.eyebrow).toBe('01');
    expect(blocks[2]?.codeLang).toBe('rust');
    expect(blocks[3]?.quoteAuthor).toBe('Edsger Dijkstra');
    expect(blocks[4]?.leftLines).toEqual(['Send code to cloud', 'Wait in queues']);
    expect(blocks[4]?.rightLines).toEqual(['Run on your own laptop', 'Zero telemetry']);
    expect(blocks[5]?.stat).toBe('87%');
  });

  it('auto-paginates a long pasted article into multiple balanced slides without dropping words', () => {
    const para =
      'Local-first AI tools keep your notes, source code, and creative drafts entirely on your own computer while still giving you instant formatting and publishing workflows. ';
    const longText = `My Deep Dive Essay\n\n${para.repeat(10)}\n\n${para.repeat(8)}`;
    const slides = autoPaginateText(longText, 'portrait', 'balanced');
    expect(slides.length).toBeGreaterThanOrEqual(3);
    expect(slides[0]?.layout).toBe('cover_hook');
    const joined = slides.map((s) => `${s.title} ${s.lines.join(' ')}`).join(' ');
    expect(joined).toContain('Local-first AI tools');
    expect(joined).toContain('publishing workflows');
  });

  it('reflows slide count when switching density between airy and compact', () => {
    const text = '## Big Topic\n\n' + 'This sentence explains a clear idea with helpful concrete examples. '.repeat(24);
    const airy = autoPaginateText(text, 'square', 'airy');
    const compact = autoPaginateText(text, 'square', 'compact');
    expect(airy.length).toBeGreaterThanOrEqual(compact.length);
  });

  it('enforces WCAG AA contrast when picking readable ink', () => {
    expect(contrastRatio('#ffffff', '#000000')).toBeGreaterThan(20);
    expect(readableInk('#111827', '#1f2937')).toBe('#f8fafc');
    expect(readableInk('#ffffff', '#f8fafc')).toBe('#111827');
  });

  it('builds valid ZIP and multi-page PDF binaries with zero external dependencies', () => {
    const zip = buildZip([
      { name: 'slide-01.png', bytes: new Uint8Array([137, 80, 78, 71]) },
      { name: 'slide-02.png', bytes: new Uint8Array([137, 80, 78, 71, 13, 10]) },
    ]);
    // Local file header PK\x03\x04 and End of Central Directory PK\x05\x06
    expect(zip[0]).toBe(0x50);
    expect(zip[1]).toBe(0x4b);
    expect(zip[2]).toBe(0x03);
    expect(zip[3]).toBe(0x04);

    const pdf = buildSlidesPdf([
      { jpegBytes: new Uint8Array([0xff, 0xd8, 0xff, 0xd9]), width: 1080, height: 1350 },
      { jpegBytes: new Uint8Array([0xff, 0xd8, 0xff, 0xd9]), width: 1080, height: 1350 },
    ]);
    const header = new TextDecoder().decode(pdf.slice(0, 8));
    const tail = new TextDecoder().decode(pdf.slice(-16));
    expect(header).toBe('%PDF-1.4');
    expect(tail).toContain('%%EOF');
  });
});
