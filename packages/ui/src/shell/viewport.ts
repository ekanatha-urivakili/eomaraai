// iOS puts the keyboard over the page and scrolls it, instead of making it smaller. The app follows the part
// that can be seen, so that the message box stays above the keyboard.
export function trackKeyboard(): void {
  const view = window.visualViewport;
  if (!view) return;
  const root = document.documentElement;
  let frame = 0;
  const measure = () => {
    frame = 0;
    if (view.scale > 1.01) return; // zoomed in by hand
    const keyboard = window.innerHeight - view.height > 120;
    root.toggleAttribute('data-keyboard', keyboard);
    if (keyboard) {
      root.style.setProperty('--app-h', view.height + 'px');
      root.style.setProperty('--app-top', view.offsetTop + 'px');
    } else {
      // Let `.app` use `inset: 0` when the keyboard is closed so iOS standalone PWAs do not leave an extra gap under the tab bar.
      root.style.removeProperty('--app-h');
      root.style.removeProperty('--app-top');
    }
  };
  const later = () => { if (!frame) frame = requestAnimationFrame(measure); };
  view.addEventListener('resize', later);
  view.addEventListener('scroll', later);
  measure();
}
