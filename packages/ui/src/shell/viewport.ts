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
    // The page is as tall as the screen (see “Frame” in styles.css). innerHeight is no measure: on the Home Screen of iOS it shrinks with the keyboard.
    const keyboard = root.offsetHeight - view.height > 120;
    root.toggleAttribute('data-keyboard', keyboard);
    if (keyboard) {
      root.style.setProperty('--app-h', view.height + 'px');
      root.style.setProperty('--app-top', view.offsetTop + 'px');
    } else {
      // The style sheet knows the height without the keyboard.
      root.style.removeProperty('--app-h');
      root.style.removeProperty('--app-top');
    }
  };
  const later = () => { if (!frame) frame = requestAnimationFrame(measure); };
  view.addEventListener('resize', later);
  view.addEventListener('scroll', later);
  measure();
}
