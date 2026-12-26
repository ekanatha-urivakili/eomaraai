import { isDarkColor, readableInk } from './contrast';
import { themeOf } from './reference';
import { FORMATS } from './themes';
import type { BrandKitConfig, Density, FormatId, Slide, ThemeId, ThemeSpec } from './types';

export interface RenderOptions {
  slide: Slide;
  index: number;
  total: number;
  format: FormatId;
  themeId: ThemeId;
  density: Density;
  brand?: BrandKitConfig;
  label?: string;
  bgImage?: HTMLImageElement | null;
}

function wrapCanvas(g: CanvasRenderingContext2D, text: string, font: string, maxWidth: number): string[] {
  g.font = font;
  const out: string[] = [];
  for (const para of text.split('\n')) {
    const trimmed = para.trim();
    if (!trimmed) {
      out.push('');
      continue;
    }
    let line = '';
    for (const word of trimmed.split(/\s+/)) {
      const next = line ? `${line} ${word}` : word;
      if (line && g.measureText(next).width > maxWidth) {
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

function roundRect(g: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number): void {
  g.beginPath();
  g.roundRect(x, y, w, h, r);
}

/** The paper, the frame and the binding of the file that this theme was taken from. */
function drawPaper(g: CanvasRenderingContext2D, w: number, h: number, theme: ThemeSpec, bg: string): void {
  const { paper, frame, spiral } = theme.reference!;
  const left = spiral ? 46 : 0;
  g.save();
  g.fillStyle = theme.ink;
  g.globalAlpha = 0.1;
  if (paper === 'lined' || paper === 'grid') for (let y = 58; y < h; y += 58) g.fillRect(left, y, w - left, 2);
  if (paper === 'grid') for (let x = left + 58; x < w; x += 58) g.fillRect(x, 0, 2, h);
  if (paper === 'dots') {
    g.globalAlpha = 0.18;
    for (let x = left + 44; x < w; x += 48) for (let y = 44; y < h; y += 48) { g.beginPath(); g.arc(x, y, 3, 0, Math.PI * 2); g.fill(); }
  }
  g.globalAlpha = 1;
  if (frame !== 'none') {
    const x = left + 30;
    g.strokeStyle = theme.reference!.titleInk ?? theme.ink;
    g.lineWidth = 4;
    roundRect(g, x, 30, w - x - 30, h - 60, 20);
    g.stroke();
    if (frame === 'double') {
      g.lineWidth = 2;
      roundRect(g, x + 11, 41, w - x - 52, h - 82, 13);
      g.stroke();
    }
  }
  if (spiral) {
    const dark = isDarkColor(bg);
    for (let y = 34; y < h - 20; y += 46) {
      g.fillStyle = dark ? '#000000' : '#d4d4d8';
      g.beginPath();
      g.arc(38, y, 9, 0, Math.PI * 2);
      g.fill();
      g.strokeStyle = dark ? '#a1a1aa' : '#27272a';
      g.lineWidth = 6;
      g.beginPath();
      g.ellipse(17, y, 22, 11, 0, 0.35, Math.PI * 2 - 0.35);
      g.stroke();
    }
  }
  g.restore();
}

/** A mark of a pen behind one line of a title. */
function mark(g: CanvasRenderingContext2D, theme: ThemeSpec, line: string, x: number, base: number, px: number, most: number): void {
  const color = theme.reference?.highlight;
  if (!color || !line) return;
  const before = g.fillStyle;
  g.fillStyle = color;
  g.fillRect(x - 8, base - px * 0.36, Math.min(most, g.measureText(line).width) + 16, px * 0.46);
  g.fillStyle = before;
}

function drawBackdrop(
  g: CanvasRenderingContext2D,
  w: number,
  h: number,
  theme: ThemeSpec,
  bg: string,
  accent: string,
  index: number,
  total: number,
  seamlessBridge: boolean,
  bgImage?: HTMLImageElement | null,
): void {
  g.fillStyle = bg;
  g.fillRect(0, 0, w, h);

  if (theme.motif === 'mesh' && theme.mesh) {
    const grad = g.createLinearGradient(0, 0, w, h);
    grad.addColorStop(0, theme.mesh[0]);
    grad.addColorStop(0.5, theme.mesh[1]);
    grad.addColorStop(1, theme.mesh[2]);
    g.fillStyle = grad;
    g.fillRect(0, 0, w, h);

    // Soft glowing orbs
    const orb1 = g.createRadialGradient(w * 0.2, h * 0.18, 20, w * 0.2, h * 0.18, w * 0.6);
    orb1.addColorStop(0, 'rgba(255,255,255,0.22)');
    orb1.addColorStop(1, 'rgba(255,255,255,0)');
    g.fillStyle = orb1;
    g.fillRect(0, 0, w, h);
  } else if (theme.motif === 'dot-grid') {
    g.fillStyle = 'rgba(255,255,255,0.08)';
    for (let x = 44; x < w; x += 48) {
      for (let y = 44; y < h; y += 48) {
        g.beginPath();
        g.arc(x, y, 2, 0, Math.PI * 2);
        g.fill();
      }
    }
  } else if (theme.motif === 'notebook') {
    g.fillStyle = '#dfe8f0';
    for (let y = 72; y < h; y += 58) g.fillRect(0, y, w, 2);
    g.fillStyle = '#e7a4a4';
    g.fillRect(72, 0, 2, h);
  } else if (theme.motif === 'swiss') {
    g.fillStyle = accent;
    g.fillRect(0, 0, 22, h);
  } else if (theme.motif === 'broadsheet') {
    g.strokeStyle = theme.border;
    g.lineWidth = 3;
    g.strokeRect(42, 42, w - 84, h - 84);
    g.lineWidth = 1;
    g.strokeRect(50, 50, w - 100, h - 100);
  } else if (theme.motif === 'clay') {
    g.fillStyle = 'rgba(217, 119, 87, 0.10)';
    g.beginPath();
    g.arc(w * 0.92, h * 0.1, w * 0.32, 0, Math.PI * 2);
    g.fill();
    g.fillStyle = 'rgba(45, 58, 58, 0.06)';
    g.beginPath();
    g.arc(w * 0.08, h * 0.88, w * 0.28, 0, Math.PI * 2);
    g.fill();
  }

  if (theme.reference) drawPaper(g, w, h, theme, bg);

  // Optional uploaded or AI-generated photo backdrop with WCAG contrast scrim
  if (bgImage && bgImage.naturalWidth > 0) {
    const scale = Math.max(w / bgImage.naturalWidth, h / bgImage.naturalHeight);
    const dw = bgImage.naturalWidth * scale;
    const dh = bgImage.naturalHeight * scale;
    g.drawImage(bgImage, (w - dw) / 2, (h - dh) / 2, dw, dh);
    const scrim = g.createLinearGradient(0, 0, 0, h);
    scrim.addColorStop(0, 'rgba(10, 14, 24, 0.62)');
    scrim.addColorStop(0.5, 'rgba(10, 14, 24, 0.72)');
    scrim.addColorStop(1, 'rgba(10, 14, 24, 0.84)');
    g.fillStyle = scrim;
    g.fillRect(0, 0, w, h);
  }

  // Seamless continuous wave across slides when enabled
  if (seamlessBridge && total > 1) {
    g.save();
    g.strokeStyle = accent;
    g.globalAlpha = 0.22;
    g.lineWidth = 5;
    g.beginPath();
    const totalW = w * total;
    const offset = index * w;
    for (let x = 0; x <= w; x += 24) {
      const globalX = offset + x;
      const waveY = h * 0.82 + Math.sin((globalX / totalW) * Math.PI * 4) * 52;
      if (x === 0) g.moveTo(x, waveY);
      else g.lineTo(x, waveY);
    }
    g.stroke();
    g.restore();
  }
}

function drawSurfaceCard(
  g: CanvasRenderingContext2D,
  w: number,
  h: number,
  theme: ThemeSpec,
  padX: number,
  padY: number,
): { x: number; y: number; w: number; h: number } {
  if (theme.motif === 'bento' || theme.motif === 'social' || theme.motif === 'mesh' || theme.motif === 'terminal') {
    const cx = Math.round(padX * 0.62);
    const cy = Math.round(padY * 0.72);
    const cw = w - cx * 2;
    const ch = h - cy * 2;
    g.save();
    roundRect(g, cx, cy, cw, ch, 32);
    g.fillStyle = theme.surface;
    g.fill();
    g.strokeStyle = theme.border;
    g.lineWidth = 2;
    g.stroke();
    g.restore();

    if (theme.motif === 'terminal') {
      // macOS window chrome dots
      const dots = ['#f38ba8', '#f9e2af', '#a6e3a1'];
      dots.forEach((c, i) => {
        g.fillStyle = c;
        g.beginPath();
        g.arc(cx + 38 + i * 26, cy + 36, 8, 0, Math.PI * 2);
        g.fill();
      });
      g.fillStyle = theme.border;
      g.fillRect(cx, cy + 68, cw, 2);
      return { x: cx + 48, y: cy + 96, w: cw - 96, h: ch - 140 };
    }
    return { x: cx + 48, y: cy + 48, w: cw - 96, h: ch - 96 };
  }
  return { x: padX, y: padY, w: w - padX * 2, h: h - padY * 2 };
}

function drawFooter(
  g: CanvasRenderingContext2D,
  w: number,
  h: number,
  ink: string,
  muted: string,
  accent: string,
  index: number,
  total: number,
  brand: BrandKitConfig | undefined,
  label: string,
  bodyFont: string,
  left = 0,
): void {
  const padX = Math.round(w * 0.088);
  const footY = h - Math.round(h * 0.055);
  const leftText = brand?.handle || brand?.author || label || '';
  const counterStyle = brand?.counterStyle ?? 'fraction';

  if (leftText) {
    g.fillStyle = muted;
    g.font = `600 26px ${bodyFont}`;
    g.fillText(leftText, padX + left, footY, Math.round(w * 0.52));
  }

  if (brand?.showSwipe !== false && index < total - 1) {
    g.fillStyle = accent;
    g.font = `700 26px ${bodyFont}`;
    g.textAlign = 'center';
    g.fillText('Swipe →', w / 2, footY);
    g.textAlign = 'left';
  }

  if (counterStyle === 'fraction' && total > 0) {
    g.fillStyle = ink;
    g.font = `700 26px ${bodyFont}`;
    g.textAlign = 'right';
    g.fillText(`${String(index + 1).padStart(2, '0')} / ${String(total).padStart(2, '0')}`, w - padX, footY);
    g.textAlign = 'left';
  } else if (counterStyle === 'dots' && total > 1) {
    const gap = 22;
    const totalW = (total - 1) * gap;
    const startX = w - padX - totalW;
    for (let i = 0; i < total; i++) {
      g.fillStyle = i === index ? accent : muted;
      g.globalAlpha = i === index ? 1 : 0.4;
      g.beginPath();
      g.arc(startX + i * gap, footY - 8, i === index ? 7 : 5, 0, Math.PI * 2);
      g.fill();
    }
    g.globalAlpha = 1;
  } else if (counterStyle === 'bar' && total > 0) {
    const barW = Math.min(200, Math.round(w * 0.22));
    const bx = w - padX - barW;
    const by = footY - 12;
    g.fillStyle = muted;
    g.globalAlpha = 0.25;
    roundRect(g, bx, by, barW, 8, 4);
    g.fill();
    g.globalAlpha = 1;
    g.fillStyle = accent;
    roundRect(g, bx, by, Math.max(12, Math.round((barW * (index + 1)) / total)), 8, 4);
    g.fill();
  }
}

/**
 * Renders one slide onto the target HTMLCanvasElement.
 * Returns `{ fits: boolean }` indicating whether all content fit inside the safe area.
 */
export function renderSlide(canvas: HTMLCanvasElement, opts: RenderOptions): { fits: boolean } {
  const spec = FORMATS[opts.format];
  if (canvas.width !== spec.width) canvas.width = spec.width;
  if (canvas.height !== spec.height) canvas.height = spec.height;
  const g = canvas.getContext('2d');
  if (!g) return { fits: true };

  const theme = themeOf(opts.themeId, opts.brand);
  const bg = opts.brand?.background && /^#[\da-f]{6}$/i.test(opts.brand.background) ? opts.brand.background : theme.bg;
  const accent = opts.brand?.accent && /^#[\da-f]{6}$/i.test(opts.brand.accent) ? opts.brand.accent : theme.accent;
  const hasPhoto = !!(opts.bgImage && opts.bgImage.naturalWidth > 0);
  const surfaceBg = hasPhoto
    ? '#111827'
    : theme.motif === 'bento' || theme.motif === 'social' || theme.motif === 'terminal'
      ? theme.surface
      : theme.motif === 'mesh'
        ? '#0f172a'
        : bg;
  const ink = hasPhoto ? '#ffffff' : readableInk(surfaceBg, theme.ink);
  const titleInk = hasPhoto || !theme.reference?.titleInk ? ink : readableInk(surfaceBg, theme.reference.titleInk);
  const muted = hasPhoto ? '#e2e8f0' : theme.reference ? readableInk(bg, theme.muted) : isDarkColor(surfaceBg) ? '#94a3b8' : '#57534e';

  drawBackdrop(g, spec.width, spec.height, theme, bg, accent, opts.index, opts.total, !!opts.brand?.seamlessBridge, opts.bgImage);

  const padX = Math.round(spec.width * 0.088);
  const padY = Math.round(spec.height * 0.085);
  const box = drawSurfaceCard(g, spec.width, spec.height, theme, padX, padY);
  if (theme.reference?.spiral) { box.x += 34; box.w -= 34; }
  const contentBottom = spec.height - Math.round(spec.height * 0.11);
  const availH = Math.max(260, contentBottom - box.y - 24);
  const { slide } = opts;

  // Top accent bar / eyebrow
  if (theme.motif === 'broadsheet') {
    g.fillStyle = muted;
    g.font = `700 22px ${theme.bodyFont}`;
    g.fillText((opts.brand?.author || 'EOMARA EDITION').toUpperCase(), box.x, box.y + 12);
    g.fillStyle = theme.border;
    g.fillRect(box.x, box.y + 26, box.w, 3);
  } else if (slide.layout !== 'quote_callout' && slide.layout !== 'cta_closing') {
    g.fillStyle = accent;
    roundRect(g, box.x, box.y, theme.motif === 'editorial' ? box.w : 84, 8, 4);
    g.fill();
  }

  let fits = true;
  const scaleFactor = opts.density === 'airy' ? 1.06 : opts.density === 'compact' ? 0.92 : 1.0;

  if (slide.layout === 'cover_hook') {
    let y = box.y + 72;
    if (slide.eyebrow || opts.brand?.tagline) {
      const pill = (slide.eyebrow || opts.brand?.tagline || '').toUpperCase();
      g.font = `700 24px ${theme.bodyFont}`;
      const pw = Math.min(box.w, g.measureText(pill).width + 36);
      g.fillStyle = accent;
      roundRect(g, box.x, y - 34, pw, 46, 23);
      g.fill();
      g.fillStyle = readableInk(accent, '#ffffff');
      g.fillText(pill, box.x + 18, y - 3, pw - 36);
      y += 66;
    }
    const maxTitle = Math.round((theme.reference?.titleSize ?? 92) * scaleFactor);
    let tPx = maxTitle;
    let tLines: string[] = [];
    for (let s = maxTitle; s >= 44; s -= 4) {
      tPx = s;
      tLines = wrapCanvas(g, slide.title || 'Untitled Carousel', `800 ${s}px ${theme.headingFont}`, box.w);
      if (tLines.length * s * 1.15 <= availH * 0.56) break;
    }
    g.fillStyle = titleInk;
    g.font = `800 ${tPx}px ${theme.headingFont}`;
    for (const l of tLines) {
      if (!hasPhoto && l === tLines.at(-1)) mark(g, theme, l, box.x, y + tPx * 0.85, tPx, box.w);
      g.fillText(l, box.x, y + tPx * 0.85, box.w);
      y += Math.round(tPx * 1.14);
    }
    y += 28;
    const bodyPx = Math.round(36 * scaleFactor);
    g.fillStyle = muted;
    g.font = `400 ${bodyPx}px ${theme.bodyFont}`;
    for (const l of wrapCanvas(g, slide.lines.join('\n'), g.font, box.w)) {
      if (y + bodyPx > contentBottom) { fits = false; break; }
      g.fillText(l, box.x, y + bodyPx, box.w);
      y += Math.round(bodyPx * 1.45);
    }
  } else if (slide.layout === 'big_stat') {
    const statText = slide.stat || '100%';
    const statPx = Math.round(Math.min(180, box.w * 0.22));
    let y = box.y + Math.round(availH * 0.28);
    g.fillStyle = accent;
    g.font = `800 ${statPx}px ${theme.headingFont}`;
    g.fillText(statText, box.x, y, box.w);
    y += 56;
    g.fillStyle = titleInk;
    const titlePx = 54;
    for (const l of wrapCanvas(g, slide.title, `700 ${titlePx}px ${theme.headingFont}`, box.w)) {
      g.fillText(l, box.x, y, box.w);
      y += Math.round(titlePx * 1.2);
    }
    y += 18;
    g.fillStyle = muted;
    const bodyPx = 34;
    for (const l of wrapCanvas(g, slide.lines.join('\n'), `400 ${bodyPx}px ${theme.bodyFont}`, box.w)) {
      if (y > contentBottom) { fits = false; break; }
      g.fillText(l, box.x, y, box.w);
      y += Math.round(bodyPx * 1.45);
    }
  } else if (slide.layout === 'quote_callout') {
    g.fillStyle = accent;
    g.font = `700 180px Georgia, serif`;
    g.fillText('“', box.x, box.y + 145);
    let y = box.y + 205;
    let qPx = 58;
    let qLines: string[] = [];
    for (let s = 58; s >= 34; s -= 4) {
      qPx = s;
      qLines = wrapCanvas(g, slide.title, `italic 600 ${s}px ${theme.headingFont}`, box.w);
      if (qLines.length * s * 1.3 <= availH * 0.62) break;
    }
    g.fillStyle = ink;
    g.font = `italic 600 ${qPx}px ${theme.headingFont}`;
    for (const l of qLines) {
      if (y > contentBottom - 80) { fits = false; break; }
      g.fillText(l, box.x, y, box.w);
      y += Math.round(qPx * 1.32);
    }
    if (slide.quoteAuthor) {
      y += 28;
      g.fillStyle = accent;
      g.font = `700 32px ${theme.bodyFont}`;
      g.fillText(`— ${slide.quoteAuthor}`, box.x, y, box.w);
    }
  } else if (slide.layout === 'comparison_split') {
    let y = box.y + 62;
    g.fillStyle = titleInk;
    g.font = `800 52px ${theme.headingFont}`;
    for (const l of wrapCanvas(g, slide.title || 'Comparison', g.font, box.w)) {
      g.fillText(l, box.x, y, box.w);
      y += 62;
    }
    y += 22;
    const colGap = 28;
    const colW = Math.floor((box.w - colGap) / 2);
    const colH = Math.max(260, contentBottom - y - 16);
    const drawCol = (cx: number, title: string, items: string[], highlight: boolean) => {
      roundRect(g, cx, y, colW, colH, 22);
      g.fillStyle = highlight ? accent : isDarkColor(surfaceBg) ? 'rgba(255,255,255,0.06)' : 'rgba(0,0,0,0.04)';
      g.globalAlpha = highlight ? 0.14 : 1;
      g.fill();
      g.globalAlpha = 1;
      g.strokeStyle = highlight ? accent : theme.border;
      g.lineWidth = highlight ? 3 : 2;
      g.stroke();

      let cy = y + 48;
      g.fillStyle = highlight ? accent : muted;
      g.font = `800 30px ${theme.bodyFont}`;
      g.fillText(title, cx + 26, cy, colW - 52);
      cy += 44;
      g.fillStyle = ink;
      const bp = 27;
      for (const item of items) {
        const lines = wrapCanvas(g, `${highlight ? '✓' : '✕'} ${item}`, `500 ${bp}px ${theme.bodyFont}`, colW - 52);
        for (const l of lines) {
          if (cy > y + colH - 22) { fits = false; break; }
          g.fillText(l, cx + 26, cy, colW - 52);
          cy += Math.round(bp * 1.38);
        }
        cy += 14;
      }
    };
    drawCol(box.x, slide.leftTitle || 'Old Way', slide.leftLines || [], false);
    drawCol(box.x + colW + colGap, slide.rightTitle || 'New Way', slide.rightLines || [], true);
  } else if (slide.layout === 'code_snippet') {
    let y = box.y + 56;
    g.fillStyle = ink;
    g.font = `700 46px ${theme.headingFont}`;
    for (const l of wrapCanvas(g, slide.title, g.font, box.w)) {
      g.fillText(l, box.x, y, box.w);
      y += 54;
    }
    y += 20;
    const codeBoxH = Math.max(220, contentBottom - y - 24);
    roundRect(g, box.x, y, box.w, codeBoxH, 20);
    g.fillStyle = '#111827';
    g.fill();
    g.strokeStyle = '#334155';
    g.lineWidth = 2;
    g.stroke();
    if (slide.codeLang) {
      g.fillStyle = '#94a3b8';
      g.font = `700 22px ${theme.monoFont}`;
      g.fillText(slide.codeLang.toUpperCase(), box.x + 28, y + 38);
    }
    let cy = y + 84;
    const codePx = 26;
    g.fillStyle = '#e2e8f0';
    g.font = `500 ${codePx}px ${theme.monoFont}`;
    for (const rawLine of slide.lines) {
      const wrapped = wrapCanvas(g, rawLine || ' ', g.font, box.w - 56);
      for (const l of wrapped) {
        if (cy > y + codeBoxH - 24) { fits = false; break; }
        g.fillText(l, box.x + 28, cy, box.w - 56);
        cy += Math.round(codePx * 1.45);
      }
    }
  } else if (slide.layout === 'cta_closing') {
    const centerX = box.x + box.w / 2;
    let y = box.y + Math.round(availH * 0.24);
    g.textAlign = 'center';
    g.fillStyle = accent;
    roundRect(g, centerX - 44, y - 64, 88, 8, 4);
    g.fill();

    g.fillStyle = titleInk;
    let tPx = 68;
    let tLines: string[] = [];
    for (let s = 68; s >= 40; s -= 4) {
      tPx = s;
      tLines = wrapCanvas(g, slide.title || 'Save this post', `800 ${s}px ${theme.headingFont}`, box.w);
      if (tLines.length <= 3) break;
    }
    g.font = `800 ${tPx}px ${theme.headingFont}`;
    for (const l of tLines) {
      g.fillText(l, centerX, y, box.w);
      y += Math.round(tPx * 1.18);
    }
    y += 22;
    g.fillStyle = muted;
    g.font = `400 34px ${theme.bodyFont}`;
    for (const l of wrapCanvas(g, slide.lines.join('\n'), g.font, box.w * 0.9)) {
      if (y > contentBottom - 110) { fits = false; break; }
      g.fillText(l, centerX, y, box.w * 0.9);
      y += 48;
    }
    y += 38;
    const ctaText = opts.brand?.handle ? `Follow ${opts.brand.handle}` : 'Save & Share';
    g.font = `700 30px ${theme.bodyFont}`;
    const btnW = Math.min(box.w, g.measureText(ctaText).width + 72);
    g.fillStyle = accent;
    roundRect(g, centerX - btnW / 2, y - 42, btnW, 68, 34);
    g.fill();
    g.fillStyle = readableInk(accent, '#ffffff');
    g.fillText(ctaText, centerX, y + 3, btnW - 24);
    g.textAlign = 'left';
  } else if (slide.layout === 'checklist_bullets') {
    let y = box.y + 62;
    g.fillStyle = titleInk;
    g.font = `800 54px ${theme.headingFont}`;
    for (const l of wrapCanvas(g, slide.title, g.font, box.w)) {
      g.fillText(l, box.x, y, box.w);
      y += 64;
    }
    y += 24;
    const bp = Math.round(33 * scaleFactor);
    for (const item of slide.lines) {
      const lines = wrapCanvas(g, item, `500 ${bp}px ${theme.bodyFont}`, box.w - 64);
      const itemH = lines.length * Math.round(bp * 1.4) + 20;
      if (y + itemH > contentBottom) { fits = false; break; }
      g.fillStyle = accent;
      g.beginPath();
      g.arc(box.x + 18, y - 10, 14, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = readableInk(accent, '#ffffff');
      g.font = `800 18px ${theme.bodyFont}`;
      g.textAlign = 'center';
      g.fillText('✓', box.x + 18, y - 4);
      g.textAlign = 'left';

      g.fillStyle = ink;
      g.font = `500 ${bp}px ${theme.bodyFont}`;
      for (const l of lines) {
        g.fillText(l, box.x + 50, y, box.w - 50);
        y += Math.round(bp * 1.4);
      }
      y += 18;
    }
  } else {
    // standard_body, numbered_step, image_split
    let y = box.y + 68;
    if (slide.layout === 'numbered_step') {
      const badge = slide.eyebrow || String(opts.index + 1).padStart(2, '0');
      g.fillStyle = accent;
      g.font = `800 72px ${theme.headingFont}`;
      g.fillText(badge, box.x, y + 12);
      y += 88;
    }
    let titleFont = '';
    let bodyFont = '';
    let titleLines: string[] = [];
    let bodyLines: string[] = [];
    let titleH = 0;
    let bodyH = 0;
    const maxBudget = contentBottom - y;

    for (let size = Math.round(68 * scaleFactor); size >= 36; size -= 4) {
      const bSize = Math.max(26, Math.round(size * 0.56));
      titleFont = `800 ${size}px ${theme.headingFont}`;
      bodyFont = `400 ${bSize}px ${theme.bodyFont}`;
      titleLines = slide.title ? wrapCanvas(g, slide.title, titleFont, box.w) : [];
      bodyLines = wrapCanvas(g, slide.lines.join('\n\n'), bodyFont, box.w);
      titleH = Math.round(size * 1.16);
      bodyH = Math.round(bSize * 1.46);
      const totalH = titleLines.length * titleH + (titleLines.length ? 26 : 0) + bodyLines.length * bodyH;
      if (totalH <= maxBudget) break;
    }

    g.fillStyle = titleInk;
    if (titleLines.length) {
      g.font = titleFont;
      for (const l of titleLines) {
        if (!hasPhoto) mark(g, theme, l, box.x, y, titleH / 1.16, box.w);
        g.fillText(l, box.x, y, box.w);
        y += titleH;
      }
      y += 24;
    }
    g.fillStyle = ink;
    g.font = bodyFont;
    for (const l of bodyLines) {
      if (y > contentBottom) { fits = false; break; }
      if (l) g.fillText(l, box.x, y, box.w);
      y += l ? bodyH : Math.round(bodyH * 0.45);
    }
  }

  drawFooter(g, spec.width, spec.height, ink, muted, accent, opts.index, opts.total, opts.brand, opts.label || '', theme.bodyFont, theme.reference?.spiral ? 34 : 0);
  return { fits };
}
