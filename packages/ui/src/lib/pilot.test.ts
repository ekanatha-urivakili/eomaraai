import { expect, it } from 'vitest';
import { answerOf, atThisComputer, goesOn } from './pilot';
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
