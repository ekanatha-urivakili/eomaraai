// Quiet hours and breaks. Both only remind: nothing is ever locked.

export interface Wellbeing { break_after: number; break_again: number; quiet: boolean; days: number[]; from: string; to: string }
export const CALM: Wellbeing = { break_after: 0, break_again: 10, quiet: false, days: [1, 2, 3, 4, 5, 6, 7], from: '22:00', to: '07:00' };

const minutes = (time: string) => { const [h = 0, m = 0] = time.split(':').map(Number); return h * 60 + m; };
/** days: 1 is Monday, and each is the day on which the quiet time begins. After midnight it still belongs to the day before. */
export function isQuiet(w: Wellbeing, now: Date): boolean {
  if (!w.quiet) return false;
  const [at, from, to] = [now.getHours() * 60 + now.getMinutes(), minutes(w.from), minutes(w.to)];
  const today = now.getDay() || 7;
  if (from === to) return w.days.includes(today);
  if (from < to) return at >= from && at < to && w.days.includes(today);
  return at >= from ? w.days.includes(today) : at < to && w.days.includes(today === 1 ? 7 : today - 1);
}

/** Counts the time in the app. A pause of five minutes is a break, however it came about. */
export function counter() {
  let seconds = 0, idle = 0;
  return {
    tick(active: boolean, by: number) { if (active) { seconds += by; idle = 0; } else { idle += by; if (idle >= 300) seconds = 0; } return seconds / 60; },
    rest() { seconds = 0; idle = 0; },
    again(after: number, more: number) { seconds = Math.max(0, after - more) * 60; },
  };
}
