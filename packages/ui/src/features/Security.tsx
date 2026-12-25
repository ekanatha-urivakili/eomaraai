import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { ApiError, api, messageOf } from '../api/client';
import type { Mfa, ProfileSummary, SignIn, User } from '../api/types';
import { createPasskey, passkeysHere, type NewPasskey } from '../lib/passkeys';
import { copyText, saveFile, shortDate } from '../lib/util';
import { Modal } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';
import { SecretField } from '../shell/SecretField';
import { app, ask, enter, toast } from '../state/app';
import { useStore } from '../state/store';
import { askForEmail, saveEmail } from './AccountMenu';
import { Failure, SubPage } from './parts';

/** Runs a change. When the gateway wants the password again, it asks for it and then tries once more. */
export type Secured = <T>(path: string, method?: string, body?: unknown) => Promise<T>;
class Cancelled extends Error {}
export function useSecured(): { secured: Secured; prompt: React.ReactNode } {
  const [waiting, setWaiting] = useState<{ ok(): void; no(): void } | null>(null);
  const secured = useCallback<Secured>(async <T,>(path: string, method = 'GET', body?: unknown) => {
    try { return await api<T>(path, method, body); }
    catch (err) {
      if (!(err instanceof ApiError && err.code === 'reauth')) throw err;
      await new Promise<void>((ok, no) => setWaiting({ ok, no: () => no(new Cancelled('Cancelled.')) }));
      return api<T>(path, method, body);
    }
  }, []);
  return { secured, prompt: waiting && <Password onDone={(ok) => { setWaiting(null); if (ok) waiting.ok(); else waiting.no(); }} /> };
}
export const saysNothing = (err: unknown) => err instanceof Cancelled || (err as Error).name === 'NotAllowedError'; // the person closed it

function Password({ onDone }: { onDone(ok: boolean): void }) {
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy || !password) return;
    setBusy(true);
    try { await api('/api/auth/reauth', 'POST', { password }); onDone(true); }
    catch (err) { setError(messageOf(err)); setBusy(false); }
  };
  return (
    <Modal title="Enter your password" onClose={() => onDone(false)}>
      <form className="dlg" onSubmit={submit}>
        <h2>Enter your password</h2>
        <p className="muted">An open browser alone is not enough for this. It is not asked again for 10 minutes.</p>
        <SecretField label="Password" autoComplete="current-password" autoFocus value={password} onValue={setPassword} />
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot"><button className="btn" type="button" onClick={() => onDone(false)}>Cancel</button><button className="btn primary" type="submit" disabled={busy || !password}>Continue</button></div>
      </form>
    </Modal>
  );
}

interface Setup { key: string; uri: string; qr: string[] | null }

