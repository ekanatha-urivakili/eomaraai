import { type ReactNode } from 'react';
import { Icon } from '../shell/Icon';
import { NO_END, TIMES } from '../lib/access';
import { copyText } from '../lib/util';
import { app, navigate, toast } from '../state/app';
import { useStore } from '../state/store';

/** A page behind All tools, with the way back. */
export function SubPage({ title, note, action, back = '/app/more', backTo = 'All tools', children }: { title: string; note?: string; action?: ReactNode; back?: string; backTo?: string; children: ReactNode }) {
  return (
    <div className="page page-wide" data-scroller="1">
      <button className="link-btn back-link" type="button" onClick={() => navigate(back)}><Icon name="arrow-left" size="sm" />{backTo}</button>
      <div className="page-head-row"><div><h1>{title}</h1>{note && <p className="muted">{note}</p>}</div>{action}</div>
      {children}
    </div>
  );
}

export function Failure({ text, retry }: { text: string; retry?(): void }) {
  return <div className="callout danger" role="alert"><div className="stack-sm"><p>{text}</p>{retry && <div><button className="btn sm" type="button" onClick={retry}>Try again</button></div>}</div></div>;
}

/** The address of the app on its own computer, when the owner has opened it somewhere else. Empty at the computer itself. */
export const useElsewhere = () => useStore(app, (s) => s.user?.local_url ?? '');

/** In place of what works only at the computer itself: why, and the address that works. path: the page to open there. */
export function OnlyHere({ what, path }: { what: string; path: string }) {
  const local = useElsewhere();
  if (!local) return null;
  const at = local + path;
  return (
    <div className="callout warn" role="note" aria-label="Only at the computer"><Icon name="shield" /><div className="stack-sm">
      <b>Open this page at its local address</b>
      <p className="small">{what} You opened the app at <b>{location.host}</b>, where this stays closed, also on the same computer. It has nothing to do with your models or keys.</p>
      <p className="small">On the computer where Eomara AI runs, open:</p>
      <div className="row wrap"><a className="btn sm primary" href={at} target="_blank" rel="noopener noreferrer">{at.replace(/^https?:\/\//, '')}</a>
        <button className="btn sm" type="button" onClick={() => void copyText(at).then((ok) => toast(ok === false ? 'Could not copy' : 'Address copied'))}>Copy the address</button></div>
      <p className="muted small">You sign in there once more, because each address has its own session. Your chats and settings are the same.</p>
    </div></div>
  );
}

/** For how long something is allowed. */
export function HowLong({ label, value, change, endless }: { label: string; value: string; change(value: string): void; endless?: boolean }) {
  return (
    <label className="field">{label}<select className="input" value={value} onChange={(e) => change(e.target.value)}>
      {[...TIMES, ...(endless ? [NO_END] : [])].map(([id, name]) => <option key={id} value={id}>{name}</option>)}</select></label>
  );
}

export function Switch({ label, hint, on, disabled, change }: { label: string; hint?: string; on: boolean; disabled?: boolean; change(on: boolean): void }) {
  return (
    <label className="cell"><span className="cell-main"><b>{label}</b>{hint && <small>{hint}</small>}</span>
      <input className="toggle" type="checkbox" role="switch" aria-label={label} checked={on} disabled={disabled} onChange={(e) => change(e.target.checked)} /></label>
  );
}

export function Pick({ label, hint, value, options, change }: { label: string; hint?: string; value: string; options: readonly (readonly [string, string])[]; change(value: string): void }) {
  return (
    <label className="cell"><span className="cell-main"><b>{label}</b>{hint && <small>{hint}</small>}</span>
      <select className="access" aria-label={label} value={value} onChange={(e) => change(e.target.value)}>{options.map(([id, name]) => <option key={id} value={id}>{name}</option>)}</select></label>
  );
}
