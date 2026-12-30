import { useEffect, useRef, useState, type FormEvent } from 'react';
import type { PilotState } from '../api/types';
import { goesOn } from '../lib/pilot';
import { MODE_PALETTES } from '../lib/pilotMode';
import { Icon } from '../shell/Icon';
import { navigate, providerOf } from '../state/app';
import { pilotOff, switchPilot, useReal } from '../state/pilot';
import { Failure, useElsewhere } from './parts';
import { ParticleAgent } from './ParticleAgent';
import { Permission } from './PilotParts';
import { usePilotSession } from './usePilotSession';

const QUICK_PRACTICE = ['Open Notes', 'Write “Buy milk” into my note and save it', 'What does this window say?'];
const QUICK_REAL = ['Open VS Code', 'Open example.org in Chrome', 'Open Notes'];

const STEP_DECISIONS: Record<string, string> = {
  auto: 'allowed',
  approved: 'approved',
  denied: 'refused',
  rejected: 'no',
  expired: 'expired',
  pending: 'waiting',
};

const RUN_LABELS: Record<string, string> = {
  waiting: 'Waiting',
  thinking: 'Thinking',
  executing: 'Working',
  awaiting_approval: 'Needs you',
  done: 'Done',
  halted: 'Stopped',
};

/**
 * Full-screen immersive Pilot Particle Live screen (/app/pilot/live)
 * and compact floating desktop Pilot window (/app/pilot/small).
 */
export function PilotLive({
  pilot,
  error,
  here,
  small = false,
  reload,
  save,
}: {
  pilot: PilotState | null;
  error: string;
  here: boolean;
  small?: boolean;
  reload(): void;
  save(b: Partial<PilotState>): Promise<boolean>;
}) {
  if (!pilot) {
    return (
      <section className={`pilot-live${small ? ' compact' : ''}`} aria-label="Pilot Live">
        {error ? <Failure text={error} retry={reload} /> : <p className="muted" aria-busy="true">Loading…</p>}
      </section>
    );
  }

  if (!pilot.on) {
    return (
      <section className={`pilot-live pilot-live-off${small ? ' compact' : ''}`} aria-label="Pilot Live">
        <header className="pilot-live-top">
          <div className="pilot-live-brand">
            <span className="pilot-live-dot off" aria-hidden="true" />
            <span>Pilot</span>
          </div>
          {!small && (
            <button className="btn sm" type="button" onClick={() => navigate('/app/pilot')}>
              Controls
            </button>
          )}
        </header>
        <div className="pilot-live-center">
          <ParticleAgent mode="paused" compact={small} still />
          <p className="pilot-live-status" role="status">Pilot is off</p>
          <div className="row wrap pilot-live-off-actions">
            {here ? (
              small ? (
                <button className="btn primary" type="button" onClick={() => switchPilot(true)}>Switch on</button>
              ) : (
                <>
                  <button className="btn primary" type="button" onClick={() => void save({ on: true, practice: true })}>Practise first</button>
                  <button className="btn" type="button" onClick={() => useReal(async () => { await save({ on: true, practice: false }); })}>Switch on for this computer</button>
                </>
              )
            ) : (
              <p className="small muted">Pilot can be switched on only at the computer where Eomara AI runs.</p>
            )}
          </div>
        </div>
      </section>
    );
  }

  return <PilotLiveActive pilot={pilot} error={error} here={here} small={small} reload={reload} save={save} />;
}