export function Security() {
  const user = useStore(app, (s) => s.user);
  const locked = user?.has_password !== false;
  const { secured, prompt } = useSecured();
  const [mfa, setMfa] = useState<Mfa | null>(null);
  const [error, setError] = useState('');
  const [setup, setSetup] = useState<Setup | null>(null);
  const [codes, setCodes] = useState<string[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [lockOpen, setLockOpen] = useState(false);
  const [pairCode, setPairCode] = useState<string | null>(null);
  const [profiles, setProfiles] = useState<ProfileSummary[] | null>(null);
  const load = useCallback(() => {
    void api<{ profiles: ProfileSummary[] }>('/api/profiles').then((r) => setProfiles(r.profiles), () => setProfiles(null));
    return api<Mfa>('/api/auth/mfa').then((m) => { setMfa(m); setError(''); }, (err) => setError(messageOf(err)));
  }, []);
  useEffect(() => { void load(); }, [load]);
  const run = async (fn: () => Promise<unknown>) => {
    if (busy) return;
    setBusy(true);
    try { await fn(); } catch (err) { if (!saysNothing(err)) toast(messageOf(err)); }
    setBusy(false);
    await load();
  };
  const on = !!mfa && (mfa.totp || mfa.passkeys.length > 0);
  const show = (list?: string[] | null) => { if (list?.length) setCodes(list); };
  const addPasskey = () => run(async () => {
    const options = await secured<NewPasskey>('/api/auth/passkeys/options', 'POST', {});
    show((await secured<{ recovery_codes: string[] | null }>('/api/auth/passkeys', 'POST', await createPasskey(options, app.get().name))).recovery_codes);
    toast('Passkey added');
  });
  // The question closes first, because the password is asked in another window.
  const later = (fn: () => Promise<unknown>) => () => { setTimeout(() => void run(fn), 0); };
  const makePairCode = () => run(async () => {
    const res = await api<{ code: string }>('/api/auth/pair', 'POST', {});
    setPairCode(res.code);
  });
  const addProfile = () => ask({
    title: 'New email profile',
    text: 'Create an isolated local profile for another email address (separate chats, memory, settings, folders and GitHub).',
    ok: 'Create profile',
    input: '',
    run: async (email) => {
      await api('/api/profiles', 'POST', { email: email.trim() });
      toast('Profile created');
      await load();
    },
  });
  const switchProfile = (p: ProfileSummary) => run(async () => {
    const next = await api<User>(`/api/profiles/${p.id}/switch`, 'POST', {});
    await enter(next);
    toast(`Switched to ${next.email}`);
  });
  return (
    <SubPage title="Security" note="How you sign in, local email profiles, and which devices are signed in.">
      {prompt}
      {lockOpen && <LockModal onClose={() => setLockOpen(false)} onLocked={(u) => { setLockOpen(false); void enter(u); void load(); toast('Password lock enabled'); }} />}
      {setup && <TotpSetup setup={setup} secured={secured} onClose={() => setSetup(null)} onDone={(list) => { setSetup(null); show(list); toast('The authenticator app is on'); void load(); }} />}
      {codes && <Codes codes={codes} onClose={() => setCodes(null)} />}
      {error && <Failure text={error} retry={() => void load()} />}
      <section aria-label="Local access and lock">
        <h2>Local access &amp; sign-in lock</h2>
        <div className="group">
          <div className="cell">
            <Icon name="shield" />
            <span className="cell-main">
              <b>{locked ? 'Password lock is on' : 'Unlocked on this computer'}</b>
              <small>{locked ? 'Signing in requires your password on this computer and on other devices.' : 'No sign-in is required on localhost. Remote phone or tunnel access still requires pairing or a password.'}</small>
            </span>
            {locked ? (
              <button className="btn sm" type="button" disabled={busy} onClick={() => ask({ title: 'Turn off localhost password lock?', text: 'Anyone using this browser on localhost will open this profile without signing in. Remote devices still need a pairing code or password.', ok: 'Turn off lock', danger: true, run: later(async () => { const u = await secured<User>('/api/auth/unlock', 'POST', {}); await enter(u); toast('Localhost lock turned off'); }) })}>Turn off lock</button>
            ) : (
              <button className="btn sm primary" type="button" disabled={busy} onClick={() => setLockOpen(true)}>Add password lock</button>
            )}
          </div>
          <div className="cell">
            <span className="cell-main">
              <b>Profile email</b>
              <small>{user?.email_set === false ? 'No email set yet — add one to organize your local data.' : user?.email}</small>
            </span>
            <button className="btn sm" type="button" disabled={busy} onClick={() => askForEmail(locked ? (email) => later(() => saveEmail(email, secured))() : undefined)}>{user?.email_set === false ? 'Set email' : 'Change'}</button>
          </div>
          <div className="cell">
            <span className="cell-main">
              <b>Pair a phone or tablet</b>
              <small>{pairCode ? `Code: ${pairCode} (expires in 5 minutes)` : 'Generate a one-time 8-character code to sign in from another device over Wi-Fi or a tunnel.'}</small>
            </span>
            {pairCode ? (
              <button className="btn sm" type="button" onClick={() => void copyText(pairCode).then(() => toast('Pairing code copied'))}>Copy code</button>
            ) : (
              <button className="btn sm" type="button" disabled={busy} onClick={makePairCode}>Get code</button>
            )}
          </div>
        </div>
      </section>
      {profiles && (
        <section aria-label="Email profiles">
          <div className="row" style={{ alignItems: 'center', justifyContent: 'space-between', marginBottom: 8 }}>
            <h2>Email profiles on this computer</h2>
            <button className="btn sm" type="button" onClick={addProfile}>New profile</button>
          </div>
          <div className="group">
            {profiles.map((p) => (
              <div key={p.id} className="cell">
                <span className="cell-main">
                  <b>{p.email_set === false ? 'Local profile (no email)' : p.email}</b>
                  <small>{p.has_password ? 'Password locked' : 'Passwordless on localhost'}{p.is_admin ? ' · Admin' : ''}</small>
                </span>
                {p.active ? <span className="pill done">Active</span> : p.has_password ? <span className="pill">Locked</span> : <button className="btn sm" type="button" disabled={busy} onClick={() => switchProfile(p)}>Switch</button>}
              </div>
            ))}
          </div>
        </section>
      )}
      {locked && mfa && <section aria-label="Two-step verification">
        <h2>Two-step verification</h2>
        <div className="group">
          <div className="cell"><Icon name="shield" /><span className="cell-main"><b>{on ? 'On' : 'Off'}</b><small>{on ? 'Your password alone no longer signs you in.' : 'Add one of these, so that a stolen password is not enough.'}</small></span></div>
          <div className="cell"><span className="cell-main"><b>Authenticator app</b><small>{mfa.totp ? 'On' : mfa.totp_available ? 'Codes of 6 digits, from an app such as 1Password or Google Authenticator' : 'Not available here.'}</small></span>
            {mfa.totp ? <button className="btn sm danger" type="button" disabled={busy} aria-label="Remove the authenticator app" onClick={() => ask({ title: 'Remove the authenticator app?', text: 'Its codes no longer work for signing in.', ok: 'Remove', danger: true, run: later(() => secured('/api/auth/mfa/totp', 'DELETE')) })}>Remove</button>
              : <button className="btn sm" type="button" disabled={busy || !mfa.totp_available} aria-label="Set up an authenticator app" onClick={() => run(async () => setSetup(await secured<Setup>('/api/auth/mfa/totp/setup', 'POST', {})))}>Set up</button>}</div>
          <div className="cell"><span className="cell-main"><b>Passkeys</b><small>{passkeysHere() ? 'Your face, fingerprint or a security key. Each address of this app has its own.' : 'Browsers allow them only at an address with a name, and not at this one.'}</small></span>
            <button className="btn sm" type="button" disabled={busy || !passkeysHere()} aria-label="Add a passkey" onClick={addPasskey}>Add</button></div>
          {mfa.passkeys.map((p) => (
            <div key={p.id} className="cell"><Icon name="finger" /><span className="cell-main"><b>{p.name}</b><small>{`Added ${shortDate(p.created_at)} · ${p.last_used_at ? 'last used ' + shortDate(p.last_used_at) : 'not used yet'}`}</small></span>
              <button className="icon-btn" type="button" disabled={busy} aria-label={'Remove ' + p.name} onClick={() => ask({ title: 'Remove passkey?', text: `“${p.name}” no longer signs you in.`, ok: 'Remove', danger: true, run: later(() => secured('/api/auth/passkeys/' + p.id, 'DELETE')) })}><Icon name="trash" size="sm" /></button></div>
          ))}
          {on && <div className="cell"><span className="cell-main"><b>Recovery codes</b><small>{mfa.recovery_left} of 10 left, for when you lose the device</small></span>
            <button className="btn sm" type="button" disabled={busy} aria-label="Create new recovery codes" onClick={() => ask({ title: 'Create new recovery codes?', text: 'The old ones stop working.', ok: 'Create', run: later(async () => show((await secured<{ recovery_codes: string[] }>('/api/auth/mfa/recovery-codes', 'POST', {})).recovery_codes)) })}>New codes</button></div>}
        </div>
      </section>}
      {locked && <ChangePassword />}
      <Devices />
    </SubPage>
  );
}

function LockModal({ onClose, onLocked }: { onClose(): void; onLocked(u: User): void }) {
  const user = useStore(app, (s) => s.user);
  const [email, setEmail] = useState(user?.email_set ? user.email : '');
  const [password, setPassword] = useState('');
  const [again, setAgain] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    if (password.length < 8) { setError('Use at least 8 characters for the password.'); return; }
    if (password !== again) { setError('The passwords do not match.'); return; }
    setBusy(true);
    setError('');
    try {
      const u = await api<User>('/api/auth/lock', 'POST', { email: email.trim(), password });
      onLocked(u);
    } catch (err) {
      setError(messageOf(err));
      setBusy(false);
    }
  };
  return (
    <Modal title="Add password lock" onClose={onClose}>
      <form className="dlg" onSubmit={submit}>
        <h2>Add password lock</h2>
        <p className="muted">Protect this profile with a password. All your existing chats, memory, files and settings stay intact.</p>
        {user?.email_set === false && (
          <label className="field">Email<input className="input" type="email" value={email} onChange={(e) => setEmail(e.target.value)} required /></label>
        )}
        <SecretField label="Password" autoComplete="new-password" autoFocus value={password} onValue={setPassword} />
        <SecretField label="Repeat the password" autoComplete="new-password" value={again} onValue={setAgain} />
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot">
          <button className="btn" type="button" onClick={onClose}>Cancel</button>
          <button className="btn primary" type="submit" disabled={busy}>Enable lock</button>
        </div>
      </form>
    </Modal>
  );
}

