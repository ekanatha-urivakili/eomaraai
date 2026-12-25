import { useEffect, useState } from 'react';
import { counter, isQuiet } from '../lib/wellbeing';
import { app, beforeLeaving, navigate } from '../state/app';
import { useStore } from '../state/store';

const time = counter(); // of this page, however often the banner is drawn
let calm = 0; // the quiet hours are not shown again before this time
beforeLeaving(() => { time.rest(); calm = 0; });

/** Says that it is time for a break, or that the quiet hours have begun. It blocks nothing. */
export function Reminder() {
  const w = useStore(app, (s) => s.wellbeing);
  const [due, setDue] = useState(0);
  const [quiet, setQuiet] = useState(false);
  useEffect(() => {
    let last = Date.now();
    let prev = Date.now();
    const seen = () => { last = Date.now(); };
    for (const kind of ['pointerdown', 'keydown', 'wheel'] as const) addEventListener(kind, seen, { passive: true });
    const tick = () => {
      const now = Date.now();
      const by = Math.max(0, Math.round((now - prev) / 1000));
      prev = now;
      const minutes = time.tick(!document.hidden && now - last < 120_000, by);
      setDue(w.break_after && minutes >= w.break_after ? Math.floor(minutes) : 0);
      setQuiet(isQuiet(w, new Date()) && now > calm);
    };
    tick();
    const timer = setInterval(tick, 30_000);
    document.addEventListener('visibilitychange', tick);
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', tick);
      for (const kind of ['pointerdown', 'keydown', 'wheel'] as const) removeEventListener(kind, seen);
    };
  }, [w]);
  if (due) {
    return <div className="banner" role="status"><span>You have been here for {due} minutes. A short break is good for you.</span>
      <button className="btn sm" type="button" onClick={() => { time.again(w.break_after, w.break_again); setDue(0); }}>In {w.break_again} minutes</button>
      <button className="btn sm" type="button" onClick={() => { time.rest(); setDue(0); }}>I took one</button></div>;
  }
  if (!quiet) return null;
  return <div className="banner" role="status"><span>These are your quiet hours, until {w.to}. Banners and sounds are off.</span>
    <button className="btn sm" type="button" onClick={() => navigate('/app/settings/wellbeing')}>Change</button>
    <button className="btn sm" type="button" onClick={() => { calm = Date.now() + 3 * 3600_000; setQuiet(false); }}>Go on</button></div>;
}
