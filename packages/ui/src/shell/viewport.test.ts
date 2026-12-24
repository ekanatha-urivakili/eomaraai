import { describe, expect, it, vi } from 'vitest';
import { trackKeyboard } from './viewport';

describe('trackKeyboard', () => {
  it('only sets --app-h and --app-top while the virtual keyboard is open', () => {
    const attrs = new Set<string>();
    const style = new Map<string, string>();
    const listeners: Record<string, () => void> = {};
    const view = {
      height: 810,
      offsetTop: 0,
      scale: 1,
      addEventListener: (ev: string, fn: () => void) => { listeners[ev] = fn; },
    };

    vi.stubGlobal('window', { get innerHeight() { return view.height; }, visualViewport: view });
    vi.stubGlobal('document', {
      documentElement: {
        offsetHeight: 844, // as tall as the screen, while innerHeight of an iOS app on the Home Screen shrinks with the keyboard
        toggleAttribute: (name: string, force: boolean) => {
          if (force) attrs.add(name);
          else attrs.delete(name);
        },
        style: {
          setProperty: (k: string, v: string) => style.set(k, v),
          removeProperty: (k: string) => style.delete(k),
        },
      },
    });
    let queued: (() => void) | null = null;
    vi.stubGlobal('requestAnimationFrame', (fn: () => void) => { queued = fn; return 1; });
    const flush = () => { const fn = queued; queued = null; fn?.(); };

    trackKeyboard();
    // Closed keyboard (even if visualViewport is 34px shorter than the page on iOS PWA)
    expect(attrs.has('data-keyboard')).toBe(false);
    expect(style.has('--app-h')).toBe(false);
    expect(style.has('--app-top')).toBe(false);

    // Virtual keyboard opens
    view.height = 500;
    view.offsetTop = 12;
    listeners.resize?.();
    flush();
    expect(attrs.has('data-keyboard')).toBe(true);
    expect(style.get('--app-h')).toBe('500px');
    expect(style.get('--app-top')).toBe('12px');

    // Virtual keyboard closes again
    view.height = 810;
    view.offsetTop = 0;
    listeners.resize?.();
    flush();
    expect(attrs.has('data-keyboard')).toBe(false);
    expect(style.has('--app-h')).toBe(false);
    expect(style.has('--app-top')).toBe(false);
  });
});