/** Every browser and app that is signed in to this account. */
export function Devices() {
  const [list, setList] = useState<SignIn[] | null>(null);
  const load = useCallback(() => api<{ sessions: SignIn[] }>('/api/auth/sessions').then((r) => setList(r.sessions), () => setList(null)), []);
  useEffect(() => { void load(); }, [load]);
  const end = (s: SignIn) => ask({ title: 'Sign out this device?', text: `${s.device || 'It'} has to sign in again.`, ok: 'Sign out', danger: true, run: async () => { await api('/api/auth/sessions/' + s.id, 'DELETE'); await load(); } });
  return (
    <section aria-label="Sessions">
      <h2>Where you are signed in</h2>
      <div className="group">
        {list?.map((s) => <div key={s.id} className="cell"><Icon name={/iPhone|iPad|Android/.test(s.device) ? 'finger' : 'cpu'} size="sm" /><span className="cell-main"><b>{s.device || 'A browser or app'}</b><small>{`Since ${shortDate(s.created_at)}`}{s.seen_at && !s.current ? `, last used ${shortDate(s.seen_at)}` : ''}</small></span>
          {s.current ? <span className="pill done">This one</span> : <button className="btn sm" type="button" aria-label={'Sign out ' + (s.device || 'this device')} onClick={() => end(s)}>Sign out</button>}</div>)}
        <button className="cell" type="button" onClick={() => ask({ title: 'Sign out other devices?', text: 'They have to sign in again. This one stays signed in.', ok: 'Sign out', run: async () => {
          const { revoked } = await api<{ revoked: number }>('/api/auth/logout-others', 'POST');
          toast(revoked ? `Signed out ${revoked} other ${revoked === 1 ? 'session' : 'sessions'}` : 'No other device was signed in');
          await load();
        } })}><Icon name="logout" /><span className="cell-main"><b>Sign out other devices</b><small>For example a phone that you lost</small></span></button>
      </div>
    </section>
  );
}