function PilotLiveActive({
  pilot,
  error,
  here,
  small,
  reload,
  save,
}: {
  pilot: PilotState;
  error: string;
  here: boolean;
  small: boolean;
  reload(): void;
  save(b: Partial<PilotState>): Promise<boolean>;
}) {
  const session = usePilotSession(pilot, error, true);
  const { run, active, goal, setGoal, hands, keepOn, fresh, setFresh, chosen, busy, mic, speaking, open, mode, face, start, add, stop, releaseVoice, decide, pressMic } = session;
  const elsewhere = useElsewhere();
  const [typing, setTyping] = useState(false);
  const [switchingOff, setSwitchingOff] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const typeRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (typing) inputRef.current?.focus();
  }, [typing]);

  const closeTyping = () => {
    setTyping(false);
    typeRef.current?.focus();
  };

  const p = run?.pending_approval;
  const canStop = active || hands || mic !== 'idle' || speaking.startsWith('say');
  const palette = MODE_PALETTES[mode];

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (!goal.trim()) return;
    void (active ? add(goal) : start(goal));
  };

  const handleOff = async () => {
    setSwitchingOff(true);
    releaseVoice();
    const switchedOff = await pilotOff();
    setSwitchingOff(false);
    if (switchedOff && !small) navigate('/app/pilot');
  };

  return (
    <section className={`pilot-live mode-${mode}${small ? ' compact' : ''}${p ? ' asks' : ''}`} aria-label="Pilot Live" data-pilot-mode={mode}>
      <header className="pilot-live-top">
        <div className="pilot-live-brand">
          <span className={`pilot-live-dot mode-${mode}`} aria-hidden="true" />
          <span className="pilot-live-title">Pilot</span>
          <span className="pilot-live-badge">{palette.badge}</span>
          {pilot.full_control && (
            <span className="chip warn pilot-live-full">Full control</span>
          )}
          {pilot.practice && (
            <span className="chip warn pilot-live-practice">
              {small ? 'Practice' : 'Practice computer: nothing real happens'}
            </span>
          )}
          {pilot.practice && here && !small && (
            <button
              className="text-btn"
              type="button"
              onClick={() => useReal(async () => { await save({ practice: false }); })}
            >
              Use my real apps
            </button>
          )}
        </div>
        <div className="row pilot-live-top-actions">
          {!small && (
            <button className="btn sm" type="button" onClick={() => navigate('/app/pilot')}>
              <Icon name="gear" size="sm" />
              <span>Controls</span>
            </button>
          )}
          <button className="btn sm danger" type="button" disabled={switchingOff} onClick={() => void handleOff()}>
            Switch off
          </button>
        </div>
      </header>

      {error && <div className="pilot-live-banner"><Failure text={error} retry={reload} /></div>}

      {!pilot.ready && (
        <div className="pilot-live-banner">
          <div className="callout warn" role="status">
            <Icon name="shield" />
            <div className="stack-sm">
              <b>The system does not allow it yet</b>
              <p className="small">{pilot.why}</p>
              <div className="row wrap">
                {here && <Permission what={pilot.needs ?? 'accessibility'} />}
                <button className="btn sm" type="button" onClick={reload}>Check again</button>
                <button className="btn sm" type="button" onClick={() => void save({ practice: true })}>Practise meanwhile</button>
              </div>
            </div>
          </div>
        </div>
      )}

      <div className="pilot-live-center">
        <ParticleAgent mode={mode} compact={small} />
        <p className="pilot-live-status" role="status" aria-live="polite">{face}</p>

        {run && (
          <div className="pilot-live-caption" aria-label="Request" role="group">
            <div className="row wrap pilot-live-goal-row">
              <b>{run.goal}</b>
              <span className={'pill ' + run.state}>{RUN_LABELS[run.state] ?? run.state}</span>
            </div>
            {run.state === 'done' && run.final_answer && (
              <p className="pilot-live-answer" role="status">{run.final_answer}</p>
            )}
            {run.state === 'halted' && run.halt_reason && (
              <p className="pilot-live-answer danger" role="alert">{run.halt_reason}</p>
            )}
            {run.steps.length > 0 && (
              <ol className="pilot-live-steps" aria-label="Live actions">
                {run.steps.slice(small ? -3 : -8).map((s) => (
                  <li key={s.id} className="pilot-live-step">
                    <span className="pilot-live-step-seq">#{s.seq}</span>
                    <span className="pilot-live-step-text">{s.says || s.tool}</span>
                    <span className={'chip' + (['denied', 'rejected', 'expired'].includes(s.decision) ? ' danger' : '')}>
                      {STEP_DECISIONS[s.decision] ?? s.decision}
                    </span>
                  </li>
                ))}
              </ol>
            )}
            {!active && here && pilot.practice && /practice computer/i.test(run.final_answer || run.halt_reason || '') && (
              <button
                className="btn sm"
                type="button"
                onClick={() => useReal(async () => { if (await save({ practice: false })) void start(run.goal); })}
              >
                Try it on my real apps
              </button>
            )}
            {!active && here && goesOn(run) && (fresh ? (
              <p className="small muted">The next request starts from nothing.</p>
            ) : (
              <p className="small muted">
                The next request goes on from this one{run.tainted ? ', and stays careful because a window held text that reads like orders' : ''}.{' '}
                <button className="text-btn" type="button" onClick={() => setFresh(true)}>Start fresh</button>
              </p>
            ))}
          </div>
        )}
        {here && pilot.cloud && providerOf(chosen) && <p className="small muted">What is in the window goes to {providerOf(chosen)}</p>}
      </div>

      {p && (
        <aside className="pilot-live-sheet approval" role="alert" aria-label="Pilot approval">
          <div className="callout warn">
            <Icon name="shield" />
            <div className="stack-sm">
              <div className="stack-sm pilot-live-ask">
                <b>{p.says}?</b>
                <p className="small">{p.reason}</p>
                {p.picture && here && (
                  <img
                    className="pilot-picture"
                    src={'/api/pilot/picture?step=' + p.step_id}
                    alt="The window, with a cross at the place that would be pressed"
                  />
                )}
                {p.picture && !here && (
                  <p className="small">The picture of the place is shown only at the computer itself. Look there before you say yes.</p>
                )}
                {p.risky && <p className="small muted">A spoken yes does not count for this step.</p>}
              </div>
              <div className="row wrap pilot-live-choices">
                <button className="btn sm primary" type="button" disabled={busy} onClick={() => void decide(true)}>Yes, do it</button>
                {run && p.new_app && here && !p.risky && (
                  <button
                    className="btn sm"
                    type="button"
                    disabled={busy}
                    onClick={() => void save({ apps: [...pilot.apps, p.new_app!] }).then((ok) => { if (ok) void decide(true, undefined, run); })}
                  >
                    Yes, and always allow {p.new_app}
                  </button>
                )}
                <button className="btn sm danger" type="button" disabled={busy} onClick={() => void decide(false)}>No</button>
              </div>
            </div>
          </div>
        </aside>
      )}

      {here && typing && (
        <aside
          className="pilot-live-sheet input-drawer"
          id="pilot-request-drawer"
          aria-label="Type a request"
          onKeyDown={(event) => {
            if (event.key !== 'Escape') return;
            event.stopPropagation();
            closeTyping();
          }}
        >
          <form className="row" onSubmit={handleSubmit}>
            <input
              ref={inputRef}
              className="input grow"
              aria-label="What to do"
              placeholder={active ? 'Say more, such as “in blue, please”' : `For example: ${pilot.practice ? 'Open Notes and write “Buy milk”' : 'Open VS Code'}`}
              maxLength={2000}
              value={goal}
              onChange={(e) => setGoal(e.target.value)}
            />
            <button className="btn primary" type="submit" disabled={busy || !goal.trim()}>{active ? 'Say it' : 'Do it'}</button>
            <button className="icon-btn" type="button" aria-label="Close text input" onClick={closeTyping}>
              <Icon name="x" size="sm" />
            </button>
          </form>
          {!run && !small && (
            <div className="chips pilot-live-chips">
              {(pilot.practice ? QUICK_PRACTICE : QUICK_REAL).map((sample) => (
                <button key={sample} className="chip" type="button" onClick={() => setGoal(sample)}>{sample}</button>
              ))}
            </div>
          )}
        </aside>
      )}

      <footer className="pilot-live-dock">
        {here ? (
          <div className="pilot-live-pill" role="toolbar" aria-label="Pilot controls">
            <button
              className={'talk-btn ' + (open ? 'recording' : mic)}
              type="button"
              aria-label={open ? 'Stop listening' : mic === 'recording' ? 'I am done' : 'Talk to Pilot'}
              aria-pressed={open || mic === 'recording'}
              disabled={switchingOff || mic === 'waiting' || mic === 'busy'}
              onClick={pressMic}
            >
              {mic === 'busy' ? <span className="spinner" /> : <Icon name={mic === 'recording' && !open ? 'check' : 'mic'} />}
            </button>
            <button
              className={'pilot-pill-btn' + (hands ? ' active' : '')}
              type="button"
              role="switch"
              aria-checked={hands}
              aria-label="Keep listening"
              disabled={switchingOff}
              onClick={() => keepOn(!hands)}
            >
              <Icon name="waveform" size="sm" />
              {!small && <span>Keep listening</span>}
            </button>
            <button
              className={'pilot-pill-btn' + (typing ? ' active' : '')}
              type="button"
              ref={typeRef}
              aria-label="Type a request"
              aria-expanded={typing}
              aria-controls={typing ? 'pilot-request-drawer' : undefined}
              onClick={() => setTyping((v) => !v)}
            >
              <Icon name="pencil" size="sm" />
              {!small && <span>Type</span>}
            </button>
            {canStop && (
              <button className="btn sm danger pilot-pill-stop" type="button" onClick={() => void stop()}>
                <Icon name="stop" size="sm" />
                <span>Stop</span>
              </button>
            )}
          </div>
        ) : (
          <div className="pilot-live-remote">
            <p className="muted small">
              Requests are given at the computer itself
              {elsewhere && <>, at <a href={elsewhere + '/app/pilot/live'} target="_blank" rel="noopener noreferrer">{elsewhere.replace('http://', '')}/app/pilot/live</a></>}.
              {' '}Here you can answer its questions and stop it.
            </p>
            {active && (
              <button className="btn sm danger" type="button" onClick={() => void stop()}>
                <Icon name="stop" size="sm" />
                <span>Stop</span>
              </button>
            )}
          </div>
        )}
      </footer>
    </section>
  );
}
