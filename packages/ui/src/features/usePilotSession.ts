import { useCallback, useEffect, useRef, useState } from 'react';
import { ApiError, api, messageOf } from '../api/client';
import type { AgentRun, PilotState } from '../api/types';
import { answerOf, echo, enough, goesOn, joined } from '../lib/pilot';
import { isRunActive, pilotModeCaption, resolvePilotMode } from '../lib/pilotMode';
import { readStored, store as keep } from '../lib/util';
import { app, toast } from '../state/app';
import { loadPilot } from '../state/pilot';
import { useStore } from '../state/store';
import { attend, cancelDictation, dictate, endAttending, isLoud, say, stopSpeaking, voice } from '../state/voice';

/**
 * Shared Pilot session state, voice loop, and run polling used by both
 * the classic Pilot page (/app/pilot) and the Live/Small particle screens.
 */
export function usePilotSession(pilot: PilotState, error = '', releaseWhenHidden = false) {
  const [runs, setRuns] = useState<AgentRun[]>([]);
  const [goal, setGoal] = useState('');
  const [hands, setHands] = useState(false);
  const [fresh, setFresh] = useState(false); // the next request starts from nothing
  const [busy, setBusy] = useState(false);
  const [model, setModelState] = useState(() => readStored<string>('eai.pilot.model', ''));
  const models = useStore(app, (s) => s.models);
  const preset = useStore(app, (s) => s.pilotGoal);
  const { mic, speaking, open } = useStore(voice, (s) => s);
  const run = runs[0];
  const active = isRunActive(run);

  const setModel = (value: string) => {
    setModelState(value);
    keep('eai.pilot.model', value);
  };

  const waiting = useRef('');
  const more = useRef<ReturnType<typeof setTimeout>>(undefined);
  const now = useRef({ run, hands, fresh, model, models, spoken: false, gone: false });
  now.current.run = run;
  now.current.hands = hands;
  now.current.fresh = fresh;
  now.current.model = model;
  now.current.models = models;

  const clearWords = useCallback(() => {
    clearTimeout(more.current);
    waiting.current = '';
  }, []);

  const releaseVoice = useCallback(() => {
    now.current.spoken = false;
    clearWords();
    endAttending();
    cancelDictation();
    stopSpeaking();
  }, [clearWords]);

  useEffect(() => {
    now.current.gone = false;
    const visibilityChanged = () => {
      if (document.hidden) releaseVoice();
    };
    if (releaseWhenHidden) document.addEventListener('visibilitychange', visibilityChanged);
    return () => {
      now.current.gone = true;
      if (releaseWhenHidden) document.removeEventListener('visibilitychange', visibilityChanged);
      releaseVoice();
    };
  }, [releaseVoice, releaseWhenHidden]);

  useEffect(() => {
    if (preset) {
      setGoal(preset);
      app.set({ pilotGoal: '' });
    }
  }, [preset]);

  const put = (next: AgentRun) => setRuns((l) => [next, ...l.filter((r) => r.id !== next.id)]);
  const staleHalted = useRef<string | null>(null);
  const all = useCallback(
    () => api<{ runs: AgentRun[] }>('/api/agent/runs?agent=pilot').then((d) => {
      if (staleHalted.current === null) {
        const first = d.runs[0];
        staleHalted.current = first?.state === 'halted' ? first.id : '';
      }
      setRuns(d.runs);
    }, () => undefined),
    [],
  );
  useEffect(() => { void all(); }, [all]);

  useEffect(() => {
    // a request can come from another window or the command line too
    const id = active ? run!.id : '';
    let live = true;
    let timer = 0;
    const step = async () => {
      try {
        if (id) {
          const next = await api<AgentRun>('/api/agent/runs/' + id);
          if (live) put(next);
        } else if (!document.hidden) {
          await all();
        }
      } catch { /* ignore transient poll errors */ }
      if (live) timer = window.setTimeout(step, id ? 350 : 4000);
    };
    timer = window.setTimeout(step, id ? 350 : 4000);
    return () => { live = false; clearTimeout(timer); };
  }, [active, run?.id, all]);

  const start = async (text: string, by?: 'voice') => {
    const words = text.trim();
    if (!words) return;
    now.current.spoken = by === 'voice';
    setBusy(true);
    try {
      const { run: last, fresh: startFresh, model: picked, models: allModels } = now.current;
      const r = await api<AgentRun & { stopped?: boolean; said?: string }>('/api/pilot/tasks', 'POST', {
        goal: words,
        by,
        model: picked && allModels?.models.includes(picked) ? picked : undefined,
        parent: !startFresh && goesOn(last) ? last!.id : undefined,
      });
      if (r.said) {
        toast(r.said);
        if (by) void say(r.said);
        void loadPilot();
      } else if (!r.stopped) {
        put(r);
        setFresh(false);
      }
      setGoal((g) => (g === text ? '' : g)); // what was typed meanwhile stays
    } catch (err) {
      toast(messageOf(err));
      if (by) void say(messageOf(err));
    }
    setBusy(false);
  };

  /** More words for what it does now. When that has just ended, they begin the next request. */
  const add = async (text: string, by?: 'voice') => {
    const r = now.current.run;
    if (!isRunActive(r)) {
      await start(text, by);
      return;
    }
    if (by) now.current.spoken = true;
    try {
      const got = await api<{ said?: string }>(`/api/pilot/tasks/${r!.id}/words`, 'POST', { text: text.trim() });
      if (got.said) {
        toast(got.said);
        void loadPilot();
      }
      setGoal((g) => (g === text ? '' : g)); // what was typed meanwhile stays
    } catch (err) {
      if (!(err instanceof ApiError) || err.code !== 'ended') {
        toast(messageOf(err));
        return;
      }
      const over = await api<AgentRun>('/api/agent/runs/' + r!.id).catch(() => null);
      if (over) {
        put(over);
        now.current.run = over;
      }
      await start(text, by);
    }
  };

  const stop = async (stopAll = true) => {
    if (stopAll) releaseVoice();
    else {
      clearWords();
      cancelDictation();
      stopSpeaking();
    }
    const r = now.current.run;
    if (isRunActive(r)) {
      try {
        put(await api<AgentRun>(`/api/agent/runs/${r!.id}/cancel`, 'POST'));
      } catch (err) {
        toast(messageOf(err));
      }
    }
  };

  const decide = async (approved: boolean, by?: 'voice', r = now.current.run) => {
    const p = r?.pending_approval;
    if (!r || !p || now.current.gone) return;
    const current = now.current.run;
    if (current?.id !== r.id || current.pending_approval?.step_id !== p.step_id || current.pending_approval.action_digest !== p.action_digest) {
      toast('Pilot is asking about a different step. Review the current question.');
      return;
    }
    if (!by) {
      cancelDictation();
      stopSpeaking();
    }
    setBusy(true);
    try {
      put(await api<AgentRun>(`/api/agent/runs/${r.id}/approvals/${p.step_id}`, 'POST', {
        approved,
        action_digest: p.action_digest,
        by,
      }));
    } catch (err) {
      if (err instanceof ApiError && err.code === 'needs_press') {
        void say('This step needs a press of the button.');
      }
      toast(messageOf(err));
    }
    setBusy(false);
  };

  const hear = (words: string) => {
    const r = now.current.run;
    const what = answerOf(words);
    if (what === 'stop') { void stop(); return; }
    if (!r?.pending_approval || !isRunActive(r)) { void add(words, 'voice'); return; }
    if (what) void decide(what === 'yes', 'voice');
    else void say('Please say yes or no.').then((ok) => { if (ok) listen(); });
  };

  const flush = () => {
    if (isLoud()) { more.current = setTimeout(flush, 300); return; }
    const words = waiting.current;
    waiting.current = '';
    if (words && !now.current.gone) void add(words, 'voice');
  };

  const overhear = (words: string, clear: boolean, over: string) => {
    if (now.current.gone || echo(words, over)) return;
    stopSpeaking();
    clearTimeout(more.current);
    const before = waiting.current;
    waiting.current = joined(before, words);
    const joinedAll = waiting.current;
    const r = now.current.run;
    const what = answerOf(joinedAll);
    const done = () => { waiting.current = ''; };
    if (enough(joinedAll)) {
      done();
      setHands(false);
      endAttending();
      if (before) void add(before, 'voice');
      return;
    }
    if (what === 'stop' && (isRunActive(r) || clear)) {
      done();
      if (isRunActive(r)) void stop(false);
      else { setHands(false); endAttending(); }
      return;
    }
    if (r?.pending_approval && isRunActive(r) && what) {
      done();
      void decide(what === 'yes', 'voice');
      return;
    }
    if (clear) flush();
    else more.current = setTimeout(flush, 900);
  };

  const heard = useRef(overhear);
  heard.current = overhear;

  const keepOn = (on: boolean) => {
    if (on && releaseWhenHidden && document.hidden) return;
    setHands(on);
    if (!on) { clearWords(); endAttending(); return; }
    now.current.spoken = true;
    void attend((...got) => heard.current(...got), (why) => {
      setHands(false);
      if (why) toast(why);
    });
  };

  const listen = () => {
    if (now.current.gone || now.current.hands || (releaseWhenHidden && document.hidden)) return;
    void dictate(hear, {
      pause: true,
      none: () => {
        setHands(false);
        toast('Nothing was heard, so it stopped listening.');
      },
    });
  };

  const pressMic = () => {
    if (open) { keepOn(false); return; }
    stopSpeaking();
    if (!active) now.current.spoken = true;
    if (mic === 'recording') void dictate(hear);
    else listen();
  };

  // What was asked by voice is answered by voice.
  const question = run?.pending_approval?.step_id ?? '';
  useEffect(() => {
    const p = now.current.run?.pending_approval;
    if (!question || !p || !now.current.spoken) return;
    void say(`${p.says}? ${p.by_voice ? 'Yes or no?' : 'This needs a press of the button. You can say no.'}`).then((ok) => {
      if (ok && now.current.run?.pending_approval?.step_id === question) listen();
    });
  }, [question]);

  const ended = run && !active ? run.id : '';
  useEffect(() => {
    if (!ended || !now.current.spoken) return;
    cancelDictation();
    now.current.spoken = now.current.hands;
    void say(now.current.run!.final_answer || now.current.run!.halt_reason || 'Done.').then((ok) => {
      if (ok && now.current.hands) now.current.spoken = true;
    });
  }, [ended]);

  const modeRun = run && run.state === 'halted' && run.id === staleHalted.current ? undefined : run;
  const modeInput = { mic, open, speaking, run: modeRun, error, pilotOn: pilot.on };
  const mode = resolvePilotMode(modeInput);
  const face = pilotModeCaption(mode, modeInput);
  const chosen = model && models?.models.includes(model) ? model : '';

  return {
    runs,
    run,
    active,
    goal,
    setGoal,
    hands,
    keepOn,
    fresh,
    setFresh,
    busy,
    model,
    setModel,
    chosen,
    models,
    mic,
    speaking,
    open,
    mode,
    face,
    start,
    add,
    stop,
    releaseVoice,
    decide,
    pressMic,
  };
}
