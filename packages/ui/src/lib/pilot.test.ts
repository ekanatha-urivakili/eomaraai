import { expect, it } from 'vitest';
import { answerOf, atThisComputer, echo, enough, goesOn, joined, looksAgain } from './pilot';
import { Quiet, withoutMarks } from './speech';

it('takes only a clear yes as a yes', () => {
  for (const t of ['Yes.', 'Yes, please.', 'OK', 'Okay, go ahead!', 'Do it.', 'Sure, thanks']) expect(answerOf(t), t).toBe('yes');
  for (const t of ['No.', 'No, not that one', "Don't do it.", 'Yes, no, wait', 'Not yet']) expect(answerOf(t), t).toBe('no');
  for (const t of ['Stop.', 'Yes, stop', 'cancel that']) expect(answerOf(t), t).toBe('stop');
  for (const t of ['', 'Yesterday was nice', 'yes and then delete everything', 'he said okay to them', 'Thank you.']) expect(answerOf(t), t).toBe('');
});
it('knows the computer of the engine', () => {
  expect(['localhost', '127.0.0.1', '[::1]'].every(atThisComputer)).toBe(true);
  expect(['localhost.evil.example', 'mac.local', '192.168.1.4'].some(atThisComputer)).toBe(false);
});
it('goes on from the last request for ten minutes', () => {
  const at = Date.parse('2026-01-01T10:00:00Z');
  const run = { created_at: '2026-01-01T10:00:00Z', state: 'done' };
  expect([goesOn(run, at + 9 * 60_000), goesOn(run, at + 11 * 60_000), goesOn({ ...run, state: 'thinking' }, at), goesOn(undefined)]).toEqual([true, false, false, false]);
});
it('hears when somebody has finished, also in a loud room', () => {
  for (const room of [0.0005, 0.01]) {
    const q = new Quiet();
    const heard: string[] = [];
    for (let ms = 0; ms < 5000; ms += 60) heard.push(q.hear(ms > 1000 && ms < 2000 ? room * 4 + 0.05 : room, ms));
    expect(heard.indexOf('ended') * 60).toBeGreaterThan(3200);
    expect(heard.indexOf('ended') * 60).toBeLessThan(3500);
  }
  const alone = new Quiet();
  let last = '';
  for (let ms = 0; ms < 9200; ms += 60) last = alone.hear(ms === 600 ? 0.3 : 0.001, ms); // a knock is not a word
  expect(last).toBe('nobody');
});
it('leaves the marks of sources out when it reads aloud', () => {
  expect(withoutMarks('It takes 14 days [1]. Trains take 7 [2, 3]. See [1](https://x.example).')).toBe('It takes 14 days. Trains take 7. See [1](https://x.example).');
});
it('does not take its own voice for a request, but hears somebody who interrupts it', () => {
  const saying = 'Presses “Send” in Mail? This needs a press of the button. You can say no.';
  for (const t of ['Presses send in mail.', 'You can say no', 'yes', 'this needs a press of the button']) expect(echo(t, saying), t).toBe(true);
  for (const t of ['Write it in blue instead', 'open the calendar', '']) expect(echo(t, saying), t).toBe(false);
  expect([echo('Open Notes', ''), echo('Yes.', ''), echo('No.', saying), echo('Stop!', saying)]).toEqual([false, false, false, false]);
});
it('puts the parts of a sentence together, and lets stop stand alone', () => {
  expect(joined('Write a note', 'about tea.')).toBe('Write a note about tea.');
  expect(joined('', 'Open Notes.')).toBe('Open Notes.');
  expect(joined('Write a note', 'Stop!')).toBe('Stop!');
  expect(enough(joined('in blue', 'Stop listening.'))).toBe(true); // or the microphone stays on
  expect(['Stop listening.', 'please stop listening', 'Stop', 'stop listening to the radio'].map(enough)).toEqual([true, true, false, false]);
});
it('knows the loudness of the room from the phrase before', () => {
  const q = new Quiet(700, Infinity, 0.001);
  expect(q.begun).toBe(false);
  const heard: string[] = [];
  for (let ms = 0; ms < 2400; ms += 60) heard.push(q.hear(ms < 900 ? 0.1 : 0.001, ms)); // somebody speaks at once
  expect(q.begun).toBe(true);
  expect(heard.indexOf('ended') * 60).toBeLessThan(1800);
});
it('notices that Pilot was switched off elsewhere while it listens behind another window', () => {
  const at = { hidden: false, on: true, hears: false, round: 1 };
  expect(looksAgain(at)).toBe(true);
  expect(looksAgain({ ...at, hidden: true })).toBe(false);
  expect(looksAgain({ ...at, hidden: true, hears: true })).toBe(true);
  expect([1, 2, 3, 4, 5].filter((round) => looksAgain({ ...at, on: false, round }))).toEqual([5]); // seldom while it is off
});
