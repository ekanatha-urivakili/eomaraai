import { useEffect, useRef, useState, type FormEvent, type ReactNode } from 'react';
import { ApiError, api, messageOf } from '../api/client';
import type { PasskeyOptions, SecondStep, User } from '../api/types';
import { closed, createPasskey, deviceLock, passkeysHere, signUpWithPasskey, passkeyLabel, usePasskey, whyNoPasskey, type NewPasskey } from '../lib/passkeys';
import { Icon } from '../shell/Icon';
import { Logo } from '../shell/Logo';
import { SecretField } from '../shell/SecretField';
import { app, ask, enter, start, toast } from '../state/app';

const explain = (err: unknown) => {
  if (closed(err)) return 'Cancelled, or no passkey was found for this address.';
  return err instanceof ApiError && err.status === 401 && !err.code ? 'That email and password do not match.' : messageOf(err);
};

type Pane = 'reset' | 'signin' | 'step' | 'signup' | 'forgot' | 'pair';
/** A phone that was just paired with a profile without a password can come back by itself, if it gets a passkey now. */
function offerPasskey(): void {
  const { lock } = deviceLock();
  ask({
    title: `Use ${lock || 'a passkey'} next time?`, text: 'Then this device opens the app without another code from your computer. For your safety, this is offered only right after pairing.', ok: 'Set it up',
    run: async () => {
      try { await api('/api/auth/passkeys', 'POST', await createPasskey(await api<NewPasskey>('/api/auth/passkeys/options', 'POST', {}), app.get().name)); }
      catch (err) { throw new Error(whyNoPasskey(err)); }
      toast('Passkey added');
    },
  });
}

const TITLES: Record<Pane, [string, string]> = {
  signin: ['Welcome back', 'Sign in to continue.'],
  step: ['Two-step verification', 'Confirm that it is you.'],
  signup: ['Create your account', 'Chats are stored on the Mac that runs this app.'],
  reset: ['Choose a new password', 'You sign in with it afterwards.'],
  forgot: ['Reset your password', 'This is done on the Mac that runs the app.'],
  pair: ['Pair with your computer', 'Enter the 8-character code shown under Security on your Mac.'],
};

