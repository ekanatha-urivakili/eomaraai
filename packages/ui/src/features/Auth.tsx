import { useEffect, useRef, useState, type FormEvent, type ReactNode } from 'react';
import { ApiError, api, messageOf } from '../api/client';
import type { PasskeyOptions, SecondStep, User } from '../api/types';
import { passkeysHere, usePasskey } from '../lib/passkeys';
import { isIOS } from '../pwa';
import { Icon } from '../shell/Icon';
import { Logo } from '../shell/Logo';
import { SecretField } from '../shell/SecretField';
import { enter } from '../state/app';

const explain = (err: unknown) => {
  if ((err as Error).name === 'NotAllowedError') return 'Cancelled, or no passkey was found for this address.';
  return err instanceof ApiError && err.status === 401 && !err.code ? 'That email and password do not match.' : messageOf(err);
};

type Pane = 'reset' | 'signin' | 'step' | 'signup' | 'forgot' | 'pair';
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
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [again, setAgain] = useState('');
  const [token, setToken] = useState('');
  const [needsToken, setNeedsToken] = useState(false);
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
    if (pane !== 'step' && pane !== 'reset' && pane !== 'pair' && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(address)) { fail('Enter a valid email address.'); return; }
    if ((pane === 'signup' || pane === 'reset') && password.length < 8) { fail('Use at least 8 characters for the password.'); return; }
    if ((pane === 'signup' || pane === 'reset') && password !== again) { fail('The passwords do not match.'); return; }
    void run(async () => {
      if (pane === 'pair') {
        await enter(await api<User>('/api/auth/pair/redeem', 'POST', { code: code.trim() }));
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
        try { await enter(await api<User>('/api/auth/register', 'POST', { email: address, password, ...(needsToken ? { setup_token: token.trim() } : {}) })); }
        catch (err) {
          if (!(err instanceof ApiError && err.status === 403 && err.message.includes('setup_token'))) throw err;
          setNeedsToken(true);
          fail(needsToken ? 'That setup token is not correct.' : 'New accounts need the setup token. It is the EOMARA_SETUP_TOKEN that the engine was started with.');
        }
      }
    });
  };

  const passkey = () => run(async () => enter(await usePasskey(step ?? await api<PasskeyOptions>('/api/auth/login/passkey/options', 'POST', {}))));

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
            {needsToken && field('Setup token', token, setToken, { autoComplete: 'off', autoCapitalize: 'none', spellCheck: false })}
          </>}
          {pane === 'step' && byCode && field(step.totp ? '6-digit or recovery code' : 'Recovery code', code, setCode, { autoComplete: 'one-time-code', autoCapitalize: 'none', spellCheck: false, autoFocus: true })}
          {pane === 'pair' && field('Pairing code (e.g. ABCD-1234)', code, setCode, { autoComplete: 'one-time-code', autoCapitalize: 'characters', spellCheck: false, autoFocus: true })}
          {pane === 'step' && step?.passkey && !byPasskey && <p className="muted small">Your passkey belongs to another address of this app.</p>}
          <p className={note.bad ? 'error' : 'muted'} role="alert">{note.text}</p>
          {(pane !== 'forgot' || canMail) && (pane !== 'step' || byCode) && <button className="btn primary wide" type="submit" disabled={busy}>{{ signin: 'Sign in', step: 'Verify', signup: 'Create account', reset: 'Save the password', forgot: 'Send the link', pair: 'Connect device' }[pane]}</button>}
        </form>
        {byPasskey && <button className="btn wide" type="button" disabled={busy} onClick={passkey}><Icon name="finger" />{isPhone() ? 'Use Face ID or a passkey' : 'Use Touch ID or a passkey'}</button>}
        <div className="auth-links">
          {pane === 'signin' ? <><button type="button" onClick={() => go('signup')}>Create an account</button><button type="button" onClick={() => go('pair')}>Use pairing code</button><button type="button" onClick={() => { go('forgot'); api<{ mail: boolean; mailbox?: string | null }>('/api/auth/forgot-password').then((r) => { setCanMail(r.mail); setMailbox(r.mailbox ?? null); }, () => {}); }}>Forgot password?</button></>
            : <button type="button" onClick={() => { setStep(null); go('signin'); }}>Back to sign in</button>}
        </div>
      </div>
    </main>
  );
}
const isPhone = isIOS;