function TotpSetup({ setup, secured, onClose, onDone }: { setup: Setup; secured: Secured; onClose(): void; onDone(codes: string[] | null): void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [code, setCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    const rows = setup.qr;
    const g = canvas.current?.getContext('2d');
    if (!rows?.length || !g) return;
    const scale = Math.max(3, Math.floor(176 / rows.length));
    g.canvas.width = g.canvas.height = rows.length * scale;
    g.fillStyle = '#fff'; g.fillRect(0, 0, g.canvas.width, g.canvas.height);
    g.fillStyle = '#000';
    rows.forEach((row, y) => [...row].forEach((dot, x) => { if (dot === '1') g.fillRect(x * scale, y * scale, scale, scale); }));
  }, [setup]);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setBusy(true);
    setError('');
    try { onDone((await secured<{ recovery_codes: string[] | null }>('/api/auth/mfa/totp/enable', 'POST', { code })).recovery_codes); }
    catch (err) { if (!saysNothing(err)) setError(messageOf(err)); setBusy(false); }
  };
  return (
    <Modal title="Set up an authenticator app" onClose={onClose}>
      <form className="dlg" onSubmit={submit}>
        <h2>Set up an authenticator app</h2>
        <p className="muted">Scan this with the app, or type the key. On this device, <a href={setup.uri}>open it in the app</a>.</p>
        {setup.qr && <div className="qr"><canvas ref={canvas} role="img" aria-label="QR code for the authenticator app" /></div>}
        <p className="code-mini">{setup.key.match(/.{1,4}/g)?.join(' ')}</p>
        <label className="field">The code that the app shows<input className="input" inputMode="numeric" autoComplete="one-time-code" maxLength={8} required autoFocus value={code} onChange={(e) => setCode(e.target.value)} /></label>
        {error && <p className="error" role="alert">{error}</p>}
        <div className="dlg-foot"><button className="btn" type="button" onClick={onClose}>Cancel</button><button className="btn primary" type="submit" disabled={busy || !code.trim()}>Turn on</button></div>
      </form>
    </Modal>
  );
}