export function Auth() {
  const [secret] = useState(() => (location.pathname === '/app/reset' ? location.hash.slice(1) : ''));
  const [pane, setPane] = useState<Pane>(secret ? 'reset' : 'signin');
  const [asked] = useState(() => app.get().signInAs);
  const [email, setEmail] = useState(asked);
  const [here, setHere] = useState<{ is_local: boolean; local_open: boolean } | null>(null);
  useEffect(() => { api<{ is_local: boolean; local_open: boolean }>('/api/auth/status').then(setHere, () => {}); }, []);
  const [password, setPassword] = useState('');
  const [again, setAgain] = useState('');
  const [code, setCode] = useState('');
  const [step, setStep] = useState<SecondStep | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<{ text: string; bad: boolean }>({ text: '', bad: false });
  const [canMail, setCanMail] = useState(false);
  const [mailbox, setMailbox] = useState<string | null>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const first = useRef(true);
  useEffect(() => { if (first.current) first.current = false; else heading.current?.focus(); }, [pane]);

  const go = (next: Pane) => { setPane(next); setNote({ text: '', bad: false }); setPassword(''); setAgain(''); setCode(''); };
  const fail = (text: string) => setNote({ text, bad: true });
  const run = async (fn: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    setNote({ text: '', bad: false });
    try { await fn(); } catch (err) {
      if (err instanceof ApiError && err.code === 'expired') { go('signin'); fail('That took too long. Sign in again.'); }
      else fail(explain(err));
    }
    setBusy(false);
  };
  const submit = (e: FormEvent) => {
    e.preventDefault();
    const address = email.trim().toLowerCase();
    if (pane !== 'step' && pane !== 'reset' && pane !== 'pair' && !isEmail(address)) { fail('Enter a valid email address.'); return; }
    if ((pane === 'signup' || pane === 'reset') && password.length < 8) { fail('Use at least 8 characters for the password.'); return; }
    if ((pane === 'signup' || pane === 'reset') && password !== again) { fail('The passwords do not match.'); return; }
    void run(async () => {
      if (pane === 'pair') {
        const user = await api<User>('/api/auth/pair/redeem', 'POST', { code: code.trim() });
        if (user.has_password === false && passkeysHere()) offerPasskey();
        await enter(user);
      } else if (pane === 'signin') {
        const answer = await api<User & { mfa?: SecondStep }>('/api/auth/login', 'POST', { email: address, password });
        if (!answer.mfa) { await enter(answer); return; }
        setStep(answer.mfa);
        go('step');
      } else if (pane === 'step') await enter(await api<User>('/api/auth/login/code', 'POST', { ticket: step?.ticket, code: code.trim() }));
      else if (pane === 'reset') {
        await api('/api/auth/reset-password', 'POST', { token: secret, password });
        history.replaceState(null, '', '/app/');
        go('signin');
        setNote({ text: 'The password is changed. Sign in with it.', bad: false });
      } else if (pane === 'forgot') {
        await api('/api/auth/forgot-password', 'POST', { email: address });
        setNote({ text: 'If there is an account with this address, a link is on its way.', bad: false });
      } else if (pane === 'signup') {
        await enter(await api<User>('/api/auth/register', 'POST', { email: address, password }));
      }
    });
  };

  const passkey = () => run(async () => enter(await usePasskey(step ?? await api<PasskeyOptions>('/api/auth/login/passkey/options', 'POST', {}))));

  const signUp = () => {
    const address = email.trim().toLowerCase();
    if (!isEmail(address)) { fail('Enter a valid email address.'); return; }
    void run(async () => {
      try { await enter(await signUpWithPasskey(address)); }
      catch (err) { fail(whyNoPasskey(err)); }
    });
  };

  const field = (label: string, value: string, set: (v: string) => void, props: Record<string, unknown>): ReactNode => (
    <label className="field">{label}<input className="input" value={value} onChange={(e) => set(e.target.value)} {...props} /></label>
  );
  const byPasskey = pane === 'signin' ? passkeysHere() : pane === 'step' && !!step?.passkey && step.passkey_usable && passkeysHere();
  const byCode = !!step && (step.totp || step.recovery);
  return (
    <main className="auth">
      <div className="auth-card">
        <Logo />
        <h1 ref={heading} tabIndex={-1}>{TITLES[pane][0]}</h1>
        <p className="muted">{TITLES[pane][1]}</p>
        <form onSubmit={submit} noValidate>
          {pane === 'forgot' && <><p>On the Mac that runs Eomara AI, open Terminal in its folder and run:</p><pre className="code-mini"><code>./target/release/eomara reset-code your@email</code></pre><p className="muted small">It prints an address where you can choose a new password.</p></>}
          {pane === 'forgot' && canMail && <p className="muted small">Or have a link sent to your address:</p>}
          {pane === 'forgot' && canMail && mailbox && <p className="muted small">Mail of this app stays on this Mac. Read it in <a href={mailbox} target="_blank" rel="noreferrer">Mailpit</a>.</p>}
          {(pane === 'signin' || pane === 'signup' || (pane === 'forgot' && canMail)) && field('Email', email, setEmail, { type: 'email', name: 'email', autoComplete: 'username', autoCapitalize: 'none', spellCheck: false })}
          {pane === 'signin' && <SecretField label="Password" value={password} onValue={setPassword} name="password" autoComplete="current-password" />}
          {(pane === 'signup' || pane === 'reset') && <>
            <SecretField label="Password" value={password} onValue={setPassword} autoComplete="new-password" />
            <SecretField label="Repeat the password" value={again} onValue={setAgain} autoComplete="new-password" />
          </>}
          {pane === 'step' && byCode && field(step.totp ? '6-digit or recovery code' : 'Recovery code', code, setCode, { autoComplete: 'one-time-code', autoCapitalize: 'none', spellCheck: false, autoFocus: true })}
          {pane === 'pair' && field('Pairing code (e.g. ABCD-1234)', code, setCode, { autoComplete: 'one-time-code', autoCapitalize: 'characters', spellCheck: false, autoFocus: true })}
          {pane === 'step' && step?.passkey && !byPasskey && <p className="muted small">Your passkey belongs to another address of this app.{!here?.is_local && ' You can also go back and use a pairing code from your computer.'}</p>}
          <p className={note.bad ? 'error' : 'muted'} role="alert">{note.text}</p>
          {(pane !== 'forgot' || canMail) && (pane !== 'step' || byCode) && <button className="btn primary wide" type="submit" disabled={busy}>{{ signin: 'Sign in', step: 'Verify', signup: 'Create account', reset: 'Save the password', forgot: 'Send the link', pair: 'Connect device' }[pane]}</button>}
        </form>
        {byPasskey && <button className="btn wide" type="button" disabled={busy} onClick={passkey}><Icon name="finger" />{passkeyLabel()}</button>}
        {pane === 'signup' && passkeysHere() && <button className="btn wide" type="button" disabled={busy} onClick={signUp}><Icon name="finger" />{`Use ${deviceLock().lock || 'a passkey'} instead of a password`}</button>}
        {(asked || here?.local_open) && <button className="btn wide" type="button" disabled={busy} onClick={() => void start()}>{here?.local_open ? 'Open the profile without a lock' : 'Back to the open profile'}</button>}
        <div className="auth-links">
          {pane === 'signin' ? <><button type="button" onClick={() => go('signup')}>Create an account</button>{!here?.is_local && <button type="button" onClick={() => go('pair')}>Use pairing code</button>}<button type="button" onClick={() => { go('forgot'); api<{ mail: boolean; mailbox?: string | null }>('/api/auth/forgot-password').then((r) => { setCanMail(r.mail); setMailbox(r.mailbox ?? null); }, () => {}); }}>Forgot password?</button></>
            : <button type="button" onClick={() => { setStep(null); go('signin'); }}>Back to sign in</button>}
        </div>
      </div>
    </main>
  );
}
const isEmail = (text: string) => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(text);
