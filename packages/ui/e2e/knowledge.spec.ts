import { expect, test, type Page, type TestInfo } from '@playwright/test';
import { ask, atHome, narrow, reply, signUp, tab, tools, watch } from './kit';

watch();

async function owner(page: Page, info: TestInfo) {
  await page.goto('/app/');
  await page.getByLabel('Email').fill(`admin-${info.project.name}@example.com`);
  await page.getByLabel('Password', { exact: true }).fill('password1');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await atHome(page);
}

test('answers come from a collection, with sources that open and a warning for what is not in them', async ({ page }) => {
  await signUp(page);
  await page.goto('/app/knowledge');
  await page.getByLabel('Name of a new collection').fill('Travel rules');
  await page.getByRole('button', { name: 'Create', exact: true }).click();
  await page.getByRole('button', { name: 'Write a text' }).click();
  await page.getByLabel('Name of the text').fill('Refunds');
  await page.getByLabel('Text', { exact: true }).fill('# Refunds\n\nRefunds are paid within 14 days after the request.');
  await page.getByRole('button', { name: 'Save the text' }).click();
  await expect(page.getByRole('button', { name: 'Take out: Refunds' })).toBeVisible();

  // Without a model: what a question finds.
  await page.getByLabel('Look into the documents').fill('When are refunds paid?');
  await page.getByRole('button', { name: 'Find', exact: true }).click();
  await page.locator('.hit summary').first().click();
  await expect(page.locator('.hit pre').first()).toContainText('within 14 days');

  await page.getByRole('button', { name: 'Ask about it' }).click();
  await expect(page.getByText('Answers come only from Travel rules')).toBeVisible();
  await ask(page, 'When are refunds paid?');
  await expect(reply(page)).toContainText('Refunds are paid within 14 days');
  await reply(page).getByRole('button', { name: /^Source 1: Refunds/ }).first().click();
  await expect(page.getByRole('dialog', { name: 'Source 1' })).toContainText('within 14 days after the request');
  await page.getByRole('dialog').getByRole('button', { name: 'Close' }).click();
  await expect(reply(page).getByRole('note')).toContainText('One statement is not fully in the sources');
  await expect(reply(page).getByRole('note')).toContainText('99');

  // All of it is still there after a reload, and a question that nothing answers gets no made-up answer.
  await page.reload();
  await expect(reply(page).getByRole('note')).toContainText('99');
  await expect(page.getByText('Answers come only from Travel rules')).toBeVisible();
  await ask(page, 'Which volcanoes erupted yesterday?');
  await expect(page.getByText(/Nothing in “Travel rules” fits this question/)).toBeVisible();
  await page.getByRole('button', { name: 'Stop answering from these documents' }).click();
  await expect(page.getByText('Answers come only from Travel rules')).toBeHidden();
  await ask(page, 'hello there');
  await expect(reply(page).last()).toContainText('Reply from fake:1b');
});

