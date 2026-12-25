/** WCAG 2.1 luminance & contrast helpers for automatic legibility checks. */

function parseHex(hex: string): [number, number, number] | null {
  const clean = hex.trim().replace(/^#/, '');
  if (!/^[\da-f]{6}$/i.test(clean)) return null;
  return [
    parseInt(clean.slice(0, 2), 16),
    parseInt(clean.slice(2, 4), 16),
    parseInt(clean.slice(4, 6), 16),
  ];
}

function channel(c: number): number {
  const s = c / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
}

export function luminance(hex: string): number {
  const rgb = parseHex(hex);
  if (!rgb) return 0.5;
  return 0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2]);
}

export function contrastRatio(a: string, b: string): number {
  const la = luminance(a);
  const lb = luminance(b);
  const hi = Math.max(la, lb);
  const lo = Math.min(la, lb);
  return (hi + 0.05) / (lo + 0.05);
}

/** Returns a readable ink color (preferred if >= 4.5:1, otherwise high-contrast dark or light). */
export function readableInk(bg: string, preferred: string): string {
  if (contrastRatio(bg, preferred) >= 4.5) return preferred;
  const dark = '#111827';
  const light = '#f8fafc';
  return contrastRatio(bg, dark) >= contrastRatio(bg, light) ? dark : light;
}

export function isDarkColor(hex: string): boolean {
  return luminance(hex) < 0.32;
}
