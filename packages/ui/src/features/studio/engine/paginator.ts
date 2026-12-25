import { parseRawText, type SemanticBlock } from './parser';
import { FORMATS } from './themes';
import type { Density, FormatId, Slide } from './types';

export type MeasureFn = (text: string, fontPx: number, bold: boolean) => number;

/** Approximate width estimator used in headless/test environments when Canvas 2D is unavailable. */
export const estimateWidth: MeasureFn = (text, fontPx, bold) => {
  const factor = bold ? 0.58 : 0.53;
  return text.length * fontPx * factor;
};

/** Creates a browser-backed measureText function using a reusable offscreen canvas. */
export function createCanvasMeasurer(fontFamily: string): MeasureFn {
  if (typeof document === 'undefined') return estimateWidth;
  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d');
  if (!ctx) return estimateWidth;
  return (text, fontPx, bold) => {
    ctx.font = `${bold ? '700 ' : ''}${fontPx}px ${fontFamily}`;
    return ctx.measureText(text).width;
  };
}

export function wrapLines(text: string, maxWidth: number, fontPx: number, bold: boolean, measure: MeasureFn): string[] {
  const out: string[] = [];
  for (const para of text.split('\n')) {
    const trimmed = para.trim();
    if (!trimmed) {
      out.push('');
      continue;
    }
    const words = trimmed.split(/\s+/);
    let line = '';
    for (const word of words) {
      const next = line ? `${line} ${word}` : word;
      if (line && measure(next, fontPx, bold) > maxWidth) {
        out.push(line);
        line = word;
      } else {
        line = next;
      }
    }
    if (line) out.push(line);
  }
  return out;
}

interface Budget {
  width: number;
  height: number;
  titlePx: number;
  bodyPx: number;
  maxBodyLines: number;
}

function budgetFor(format: FormatId, density: Density): Budget {
  const spec = FORMATS[format];
  const padX = Math.round(spec.width * 0.09);
  const safeW = spec.width - padX * 2;
  const safeH = Math.round(spec.height * 0.64);
  const scale = density === 'airy' ? 1.12 : density === 'compact' ? 0.88 : 1.0;
  const baseBody = format === 'landscape' ? 32 : format === 'square' ? 32 : 35;
  const bodyPx = Math.round(baseBody * scale);
  const titlePx = Math.round(bodyPx * 1.65);
  const lineH = Math.round(bodyPx * 1.48);
  const maxBodyLines = Math.max(4, Math.floor((safeH - titlePx * 2.4) / lineH));
  return { width: safeW, height: safeH, titlePx, bodyPx, maxBodyLines };
}

function splitIntoSentences(text: string): string[] {
  const parts = text.match(/[^.!?]+[.!?]+(?:\s+|$)|[^.!?]+$/g);
  return parts ? parts.map((p) => p.trim()).filter(Boolean) : [text];
}

function splitLongParagraph(
  para: string,
  maxLines: number,
  maxWidth: number,
  bodyPx: number,
  measure: MeasureFn,
): string[] {
  if (wrapLines(para, maxWidth, bodyPx, false, measure).length <= maxLines) return [para];
  const sentences = splitIntoSentences(para);
  const chunks: string[] = [];
  let cur = '';

  for (const s of sentences) {
    const cand = cur ? `${cur} ${s}` : s;
    if (cur && wrapLines(cand, maxWidth, bodyPx, false, measure).length > maxLines) {
      chunks.push(cur);
      cur = s;
    } else {
      cur = cand;
    }
  }
  if (cur) chunks.push(cur);

  // If any single sentence is still longer than maxLines, split by words
  const finalChunks: string[] = [];
  for (const c of chunks) {
    const wrapped = wrapLines(c, maxWidth, bodyPx, false, measure);
    if (wrapped.length <= maxLines) {
      finalChunks.push(c);
    } else {
      for (let i = 0; i < wrapped.length; i += maxLines) {
        finalChunks.push(wrapped.slice(i, i + maxLines).join(' '));
      }
    }
  }
  return finalChunks;
}

