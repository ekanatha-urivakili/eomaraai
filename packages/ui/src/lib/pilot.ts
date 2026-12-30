/** What somebody meant with a few spoken words, when Pilot has asked something. Everything unclear is nothing, never a yes. */
export function answerOf(words: string): 'yes' | 'no' | 'stop' | '' {
  const t = words.toLowerCase().replace(/[^\p{L}' ]+/gu, ' ').replace(/\s+/g, ' ').trim();
  if (/\b(stop|cancel|abort|halt)\b/.test(t)) return 'stop';
  if (/\b(no|nope|don't|do not|not|never|wait)\b/.test(t)) return 'no';
  return /^(yes|yeah|yep|yup|sure|ok|okay|go ahead|do it|go on|allow it|please do|correct)( (yes|please|sure|ok|okay|go ahead|do it|go on|allow it|thanks|thank you|that's right|that's fine))*$/.test(t) ? 'yes' : '';
}
/** The owner can give requests only at the computer itself. The engine checks this again. */
export const atThisComputer = (host = location.hostname) => /^(localhost|127\.0\.0\.1|\[::1\])$/.test(host);

/** Whether to ask the engine now if Pilot is still on: every time while it is on and the page is seen, and also behind other windows while the
 *  microphone is open, so that switching it off elsewhere closes the microphone. Seldom while it is off. */
export const looksAgain = (at: { hidden: boolean; on: boolean; hears: boolean; round: number }) => (at.hidden ? at.on && at.hears : at.on || at.round % 5 === 0);

/** A request goes on from the one before it for a while, so that “now save it” has a meaning. */
export const goesOn = (last: { created_at: string; state: string } | undefined, now = Date.now()) =>
  !!last && ['done', 'halted'].includes(last.state) && now - Date.parse(last.created_at) < 10 * 60 * 1000;

const wordsOf = (t: string) => t.toLowerCase().replace(/[’‘]/g, "'").match(/[\p{L}\p{N}']+/gu) ?? [];
/** Whether the microphone heard the computer itself: nearly all the words are among those that it was saying. A yes said over it never counts, because
 *  its own question has that word too. A no and a stop always count. */
export function echo(heard: string, saying: string): boolean {
  const answer = answerOf(heard);
  if (saying && answer === 'yes') return true;
  if ((answer === 'no' || answer === 'stop') && wordsOf(heard).length < 3) return false;
  const own = new Set(wordsOf(saying));
  const got = wordsOf(heard);
  return got.length > 0 && own.size > 0 && got.filter((w) => own.has(w)).length / got.length >= 0.75;
}
/** The words so far with the new ones. “Stop” and “stop listening” count alone, whatever was said before them. */
export const joined = (before: string, now: string) => (/^\W*(stop|cancel|halt|abort)\W*$/i.test(now) || enough(now) ? now : (before + ' ' + now).trim());
/** Ends listening, and not the task. */
export const enough = (words: string) => /^\W*(please\s+)?(stop|end|quit)\s+listening\W*$/i.test(words);
