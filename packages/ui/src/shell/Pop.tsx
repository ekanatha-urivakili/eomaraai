import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';

const ITEMS = '[role^="menuitem"]:not(:disabled)';

/** A menu at its button. Escape, a press beside it and leaving it with the keyboard close it. */
export function Pop({ label, face, className = '', panels, onKey, onClose, opener }: {
  label: string; face: ReactNode; className?: string; panels(close: () => void): ReactNode; onKey?(key: string, close: () => void): boolean; onClose?(): void; opener?: string;
}) {
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const close = (back = true) => { setOpen(false); onClose?.(); if (back) button.current?.focus(); };
  useEffect(() => {
    if (!open) return;
    (wrap.current?.querySelector<HTMLElement>('[role="menu"] [aria-checked="true"]') ?? wrap.current?.querySelector<HTMLElement>('[role="menu"] ' + ITEMS))?.focus();
    const beside = (e: PointerEvent) => { if (!wrap.current?.contains(e.target as Node)) close(false); };
    document.addEventListener('pointerdown', beside);
    return () => document.removeEventListener('pointerdown', beside);
  }, [open]);
  const keys = (e: KeyboardEvent) => {
    if (!open) return;
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); return; }
    if (e.key === 'Tab') { close(false); return; }
    const menu = (e.target as HTMLElement).closest('[role="menu"]');
    const items = [...(menu ?? wrap.current!.querySelector('[role="menu"]')!).querySelectorAll<HTMLElement>(ITEMS)].filter((el) => el.offsetParent !== null);
    const at = items.indexOf(document.activeElement as HTMLElement);
    const next = { ArrowDown: at + 1, ArrowUp: at - 1 + (at < 0 ? 1 : 0), Home: 0, End: items.length - 1 }[e.key];
    if (next !== undefined) { e.preventDefault(); items[(next + items.length) % items.length]?.focus(); return; }
    if (!e.metaKey && !e.ctrlKey && !e.altKey && onKey?.(e.key, close)) e.preventDefault();
  };
  return (
    <div className={'pop-wrap ' + className} ref={wrap} onKeyDown={keys}>
      <button ref={button} type="button" className="pop-btn" data-opens={opener} aria-label={label} aria-haspopup="menu" aria-expanded={open} onClick={() => (open ? close() : setOpen(true))}>{face}</button>
      {open && <div className="pop">{panels(() => close())}</div>}
    </div>
  );
}
