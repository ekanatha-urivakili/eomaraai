import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { renderSlide, type RenderOptions } from './engine/layouts';
import { FORMATS } from './engine/themes';

/** The arrow keys, Home and End in a list of tabs or of choices. */
export function selectWithKeys(event: KeyboardEvent<HTMLButtonElement>) {
  const role = event.currentTarget.getAttribute('role')!;
  const buttons = Array.from(event.currentTarget.closest('[role="tablist"], [role="radiogroup"]')?.querySelectorAll<HTMLButtonElement>(`[role="${role}"]`) ?? []);
  const at = buttons.indexOf(event.currentTarget);
  let next: number;
  switch (event.key) {
    case 'ArrowLeft': next = (at + buttons.length - 1) % buttons.length; break;
    case 'ArrowRight': next = (at + 1) % buttons.length; break;
    case 'ArrowUp': case 'ArrowDown':
      if (role !== 'radio') return;
      next = (at + buttons.length + (event.key === 'ArrowUp' ? -1 : 1)) % buttons.length;
      break;
    case 'Home': next = 0; break;
    case 'End': next = buttons.length - 1; break;
    default: return;
  }
  event.preventDefault();
  buttons[next]?.focus();
  buttons[next]?.click();
}

export const loadImage = (src: string) => new Promise<HTMLImageElement | null>((resolve) => {
  const img = new Image();
  img.onload = () => resolve(img);
  img.onerror = () => resolve(null);
  img.src = src;
});
/** The photo of a slide, once it is read. */
export function usePhoto(src: string | undefined): HTMLImageElement | null {
  const [photo, setPhoto] = useState<HTMLImageElement | null>(null);
  useEffect(() => {
    let current = true;
    setPhoto(null);
    if (src) void loadImage(src).then((img) => { if (current) setPhoto(img); });
    return () => { current = false; };
  }, [src]);
  return photo;
}

let sheet: HTMLCanvasElement | null = null; // slides are drawn in full size here, one after the other, and then made small
/** A small picture of a slide, drawn by the same code as the download. */
export function Thumb({ slide, index, total, format, themeId, density, brand, label, width }: Omit<RenderOptions, 'bgImage'> & { width: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const bgImage = usePhoto(slide.imageDataUrl);
  const spec = FORMATS[format];
  const height = Math.round((width * spec.height) / spec.width);
  useEffect(() => {
    const timer = setTimeout(() => {
      const g = canvas.current?.getContext('2d');
      if (!g) return;
      sheet ??= document.createElement('canvas');
      renderSlide(sheet, { slide, index, total, format, themeId, density, brand, label, bgImage });
      g.imageSmoothingQuality = 'high';
      g.drawImage(sheet, 0, 0, width * 2, height * 2);
    }, 120); // not at every key
    return () => clearTimeout(timer);
  }, [slide, index, total, format, themeId, density, brand, label, bgImage, width, height]);
  return <canvas ref={canvas} className="studio-mini" width={width * 2} height={height * 2} aria-hidden="true" />;
}
