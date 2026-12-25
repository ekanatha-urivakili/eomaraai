/** What somebody meant with a few spoken words, when Pilot has asked something. Everything unclear is nothing, never a yes. */
export function answerOf(words: string): 'yes' | 'no' | 'stop' | '' {
  const t = words.toLowerCase().replace(/[^\p{L}' ]+/gu, ' ').replace(/\s+/g, ' ').trim();
  if (/\b(stop|cancel|abort|halt)\b/.test(t)) return 'stop';
  if (/\b(no|nope|don't|do not|not|never|wait)\b/.test(t)) return 'no';
  return /^(yes|yeah|yep|yup|sure|ok|okay|go ahead|do it|go on|allow it|please do|correct)( (yes|please|sure|ok|okay|go ahead|do it|go on|allow it|thanks|thank you|that's right|that's fine))*$/.test(t) ? 'yes' : '';
}
/** The owner can give requests only at the computer itself. The engine checks this again. */
export const atThisComputer = (host = location.hostname) => /^(localhost|127\.0\.0\.1|\[::1\])$/.test(host);

/** A request goes on from the one before it for a while, so that “now save it” has a meaning. */
export const goesOn = (last: { created_at: string; state: string } | undefined, now = Date.now()) =>
  !!last && ['done', 'halted'].includes(last.state) && now - Date.parse(last.created_at) < 10 * 60 * 1000;
