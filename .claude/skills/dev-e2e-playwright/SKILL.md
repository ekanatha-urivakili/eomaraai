---
name: dev-e2e-playwright
description: Write and run the Playwright browser tests of the web app in packages/ui/e2e, for user stories, refusals, failed requests and keyboard use, with local screenshots. Use when a page or a flow is added or changed.
---
# Playwright end-to-end tests

The suite exists already: `packages/ui/e2e`, with `playwright.config.ts`, the helpers in `kit.ts` and the runner `run.sh`. Extend it. Never add a second configuration or a second folder of browser tests. The rules in `.claude/rules/quality/tests.md` apply too.

1. **Choose journeys** from the `AC:` lines of the user story. Test rules and edge cases lower down, as unit or API tests.
2. **Start from the kit**: call `watch()` once in each file, so an error in the page fails the test. Sign up a new person with `signUp`, and move with `tab`, `menu`, `newChat` and `section`.
3. **Name the test** as a sentence about behaviour. When it covers a confirmed requirement, add its ID as a tag: `test('…', { tag: '@US-1' }, async ({ page }) => { … })`. Run one ID with `npm run e2e -- --grep '@US-1\b'`: without `\b` it also runs US-10.
4. **Locate as a person would**: `getByRole`, `getByLabel`, `getByText`. Avoid CSS and XPath ([best practices](https://playwright.dev/docs/best-practices)).
5. **Use assertions that wait**: `await expect(locator).toBeVisible()`, not `expect(await locator.isVisible()).toBe(true)`. Never use a fixed sleep.
6. **Keep tests separate**: each creates its own made-up data, and passes alone, in any order and in parallel, on `phone` and `desktop`.
7. **Nothing real outside**: use the stand-ins that `run.sh` starts (model, GitHub, tool server), or `page.route`. Never point the tests at the data or the port of the owner's app.
8. **Cover** the main path, one refusal (no permission, wrong input or a limit reached), a failed request, a double submit, and use with the keyboard only.
9. **Accessibility**: check names, roles and focus in the test. A scan with `@axe-core/playwright` would be a new dependency: ask first (`agent-guardrails`).
10. **A flaky test is a bug**: find the cause. Don't hide it with retries, `test.skip` or a longer timeout.

## Run

In `packages/ui`:

```bash
npm run e2e                                              # builds, then runs everything in Chrome
npm run e2e -- -g "part of its name" --project=desktop   # one test, one size
SKIP_BUILD=1 npm run e2e                                 # only when nothing changed since the last build
```

Report the real pass, fail and flaky counts (`dev-testing`).

## Screenshots

- A failed test saves one by itself. For another moment: `await page.screenshot({ path: test.info().outputPath('approved.png'), fullPage: true })`. Remove that line again unless the test needs it.
- They are written to `packages/ui/test-results/`, which Git ignores and each run empties. Never commit them.
- Open them and look for a broken layout, wrong text, a missing state or private data.
- A picture supports a test. It doesn't replace an assertion.

Adapted from [Projects First Agent Skills](https://github.com/ekanatha-urivakili/projects-first-agent-skills/tree/main/.agents/skills/dev-e2e-playwright). Its starter files and GIF script are left out, because this repository has its own set-up.
