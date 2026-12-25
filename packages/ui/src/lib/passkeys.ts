import { api, messageOf } from '../api/client';
import type { PasskeyOptions, User } from '../api/types';

const fromB64 = (t: string) => Uint8Array.from(atob(t), (c) => c.charCodeAt(0));
const toB64 = (b: ArrayBuffer) => btoa(Array.from(new Uint8Array(b), (n) => String.fromCharCode(n)).join(''));
/** Browsers refuse passkeys on an IP address. */
export const passkeysHere = () => 'PublicKeyCredential' in window && !/^[\d.]+$|^\[/.test(location.hostname);

/** What checks the person on this device, by the name that its maker uses. */
export function deviceLock(ua = navigator.userAgent, touch = navigator.maxTouchPoints): { lock: string; device: string } {
  if (/iPhone|iPod/.test(ua)) return { lock: 'Face ID', device: 'iPhone' };
  if (/iPad/.test(ua) || (/Mac/.test(ua) && touch > 1)) return { lock: 'Face ID or Touch ID', device: 'iPad' };
  if (/Android/.test(ua)) return { lock: 'your fingerprint or face', device: 'Android' };
  if (/Windows/.test(ua)) return { lock: 'Windows Hello', device: 'Windows' };
  if (/Mac/.test(ua)) return { lock: 'Touch ID', device: 'Mac' };
  return { lock: '', device: 'this device' };
}
export const passkeyLabel = () => { const { lock } = deviceLock(); return lock ? `Use ${lock} or a passkey` : 'Use a passkey'; };
/** The browser gives one name to a question that was closed and to a device that cannot do it. */
export const closed = (err: unknown) => (err as Error).name === 'NotAllowedError';
/** Why no passkey was made, in words for the person. */
export const whyNoPasskey = (err: unknown) => closed(err) ? 'Cancelled, or this browser cannot make a passkey here.'
  : (err as Error).name === 'InvalidStateError' ? 'This device already has a passkey for this account.' : messageOf(err);

const show = async (step: PasskeyOptions): Promise<Record<string, string>> => {
  const cred = await navigator.credentials.get({ publicKey: {
    challenge: fromB64(step.challenge), rpId: step.rp_id, userVerification: 'required', timeout: 120_000,
    allowCredentials: (step.credential_ids ?? []).map((id) => ({ type: 'public-key', id: fromB64(id) })),
  } }) as PublicKeyCredential;
  const answer = cred.response as AuthenticatorAssertionResponse;
  return {
    ticket: step.ticket, credential_id: toB64(cred.rawId), client_data_json: toB64(answer.clientDataJSON),
    authenticator_data: toB64(answer.authenticatorData), signature: toB64(answer.signature),
  };
};
export const usePasskey = async (step: PasskeyOptions) => api<User>('/api/auth/login/passkey', 'POST', await show(step));
/** Shows the passkey again before a sensitive change, in place of the password. */
export const confirmWithPasskey = async () => api('/api/auth/reauth/passkey', 'POST', await show(await api<PasskeyOptions>('/api/auth/reauth/passkey/options', 'POST', {})));
/** A new account that has a passkey and no password. */
export const signUpWithPasskey = async (email: string) =>
  api<User>('/api/auth/register/passkey', 'POST', await createPasskey(await api<NewPasskey>('/api/auth/register/passkey/options', 'POST', { email }), ''));

export interface NewPasskey { ticket: string; challenge: string; rp_id: string; user_id: string; user_name: string; algorithms: number[]; exclude: string[] }
/** Asks this device for a new passkey, and returns what the gateway needs to know about it. */
export async function createPasskey(o: NewPasskey, displayName: string): Promise<Record<string, string>> {
  const cred = await navigator.credentials.create({ publicKey: {
    challenge: fromB64(o.challenge), rp: { id: o.rp_id, name: 'Eomara AI' },
    user: { id: fromB64(o.user_id), name: o.user_name, displayName: displayName || o.user_name },
    pubKeyCredParams: o.algorithms.map((alg) => ({ type: 'public-key', alg })), excludeCredentials: o.exclude.map((id) => ({ type: 'public-key', id: fromB64(id) })),
    authenticatorSelection: { residentKey: 'required', userVerification: 'required' }, attestation: 'none', timeout: 120_000,
    hints: ['client-device'], // the reader of this device first; a phone or a security key stays possible
  } as PublicKeyCredentialCreationOptions }) as PublicKeyCredential;
  const made = cred.response as AuthenticatorAttestationResponse;
  const key = made.getPublicKey();
  if (!key) throw new Error('This device made a kind of passkey that the app cannot check. Try another one.');
  const { lock, device } = deviceLock();
  const here = device === 'Windows' ? lock : !lock ? 'Passkey' : device === 'Android' ? 'Android' : `${lock} on ${device}`;
  return {
    ticket: o.ticket, name: cred.authenticatorAttachment === 'platform' ? here : 'Phone or security key',
    client_data_json: toB64(made.clientDataJSON), authenticator_data: toB64(made.getAuthenticatorData()), public_key: toB64(key),
  };
}
