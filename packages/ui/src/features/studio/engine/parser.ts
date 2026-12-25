import type { LayoutId } from './types';

export interface SemanticBlock {
  layout: LayoutId;
  title: string;
  lines: string[];
  eyebrow?: string;
  stat?: string;
  quoteAuthor?: string;
  codeLang?: string;
  leftTitle?: string;
  leftLines?: string[];
  rightTitle?: string;
  rightLines?: string[];
}

const STAT_RE = /^([+-]?\d[\d.,]*\s*(?:%|x|×|k|m|b|\+|ms|s|gb|tb)?|\$[\d.,]+[kmb]?)$/i;
const CTA_RE = /\b(follow|save this|bookmark|share|comment|subscribe|dm me|link in bio|try it|ready to)\b/i;
const STEP_RE = /^(?:step\s+)?0?(\d{1,2})[.):\s-]+\s*(.+)$/i;
const BULLET_RE = /^\s*(?:[-*•✓✔]|\d+[.)])\s+(.+)$/;
const COMPARE_LEFT = /^(?:before|old way|old|don't|dont|myth|problem|pros)\s*:?\s*$/i;
const COMPARE_RIGHT = /^(?:after|new way|new|do|reality|solution|cons)\s*:?\s*$/i;

/**
 * Parses arbitrary pasted text or Markdown into typed semantic blocks.
 * Preserves the user's exact wording while detecting headings, lists, quotes,
 * code blocks, hero stats, before/after comparisons, and CTA closings.
 */
export function parseRawText(raw: string): SemanticBlock[] {
  const normalized = raw.replace(/\r\n?/g, '\n').trim();
  if (!normalized) return [];

  // First split by explicit horizontal slide breaks (--- or === on their own line)
  const sections = normalized
    .split(/\n\s*(?:---+|\*\*\*+|===+)\s*\n/)
    .map((s) => s.trim())
    .filter(Boolean);

  const blocks: SemanticBlock[] = [];

  for (const section of sections) {
    // Sub-split by Markdown headings (# or ##) or fenced code blocks while preserving order
    const subChunks = splitSectionByStructure(section);
    for (const chunk of subChunks) {
      const parsed = parseChunk(chunk, blocks.length === 0);
      if (parsed) blocks.push(parsed);
    }
  }

  // Upgrade the last block to CTA if it looks like a call to action and there are 2+ blocks
  if (blocks.length >= 2) {
    const last = blocks[blocks.length - 1]!;
    const joined = `${last.title} ${last.lines.join(' ')}`;
    if (last.layout === 'standard_body' && CTA_RE.test(joined) && joined.length < 320) {
      last.layout = 'cta_closing';
    }
  }

  return blocks;
}

function splitSectionByStructure(section: string): string[] {
  const lines = section.split('\n');
  const out: string[] = [];
  let buf: string[] = [];
  let inCode = false;

  const flush = () => {
    const text = buf.join('\n').trim();
    if (text) out.push(text);
    buf = [];
  };

  for (const line of lines) {
    const trimmed = line.trim();
    if (trimmed.startsWith('```')) {
      if (!inCode && buf.length > 0 && !buf.every((l) => l.trim().startsWith('#'))) {
        flush();
      }
      inCode = !inCode;
      buf.push(line);
      if (!inCode) flush();
      continue;
    }
    if (!inCode && /^#{1,3}\s+/.test(trimmed) && buf.length > 0) {
      flush();
    }
    buf.push(line);
  }
  flush();
  return out;
}

function parseChunk(chunk: string, isFirst: boolean): SemanticBlock | null {
  const lines = chunk.split('\n');

  // 1. Code block
  const fenceStart = lines.findIndex((l) => l.trim().startsWith('```'));
  if (fenceStart !== -1) {
    const fenceEnd = lines.findIndex((l, idx) => idx > fenceStart && l.trim().startsWith('```'));
    const lang = lines[fenceStart]!.trim().slice(3).trim() || 'code';
    const titleLines = lines
      .slice(0, fenceStart)
      .map((l) => l.replace(/^#{1,3}\s+/, '').trim())
      .filter(Boolean);
    const codeLines = lines.slice(fenceStart + 1, fenceEnd === -1 ? lines.length : fenceEnd);
    const afterLines = fenceEnd === -1 ? [] : lines.slice(fenceEnd + 1).map((l) => l.trim()).filter(Boolean);
    return {
      layout: 'code_snippet',
      title: titleLines[0] || `${lang.toUpperCase()} Snippet`,
      codeLang: lang,
      lines: [...codeLines, ...(afterLines.length ? ['', ...afterLines] : [])],
    };
  }

  // 2. Quote callout (> ...)
  const nonEmpty = lines.map((l) => l.trim()).filter(Boolean);
  if (nonEmpty.length > 0 && nonEmpty.every((l) => l.startsWith('>'))) {
    const rawQuote = nonEmpty.map((l) => l.replace(/^>\s?/, '')).join(' ').trim();
    const dashMatch = rawQuote.match(/^(.+?)\s+[—–-]{1,2}\s+([^—–-]+)$/);
    const quoteText = (dashMatch ? dashMatch[1]! : rawQuote).replace(/^[“"]|[”"]$/g, '').trim();
    const quoteAuthor = dashMatch ? dashMatch[2]!.trim() : undefined;
    return {
      layout: 'quote_callout',
      title: quoteText,
      lines: [],
      quoteAuthor,
    };
  }

  // 3. Comparison split (Old Way / New Way, Before / After)
  const leftIdx = nonEmpty.findIndex((l) => COMPARE_LEFT.test(l.replace(/^#{1,3}\s+/, '')));
  const rightIdx = nonEmpty.findIndex((l, idx) => idx > leftIdx && COMPARE_RIGHT.test(l.replace(/^#{1,3}\s+/, '')));
  if (leftIdx !== -1 && rightIdx !== -1) {
    const heading = leftIdx > 0 ? nonEmpty[0]!.replace(/^#{1,3}\s+/, '') : 'Comparison';
    const stripBullet = (s: string) => s.replace(BULLET_RE, '$1').trim();
    const leftTitle = nonEmpty[leftIdx]!.replace(/^#{1,3}\s+/, '').replace(/:$/, '');
    const rightTitle = nonEmpty[rightIdx]!.replace(/^#{1,3}\s+/, '').replace(/:$/, '');
    const leftLines = nonEmpty.slice(leftIdx + 1, rightIdx).map(stripBullet).filter(Boolean);
    const rightLines = nonEmpty.slice(rightIdx + 1).map(stripBullet).filter(Boolean);
    return {
      layout: 'comparison_split',
      title: heading,
      lines: [],
      leftTitle,
      leftLines,
      rightTitle,
      rightLines,
    };
  }

  // 4. Hero Metric / Big Stat
  const firstClean = nonEmpty[0]?.replace(/^#{1,3}\s+/, '').trim() ?? '';
  if (STAT_RE.test(firstClean) && nonEmpty.length >= 2) {
    return {
      layout: 'big_stat',
      stat: firstClean,
      title: nonEmpty[1]!.replace(/^#{1,3}\s+/, '').trim(),
      lines: nonEmpty.slice(2),
    };
  }

  // 5. Heading + body / checklist / numbered step / cover
  const hasHeading = /^#{1,3}\s+/.test(nonEmpty[0] ?? '');
  let title = '';
  let bodyLines: string[] = [];

  if (hasHeading) {
    title = nonEmpty[0]!.replace(/^#{1,3}\s+/, '').trim();
    bodyLines = lines
      .slice(lines.findIndex((l) => l.trim().length > 0) + 1)
      .join('\n')
      .split(/\n{2,}/)
      .flatMap((para) => {
        const pLines = para.split('\n').map((l) => l.trim()).filter(Boolean);
        if (pLines.every((l) => BULLET_RE.test(l))) return pLines;
        return [pLines.join(' ')];
      })
      .filter(Boolean);
  } else {
    // Plain pasted prose without Markdown headings
    const paragraphs = chunk
      .split(/\n{2,}/)
      .map((p) => p.split('\n').map((l) => l.trim()).filter(Boolean))
      .filter((p) => p.length > 0);

    if (paragraphs.length === 0) return null;
    const firstPara = paragraphs[0]!;
    if (firstPara.length === 1 && firstPara[0]!.length <= 95 && paragraphs.length > 1) {
      title = firstPara[0]!;
      bodyLines = paragraphs.slice(1).flatMap((p) =>
        p.every((l) => BULLET_RE.test(l)) ? p : [p.join(' ')],
      );
    } else {
      bodyLines = paragraphs.flatMap((p) =>
        p.every((l) => BULLET_RE.test(l)) ? p : [p.join(' ')],
      );
    }
  }

  // Detect numbered step heading like "01. Pick the Right Model Size"
  const stepMatch = title.match(STEP_RE);
  if (stepMatch && !isFirst) {
    return {
      layout: 'numbered_step',
      eyebrow: stepMatch[1]!.padStart(2, '0'),
      title: stepMatch[2]!.trim(),
      lines: bodyLines.map((l) => l.replace(BULLET_RE, '$1')),
    };
  }

  // Detect checklist / bulleted list
  const bulletCount = bodyLines.filter((l) => BULLET_RE.test(l)).length;
  if (bulletCount >= 2 && bulletCount >= bodyLines.length - 1) {
    return {
      layout: 'checklist_bullets',
      title: title || 'Key Points',
      lines: bodyLines.map((l) => l.replace(BULLET_RE, '$1')),
    };
  }

  return {
    layout: isFirst ? 'cover_hook' : 'standard_body',
    title,
    lines: bodyLines,
  };
}