function paginateBlock(block: SemanticBlock, budget: Budget, measure: MeasureFn, startIndex: number): Slide[] {
  const mkId = (idx: number) => `slide-${idx + 1}`;

  // Specialized layouts that stay atomic unless they have overflowing lines
  if (
    block.layout === 'quote_callout' ||
    block.layout === 'big_stat' ||
    block.layout === 'comparison_split' ||
    block.layout === 'code_snippet'
  ) {
    return [
      {
        id: mkId(startIndex),
        layout: block.layout,
        title: block.title,
        lines: block.lines,
        eyebrow: block.eyebrow,
        stat: block.stat,
        quoteAuthor: block.quoteAuthor,
        codeLang: block.codeLang,
        leftTitle: block.leftTitle,
        leftLines: block.leftLines,
        rightTitle: block.rightTitle,
        rightLines: block.rightLines,
      },
    ];
  }

  // Checklist / Bullets: split cleanly into pages of max ~5 items (or by measured height)
  if (block.layout === 'checklist_bullets') {
    const pages: string[][] = [];
    let current: string[] = [];
    let usedLines = 0;
    const limit = Math.max(4, budget.maxBodyLines - 1);

    for (const item of block.lines) {
      const itemLines = Math.max(1, wrapLines(item, budget.width - 54, budget.bodyPx, false, measure).length) + 0.6;
      if (current.length > 0 && usedLines + itemLines > limit) {
        pages.push(current);
        current = [item];
        usedLines = itemLines;
      } else {
        current.push(item);
        usedLines += itemLines;
      }
    }
    if (current.length > 0) pages.push(current);

    return pages.map((items, i) => ({
      id: mkId(startIndex + i),
      layout: 'checklist_bullets',
      title: i === 0 ? block.title : `${block.title} (cont.)`,
      lines: items,
    }));
  }

  // Standard / Cover / Numbered Step / CTA prose auto-pagination
  const paragraphs = block.lines.flatMap((p) =>
    splitLongParagraph(p, budget.maxBodyLines, budget.width, budget.bodyPx, measure),
  );

  if (paragraphs.length === 0) {
    return [
      {
        id: mkId(startIndex),
        layout: block.layout,
        eyebrow: block.eyebrow,
        title: block.title,
        lines: [],
      },
    ];
  }

  const pages: string[][] = [];
  let cur: string[] = [];
  let curLines = 0;

  for (const p of paragraphs) {
    const pLines = wrapLines(p, budget.width, budget.bodyPx, false, measure).length;
    const gap = cur.length > 0 ? 1 : 0;
    if (cur.length > 0 && curLines + gap + pLines > budget.maxBodyLines) {
      pages.push(cur);
      cur = [p];
      curLines = pLines;
    } else {
      cur.push(p);
      curLines += gap + pLines;
    }
  }
  if (cur.length > 0) pages.push(cur);

  // Rebalance last two pages if the last page has a single tiny orphan line and previous page has 2+ paragraphs
  if (pages.length >= 2) {
    const last = pages[pages.length - 1]!;
    const prev = pages[pages.length - 2]!;
    if (last.length === 1 && prev.length >= 2) {
      const moved = prev[prev.length - 1]!;
      const lastLines = wrapLines(last[0]!, budget.width, budget.bodyPx, false, measure).length;
      const movedLines = wrapLines(moved, budget.width, budget.bodyPx, false, measure).length;
      if (lastLines <= 2 && lastLines + movedLines + 1 <= budget.maxBodyLines) {
        prev.pop();
        last.unshift(moved);
      }
    }
  }

  return pages.map((lines, i) => {
    const isCoverFirst = i === 0 && block.layout === 'cover_hook';
    // If a cover block had many paragraphs, keep slide 1 punchy and spill the rest to standard_body slides
    return {
      id: mkId(startIndex + i),
      layout: isCoverFirst ? 'cover_hook' : i === 0 ? block.layout : 'standard_body',
      eyebrow: i === 0 ? block.eyebrow : undefined,
      title: i === 0 ? block.title : block.title ? `${block.title} (${i + 1}/${pages.length})` : '',
      lines,
    };
  });
}

/**
 * Converts raw pasted text into a balanced array of Slides that fit the chosen format and density.
 */
export function autoPaginateText(
  rawText: string,
  format: FormatId,
  density: Density,
  measure: MeasureFn = estimateWidth,
  maxSlides = 20,
): Slide[] {
  const blocks = parseRawText(rawText);
  if (blocks.length === 0) return [];
  const budget = budgetFor(format, density);
  const slides: Slide[] = [];

  for (const block of blocks) {
    const generated = paginateBlock(block, budget, measure, slides.length);
    for (const s of generated) {
      if (slides.length >= maxSlides) break;
      slides.push(s);
    }
    if (slides.length >= maxSlides) break;
  }

  // Ensure slide 1 gets cover_hook when plain prose was pasted without headings
  if (slides.length >= 2 && slides[0]!.layout === 'standard_body' && !slides[0]!.title) {
    const first = slides[0]!;
    if (first.lines.length >= 2) {
      first.title = first.lines[0]!.slice(0, 95);
      first.lines = first.lines.slice(1);
      first.layout = 'cover_hook';
    }
  }

  return slides;
}