test('a collection is chosen beside the message box, and can be deleted', async ({ page }) => {
  await signUp(page);
  await page.evaluate(() => fetch('/api/knowledge', { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{"name":"House"}' }));
  await tools(page);
  await page.getByRole('button', { name: 'Answer from my documents' }).click();
  await page.getByRole('menuitemradio', { name: /House/ }).click();
  await expect(page.getByText('Answers come only from House')).toBeVisible();
  await page.goto('/app/knowledge');
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('How it works')).toBeVisible();
});

test.describe.serial('Pilot', () => {
test('Pilot Particle Live screen shows states, slide-in approvals, reduced motion, and compact layout', async ({ page }, info) => {
  if (narrow(page)) return;
  await owner(page, info);
  await page.goto('/app/pilot');
  await page.getByRole('button', { name: 'Practise first' }).click();
  await expect(page).toHaveURL(/\/app\/pilot\/live$/);
  await expect(page.locator('.particle-canvas')).toBeVisible();
  await expect(page.locator('.pilot-live')).toHaveAttribute('data-pilot-mode', 'idle');

  // Slide-in text input drawer submits a task and triggers the slide-in approval card.
  await page.getByRole('button', { name: 'Type a request' }).click();
  await page.getByLabel('What to do').fill('Send a mail to Ann');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByRole('alert')).toContainText('Opens Mail?');
  await expect(page.locator('.pilot-live')).toHaveAttribute('data-pilot-mode', 'awaiting_approval');
  await page.getByRole('alert').getByRole('button', { name: 'No' }).click();
  await expect(page.locator('.pilot-live')).toHaveAttribute('data-pilot-mode', 'idle');

  // Reduced motion swaps canvas for calm static orb (NF-11, CR-10).
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await expect(page.locator('.particle-static-orb')).toBeVisible();
  await expect(page.locator('.particle-canvas')).toHaveCount(0);
  await page.emulateMedia({ reducedMotion: 'no-preference' });

  // Compact desktop window fits cleanly at 320x420 with zero horizontal overflow (US-23, NF-12).
  await page.setViewportSize({ width: 320, height: 420 });
  await page.goto('/app/pilot/small');
  await expect(page.locator('.pilot-live.compact')).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);

  // Clean up: switch Pilot off.
  await page.getByRole('button', { name: 'Switch off' }).click();
  await expect(page.locator('.pilot-live-status')).toHaveText('Pilot is off');
});

test('the Pilot text drawer returns keyboard focus when closed', { tag: '@US-22' }, async ({ page }, info) => {
  if (narrow(page)) return;
  await owner(page, info);
  await page.route('**/api/agent/runs?agent=pilot', (route) => route.fulfill({ json: { runs: [] } }));
  await page.goto('/app/pilot');
  await page.getByRole('button', { name: 'Practise first' }).click();
  const type = page.getByRole('button', { name: 'Type a request' });
  await type.focus();
  await page.keyboard.press('Enter');
  const input = page.getByLabel('What to do');
  await expect(input).toBeFocused();
  const suggestion = page.getByRole('button', { name: 'Open Notes', exact: true });
  await expect(suggestion).toBeVisible();
  expect((await suggestion.boundingBox())!.height).toBeGreaterThanOrEqual(40);
  await page.keyboard.press('Escape');
  await expect(input).toHaveCount(0);
  await expect(type).toBeFocused();
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Close text input' }).click();
  await expect(type).toBeFocused();
  await page.getByRole('button', { name: 'Switch off' }).click();
});

test('the live screen keeps Yes, No and Stop in view, says results aloud, and notices a switch-off elsewhere', async ({ page }, info) => {
  if (narrow(page)) return; // Pilot takes one request at a time, so only one browser goes on
  await owner(page, info);
  const call = (method: string, path: string, body?: object) => page.evaluate(([m, p, b]) => fetch(p as string, { method: m as string, headers: { 'Content-Type': 'application/json' }, body: b ? JSON.stringify(b) : undefined }).then((r) => r.ok), [method, path, body] as const);
  expect(await call('PUT', '/api/pilot', { on: true, practice: true, mode: 'auto', apps: ['Mail'] })).toBe(true);
  expect(await call('POST', '/api/pilot/tasks', { goal: 'Send a mail to Ann' })).toBe(true);

  // The size with which the desktop app opens the small window, its smallest size, a phone, and a low window (RR-13, NF-12).
  for (const [path, width, height] of [['small', 400, 520], ['small', 320, 420], ['live', 390, 844], ['live', 1280, 600]] as const) {
    await page.setViewportSize({ width, height });
    await page.goto('/app/pilot/' + path);
    const asks = page.getByRole('alert');
    await expect(asks).toContainText('Presses “Send” in Mail?');
    for (const button of [asks.getByRole('button', { name: 'Yes, do it' }), asks.getByRole('button', { name: 'No' }), page.getByRole('button', { name: 'Stop', exact: true }), page.getByRole('button', { name: 'Talk to Pilot' }), page.getByRole('button', { name: 'Switch off' })]) {
      await expect(button, `${path} ${width}x${height}`).toBeInViewport({ ratio: 1 });
      expect((await button.boundingBox())!.height, `${path} ${width}x${height}`).toBeGreaterThanOrEqual(40);
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  }

  // With the text field open too, the line that says what Pilot does is not cut off.
  await page.setViewportSize({ width: 1180, height: 740 });
  await page.getByRole('button', { name: 'Type a request' }).click();
  await expect(page.getByPlaceholder(/^Say more/)).toBeVisible();
  await expect(page.locator('.pilot-live-status')).toBeInViewport({ ratio: 1 });

  await page.getByRole('alert').getByRole('button', { name: 'No' }).click();
  await expect(page.getByRole('status').filter({ hasText: 'The mail is not sent, because you said no.' })).toBeVisible();
  await page.getByRole('button', { name: 'Start fresh' }).click();
  await expect(page.getByText('The next request starts from nothing.')).toBeVisible();

  // Another device or the menu bar switches it off: this page has to let go of the microphone (SR-20).
  expect(await call('PUT', '/api/pilot', { apps: [] })).toBe(true); // the next test is asked about Mail again
  expect(await call('DELETE', '/api/pilot')).toBe(true);
  await expect(page.locator('.pilot-live-status')).toHaveText('Pilot is off', { timeout: 8000 });
});

test('Full Control is off until it is switched on, asks in a terminal, and takes its apps along when it goes', { tag: ['@US-24', '@SR-22'] }, async ({ page }, info) => {
  if (narrow(page)) return;
  await owner(page, info);
  const put = (body: object) => page.evaluate((b) => fetch('/api/pilot', { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(b) }).then((r) => r.status), body);
  const state = () => page.evaluate(() => fetch('/api/pilot').then((r) => r.json()).then((r) => r.pilot));
  expect(await put({ on: true, practice: true, mode: 'auto', apps: ['Notes'] })).toBe(200);
  expect(await put({ apps: ['Terminal'] })).toBe(400);

  await page.goto('/app/pilot');
  const full = page.getByRole('switch', { name: 'Full Control mode' });
  await expect(full).not.toBeChecked();
  await full.click();
  await expect(full).toBeChecked();
  await expect(page.locator('.chip', { hasText: 'Full control' })).toBeVisible();
  expect(await put({ apps: ['1Password'] })).toBe(400);
  expect(await put({ apps: ['Notes', 'Terminal'] })).toBe(200);

  // The badge fits into the smallest window.
  await page.setViewportSize({ width: 320, height: 420 });
  await page.goto('/app/pilot/small');
  await expect(page.locator('.pilot-live-full')).toBeInViewport({ ratio: 1 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);

  await page.setViewportSize({ width: 1180, height: 740 });
  await page.goto('/app/pilot');
  await full.click();
  await expect(full).not.toBeChecked();
  await expect(page.locator('.chip', { hasText: 'Full control' })).toHaveCount(0);
  await expect.poll(async () => (await state()).apps).toEqual(['Notes']);

  expect(await put({ apps: [], mode: 'ask' })).toBe(200);
  await page.evaluate(() => fetch('/api/pilot', { method: 'DELETE' }));
});

test('Pilot releases capture when hidden or leaving Live and uses a still orb when off', { tag: '@SR-20' }, async ({ page }, info) => {
  if (narrow(page)) return;
  await owner(page, info);
  await page.route('**/api/models', async (route) => {
    const response = await route.fetch();
    await route.fulfill({ json: { ...await response.json(), voice: true } });
  });
  await page.addInitScript(() => {
    let hidden = false;
    const tracks: MediaStreamTrack[] = [];
    const contexts: AudioContext[] = [];
    Object.defineProperty(document, 'hidden', { get: () => hidden });
    Object.assign(window, {
      setPilotHidden(value: boolean) {
        hidden = value;
        document.dispatchEvent(new Event('visibilitychange'));
      },
      pilotCaptureState: () => ({
        tracks: tracks.map((track) => track.readyState),
        contexts: contexts.map((context) => context.state),
      }),
    });
    window.AudioContext = class extends AudioContext {
      constructor() {
        super();
        contexts.push(this);
      }
    };
    navigator.mediaDevices.getUserMedia = async () => {
      const source = new window.AudioContext();
      const stream = source.createMediaStreamDestination().stream;
      tracks.push(...stream.getTracks());
      await source.close();
      return stream;
    };
  });
  const capture = () => page.evaluate(() => (window as unknown as {
    pilotCaptureState(): { tracks: string[]; contexts: string[] };
  }).pilotCaptureState());
  const hide = (value: boolean) => page.evaluate((hidden) => (window as unknown as {
    setPilotHidden(value: boolean): void;
  }).setPilotHidden(hidden), value);

  await page.goto('/app/pilot');
  await page.getByRole('button', { name: 'Practise first' }).click();
  await expect(page).toHaveURL(/pilot\/live$/);
  const keep = page.getByRole('switch', { name: 'Keep listening' });
  await keep.click();
  await expect.poll(capture).toMatchObject({ tracks: ['live'] });
  await hide(true);
  await expect(keep).toHaveAttribute('aria-checked', 'false');
  await expect.poll(capture).toEqual({ tracks: ['ended'], contexts: ['closed', 'closed'] });
  await hide(false);
  await expect(keep).toHaveAttribute('aria-checked', 'false');

  await page.getByRole('button', { name: 'Talk to Pilot' }).click();
  await expect(page.getByRole('button', { name: 'I am done' })).toBeVisible();
  await page.getByRole('button', { name: 'Controls' }).click();
  await expect.poll(capture).toEqual({ tracks: ['ended', 'ended'], contexts: ['closed', 'closed', 'closed', 'closed'] });

  await page.goto('/app/pilot/small');
  await expect(page.locator('.particle-canvas')).toBeVisible();
  await page.getByRole('button', { name: 'Switch off' }).click();
  const live = page.getByRole('region', { name: 'Pilot Live' });
  await expect(live.getByRole('status').filter({ hasText: /^Pilot is off$/ })).toBeVisible();
  await expect(page.locator('.particle-static-orb')).toBeVisible();
  await expect(page.locator('.particle-canvas')).toHaveCount(0);
});

test('Switch off does not wait for a separate task cancellation', { tag: '@RR-13' }, async ({ page }, info) => {
  if (narrow(page)) return;
  await owner(page, info);
  await page.goto('/app/pilot');
  await page.getByRole('button', { name: 'Practise first' }).click();
  await page.getByRole('button', { name: 'Type a request' }).click();
  await page.getByLabel('What to do').fill('Send a mail to Ann');
  await page.getByLabel('What to do').press('Enter');
  await expect(page.getByRole('alert')).toContainText('Opens Mail?');
  let release = () => {};
  const blocked = new Promise<void>((resolve) => { release = resolve; });
  await page.route('**/api/agent/runs/*/cancel', async (route) => { await blocked; await route.abort(); });
  try {
    await page.getByRole('button', { name: 'Switch off' }).click();
    await expect(page.getByRole('button', { name: 'Practise first' })).toBeVisible();
  } finally {
    release();
  }
});

test('Always allow applies only to the question shown when pressed', { tag: '@RR-13' }, async ({ page }, info) => {
  if (narrow(page)) return;
  await owner(page, info);
  await page.goto('/app/pilot');
  await page.getByRole('button', { name: 'Practise first' }).click();
  const setPractice = (settings: object) => page.evaluate((body) =>
    fetch('/api/pilot', { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }).then((r) => r.ok), settings);
  const original = await page.evaluate(() => fetch('/api/pilot').then((r) => r.json()).then(({ pilot }) => ({ mode: pilot.mode, apps: pilot.apps })));
  expect(await setPractice({ mode: 'ask', apps: [] })).toBe(true);
  await page.reload();
  await page.getByRole('button', { name: 'Type a request' }).click();
  const input = page.getByLabel('What to do');
  await input.fill('Send a mail to Ann');
  await input.press('Enter');
  const question = page.getByRole('alert', { name: 'Pilot approval' });
  await expect(question).toContainText('Opens Mail?');

  let finishSave = () => {};
  const waiting = new Promise<void>((resolve) => { finishSave = resolve; });
  await page.route('**/api/pilot', async (route) => {
    if (route.request().method() !== 'PUT') { await route.continue(); return; }
    const response = await route.fetch();
    await waiting;
    await route.fulfill({ response });
  });
  const saving = page.waitForRequest((request) => request.url().endsWith('/api/pilot') && request.method() === 'PUT');
  await question.getByRole('button', { name: 'Yes, and always allow Mail' }).click();
  try {
    await saving;
    // The other window answers while the first window is still waiting for its settings response.
    const another = await page.context().newPage();
    await another.goto('/app/pilot/live');
    const itsQuestion = another.getByRole('alert', { name: 'Pilot approval' });
    await expect(itsQuestion).toContainText('Opens Mail?');
    await itsQuestion.getByRole('button', { name: 'Yes, do it' }).click();
    await expect(question).toContainText(/Writes .* into “To” in Mail\?/);
    await another.close();
    finishSave();
    await expect(page.getByText('Pilot is asking about a different step. Review the current question.')).toBeVisible();
    await expect(question).toContainText(/Writes .* into “To” in Mail\?/);
    await question.getByRole('button', { name: 'No' }).click();
    expect(await setPractice(original)).toBe(true);
    await page.getByRole('button', { name: 'Switch off' }).click();
  } finally {
    finishSave();
  }
});

test('Pilot works on the practice computer, asks before it sends, and stops', async ({ page }, info) => {
  test.setTimeout(90_000); // one long talk, because Pilot takes one request at a time
  if (narrow(page)) {
    // Both browsers share one Pilot. The phone only looks at a pretend one, or it would switch off the other in the middle of a test.
    let on = false;
    await page.route(/\/api\/pilot(\?|$)/, async (route) => {
      const method = route.request().method();
      if (method === 'PUT' && route.request().postDataJSON().on) on = true;
      if (method === 'DELETE') on = false;
      const real = await (await route.fetch({ method: 'GET', postData: '' })).json();
      if (real.pilot) Object.assign(real.pilot, { on, practice: true });
      else Object.assign(real, { on, task: null });
      await route.fulfill({ json: real });
    });
  }
  await owner(page, info);
  await page.goto('/app/pilot');
  await expect(page.getByText('It takes no pictures of your screen, unless you switch that on.')).toBeVisible();
  await page.getByRole('button', { name: 'Practise first' }).click();
  // Turning Pilot on opens the full-screen particle live screen (/app/pilot/live).
  await expect(page).toHaveURL(/\/app\/pilot\/live$/);
  await expect(page.getByText('Practice computer: nothing real happens')).toBeVisible();
  await expect(page.locator('.pilot-live')).toHaveAttribute('data-pilot-mode', 'idle');
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  if (narrow(page)) { await page.getByRole('button', { name: 'Switch off' }).click(); await expect(page.getByRole('button', { name: 'Practise first' })).toBeVisible(); return; } // one request at a time, so only one browser goes on
  // Switch to classic Pilot controls page to exercise full settings and voice workflow.
  await page.getByRole('button', { name: 'Controls' }).click();
  await expect(page).toHaveURL(/\/app\/pilot$/);
  // The tests before this one left a request about a mail, and the offer to go on from it comes a moment after the page.
  const startFresh = page.getByRole('button', { name: 'Start fresh' });
  await startFresh.waitFor({ timeout: 3000 }).then(() => startFresh.click(), () => {});

  const goal = page.getByLabel('What to do');
  // An app that was named opens at once. The question comes when there is something to do in it.
  await goal.fill('Open Notes');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByText('Notes is open. This is the practice computer, so nothing real was opened.')).toBeVisible();

  const steps = page.getByLabel('Steps inside apps');
  await steps.selectOption({ label: 'Ask for risky steps' }); // the engine keeps the choice, so it shows a moment later
  await expect(steps).toHaveValue('auto');
  await goal.fill('Write Buy milk into my note and save it');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByRole('alert')).toContainText('Opens Notes?');
  await page.getByRole('button', { name: 'Yes, and always allow Notes' }).click();
  await expect(page.getByText('The note is written and saved.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Ask again for Notes' })).toBeVisible();
  await page.getByText(/^Steps \(/).click();
  await expect(page.getByRole('listitem').filter({ hasText: 'Presses “Save” in Notes' })).toContainText('allowed');

  // A website opens without a model. Here it is a pretend one, and the page says so and offers the real apps.
  await goal.fill('Open argos.co.uk in browser on Chrome.');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByText('argos.co.uk is open in Browser. This is the practice computer, so nothing real was opened.')).toBeVisible();
  await page.getByRole('button', { name: 'Try it on my real apps' }).click();
  await expect(page.getByRole('dialog')).toContainText('Let Pilot use this computer?'); // a test never says yes to that
  await page.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByText('Practice computer: nothing real happens')).toBeVisible();

  await page.getByRole('button', { name: 'Start fresh' }).click();
  await goal.fill('Send a mail to Ann');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByRole('alert')).toContainText('Opens Mail?');
  await page.getByRole('button', { name: 'Yes, do it' }).click();
  await expect(page.getByRole('alert')).toContainText('Presses “Send” in Mail?');
  await expect(page.getByRole('alert')).toContainText('A spoken yes does not count for this step.');
  await page.getByRole('alert').getByRole('button', { name: 'No' }).click();
  await expect(page.getByRole('group', { name: 'Request' }).getByText('The mail is not sent, because you said no.')).toBeVisible();

  // By voice. The microphone hears a tone, and the words come from here in place of Whisper.
  let words = '';
  await page.route('**/api/voice/transcriptions?for=pilot', (r) => r.fulfill({ json: { text: words } }));
  await page.evaluate(() => {
    speechSynthesis.getVoices = () => []; // a test does not talk
    navigator.mediaDevices.getUserMedia = async () => { // a microphone that hears a tone
      const sound = new AudioContext(), tone = sound.createOscillator(), out = sound.createMediaStreamDestination();
      tone.connect(out); tone.start(); await sound.resume();
      return out.stream;
    };
  });
  await page.route('**/api/models', async (r) => { const got = await r.fetch(); await r.fulfill({ json: { ...await got.json(), voice: true } }); }); // Whisper is not here
  const tell = async (text: string) => {
    words = text;
    const done = page.getByRole('button', { name: 'I am done' });
    if (!(await done.isVisible())) await page.getByRole('button', { name: 'Talk to Pilot' }).click();
    await expect(done).toHaveAttribute('aria-pressed', 'true');
    await page.waitForTimeout(400); // something to hear
    await done.click();
  };
  await page.getByRole('button', { name: 'Start fresh' }).click();
  await tell('Send a mail to Ann.');
  await expect(page.getByRole('alert')).toContainText('Opens Mail?');
  await tell('Yes.');
  await expect(page.getByRole('alert')).toContainText('Presses “Send” in Mail?');
  await tell('Yes.');
  await expect(page.getByText(/needs a press of the button|press the button/i).first()).toBeVisible();
  await expect(page.getByRole('alert')).toContainText('Presses “Send” in Mail?'); // still waiting, nothing was sent
  await tell('No.');
  await expect(page.getByRole('group', { name: 'Request' }).getByText('The mail is not sent, because you said no.')).toBeVisible();

  // Said while it works: it takes that up, and shows it among the steps.
  await page.getByRole('button', { name: 'Start fresh' }).click();
  await goal.fill('Think about it');
  await page.getByRole('button', { name: 'Do it' }).click();
  await goal.fill('in blue, please');
  await page.getByRole('button', { name: 'Say it' }).click({ timeout: 5000 });
  await expect(page.getByText('It is blue now.')).toBeVisible();
  await page.getByText(/^Steps \(/).click();
  await expect(page.getByRole('listitem').filter({ hasText: 'You added: “in blue, please”' })).toBeVisible();

  // Listening all the time: what is said starts a request, more words steer it, and “stop listening” ends it.
  // Turning “in blue” into text takes long here, so “stop listening” comes right after it.
  const heardAll: string[] = [];
  const nextWords: string[] = [];
  await page.route('**/api/voice/transcriptions?for=pilot', async (r) => { const text = nextWords.shift() ?? ''; if (text) heardAll.push(text); if (text === 'in blue') await new Promise((ok) => setTimeout(ok, 2200)); return r.fulfill({ json: { text, clear: /^(Open|Stop)/.test(text) } }); });
  await page.evaluate(() => {
    navigator.mediaDevices.getUserMedia = async () => { // a word, a pause, a word, and so on
      const sound = new AudioContext(), tone = sound.createOscillator(), loud = sound.createGain(), out = sound.createMediaStreamDestination();
      tone.connect(loud).connect(out); tone.start(); await sound.resume();
      loud.gain.value = 0;
      const say = () => { loud.gain.value = 0.6; setTimeout(() => { loud.gain.value = 0; }, 500); };
      const t = setInterval(say, 2000); setTimeout(say, 500);
      out.stream.getTracks().forEach((x) => { const end = x.stop.bind(x); x.stop = () => { clearInterval(t); end(); }; });
      return out.stream;
    };
  });
  const keep = page.getByRole('switch', { name: 'Keep listening' });
  nextWords.push('Think about it', 'in blue', 'Stop listening');
  await keep.click();
  await expect(page.getByRole('button', { name: 'Stop listening' })).toBeVisible();
  await expect(page.getByText('It is blue now.')).toBeVisible();
  await expect(keep).not.toBeChecked();
  await expect(page.getByRole('button', { name: 'Talk to Pilot' })).toBeVisible();
  expect(heardAll).toEqual(['Think about it', 'in blue', 'Stop listening']);

  // A task that is stopped elsewhere, while it keeps listening: the words still say that the microphone is open (LR-22).
  await page.getByRole('button', { name: 'Start fresh' }).click();
  await goal.fill('Send a mail to Ann');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByRole('alert')).toBeVisible();
  await keep.click();
  await expect(page.getByRole('button', { name: 'Stop listening' })).toBeVisible();
  await page.evaluate(async () => { const { task } = await (await fetch('/api/pilot?brief=1')).json(); await fetch(`/api/agent/runs/${task.id}/cancel`, { method: 'POST' }); });
  await expect(page.getByRole('status').filter({ hasText: 'Pilot stopped. Still listening…' })).toBeVisible();
  await keep.click();
  await expect(page.getByRole('status').filter({ hasText: /^Pilot stopped$/ })).toBeVisible();

  // It keeps a note, and forgets it again.
  await goal.fill('Remember that I like short notes');
  await page.getByRole('button', { name: 'Do it' }).click();
  const notes = page.getByRole('list', { name: 'Notes of Pilot' });
  await expect(notes).toContainText('I like short notes');
  await page.getByRole('button', { name: 'Forget: I like short notes' }).click();
  await expect(notes).toBeHidden();
  await page.getByLabel('Instructions for every request').fill('Keep it short.');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('Saved', { exact: true })).toBeVisible();
  await page.getByLabel('Pace').selectOption({ label: 'Fast' });
  await expect(page.getByLabel('Pace')).toHaveValue('fast');

  // The small window of the desktop app renders the compact particle HUD with voice, type drawer, and stop.
  await page.goto('/app/pilot/small');
  await expect(page.getByRole('button', { name: 'Talk to Pilot' })).toBeVisible();
  await expect(page.getByRole('link', { name: 'Create' })).toHaveCount(0);
  await expect(page.locator('.pilot-live.compact')).toBeVisible();
  await page.getByRole('button', { name: 'Type a request' }).click();
  await goal.fill('Open Notes');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByRole('group', { name: 'Request' })).toContainText(/Open Notes\s*Done/);
  await page.goto('/app/pilot');

  // Opening asks too, when it was set that way.
  await page.getByLabel('Opening apps and websites').selectOption({ label: 'Ask first' });
  await expect(page.getByLabel('Opening apps and websites')).toHaveValue('ask');
  await goal.fill('Open Mail');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByRole('alert')).toContainText('You chose to be asked before anything opens.');
  await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(page.getByText('Stopped', { exact: true })).toBeVisible();

  // Another page says that Pilot waits, and can stop it.
  await goal.fill('Open Mail');
  await page.getByRole('button', { name: 'Do it' }).click();
  await expect(page.getByRole('alert')).toContainText('Opens Mail?');
  await tab(page, 'Create');
  const bar = page.getByRole('status').filter({ hasText: 'Pilot needs your answer: Open Mail' });
  await expect(bar).toBeVisible();
  await bar.getByRole('button', { name: 'Answer' }).click();
  await expect(page).toHaveURL(/\/app\/pilot\/live$/);
  await expect(page.getByRole('alert')).toContainText('Opens Mail?');
  await page.getByRole('button', { name: 'Controls' }).click();
  await tab(page, 'Create');
  await bar.getByRole('button', { name: 'Stop Pilot' }).click();
  await expect(bar).toBeHidden();

  // The settings and the sidebar show the same, and switch it.
  await page.goto('/app/settings/pilot');
  await expect(page.getByLabel('Opening apps and websites')).toHaveValue('ask');
  await page.getByLabel('Opening apps and websites').selectOption({ label: 'Without asking' });
  await expect(page.getByLabel('Opening apps and websites')).toHaveValue('free');
  const side = page.getByRole('switch', { name: 'Pilot on or off' });
  const set = page.getByRole('switch', { name: 'Pilot', exact: true });
  await expect(side).toBeChecked();
  await side.click();
  await expect(set).not.toBeChecked();
  await set.click(); // it was on the practice computer, so no real app is at stake; opens live screen
  await expect(page).toHaveURL(/\/app\/pilot\/live$/);
  await page.goto('/app/settings/pilot');
  await expect(side).toBeChecked();
  await page.getByRole('switch', { name: 'Practice computer' }).click();
  await expect(page.getByRole('dialog')).toContainText('Let Pilot use this computer?');
  await page.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByRole('switch', { name: 'Practice computer' })).toBeChecked();
  await page.getByRole('link', { name: 'Pilot', exact: true }).first().click();
  await page.getByRole('button', { name: 'Switch off' }).click();
  await expect(page.getByRole('button', { name: 'Practise first' })).toBeVisible();
});
});

test('the page of Pilot says how to use it by voice', async ({ page }, info) => {
  await owner(page, info);
  await page.goto('/app/pilot');
  const how = page.getByText('How to control this computer by voice');
  await expect(how).toBeVisible();
  if (!(await page.getByRole('cell', { name: '“Stop”' }).isVisible())) await how.click(); // closed while Pilot is on
  await expect(page.getByRole('cell', { name: '“Open Notes”' })).toBeVisible();
  await expect(page.getByRole('cell', { name: '“Open VS Code”' })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  // The guide has it under the words that somebody would look for.
  await page.goto('/app/guide');
  await page.getByRole('searchbox').filter({ visible: true }).first().fill('voice commands');
  await expect(page.getByText('How do I control my laptop with voice commands?')).toBeVisible();
});

test('somebody who does not own the computer cannot use Pilot', async ({ page }) => {
  await signUp(page);
  const said = await page.evaluate(async () => (await fetch('/api/pilot', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: '{"on":true}' })).status);
  expect(said).toBe(403);
});
