---
paths:
  - "packages/ui/**/*.{ts,tsx,css,html,mjs}"
---

# Web app and PWA

- React and React DOM are the only runtime dependencies. Think twice before adding another.
- Requests go through `api()` in `src/api/client.ts`, which names the profile of the page. For a request that cannot, add `asMe()` to its headers.
- The shapes of replies are in `src/api/types.ts`, and `samples.json` is checked against them by `tsc`. Change both with the API.
- Never use `dangerouslySetInnerHTML`, `innerHTML` or `eval`: `rules.test.ts` fails. Markdown goes through `src/markdown`.
- A field for a password or a key is a `SecretField`: `secrets.test.ts` fails otherwise.
- Colours, page widths and scrollbars come from custom properties in `styles.css`, and `styles.test.ts` guards some of them.
- Shared state is in `src/state`, pure logic with unit tests in `src/lib`, pages in `src/features`, the frame of the app in `src/shell`.
- Every screen works at 390 px with touch and at 1280 px, in light and dark, and with the keyboard. Give controls an accessible name: the browser tests find them by role and name.
- Icons are drawn by `e2e/icons.mjs`. Change the shapes there, not the pictures.
- A new feature gets an example in `src/features/guideData.ts`.