function Codes({ codes, onClose }: { codes: string[]; onClose(): void }) {
  const text = codes.join('\n') + '\n';
  return (
    <Modal title="Recovery codes" onClose={onClose}>
      <div className="dlg">
        <h2>Recovery codes</h2>
        <p className="muted">Keep them where you find them without this device. Each works once, and they are shown only now.</p>
        <ul className="codes">{codes.map((c) => <li key={c}>{c}</li>)}</ul>
        <div className="dlg-foot">
          <button className="btn" type="button" onClick={async () => { toast(await copyText(text) ? 'Copied' : 'Could not copy'); }}>Copy</button>
          <button className="btn" type="button" onClick={() => saveFile(new Blob([text], { type: 'text/plain' }), 'eomara-recovery-codes.txt').catch(() => toast('Could not save the codes.'))}>Save</button>
          <button className="btn primary" type="button" onClick={onClose}>I have them</button>
        </div>
      </div>
    </Modal>
  );
}

function ChangePassword() {
  const email = app.get().user?.email;
  const [now, setNow] = useState('');
  const [next, setNext] = useState('');
  const [again, setAgain] = useState('');
  const [note, setNote] = useState({ text: '', bad: false });
  const [busy, setBusy] = useState(false);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    if (next.length < 8) { setNote({ text: 'Use at least 8 characters for the new password.', bad: true }); return; }
    if (next !== again) { setNote({ text: 'The new passwords do not match.', bad: true }); return; }
    setBusy(true);
    try {
      await api('/api/auth/change-password', 'POST', { current_password: now, new_password: next });
      setNow(''); setNext(''); setAgain('');
      setNote({ text: 'The password is changed. Other devices are signed out.', bad: false });
    } catch (err) { setNote({ text: messageOf(err), bad: true }); }
    setBusy(false);
  };
  const field = (label: string, value: string, set: (v: string) => void, complete: string) => (
    <SecretField label={label} autoComplete={complete} required value={value} onValue={set} />
  );
  return (
    <section aria-label="Password">
      <h2>Password</h2>
      <form className="card stack" onSubmit={submit}>
        <input type="email" name="email" autoComplete="username" value={email ?? ''} readOnly hidden />
        {field('Current password', now, setNow, 'current-password')}
        {field('New password', next, setNext, 'new-password')}
        {field('Repeat the new password', again, setAgain, 'new-password')}
        {note.text && <p className={note.bad ? 'error' : 'muted'} role="alert">{note.text}</p>}
        <div className="dlg-foot"><button className="btn primary" type="submit" disabled={busy}>Change password</button></div>
      </form>
    </section>
  );
}
