import { expect, it } from 'vitest';
import { deviceLock, whyNoPasskey } from './passkeys';

const UA = {
  iphone: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1',
  mac: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15',
  windows: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36',
  android: 'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36',
  linux: 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36',
};

it('names the reader of each device as its maker does', () => {
  expect(deviceLock(UA.iphone, 5).lock).toBe('Face ID');
  expect(deviceLock(UA.mac, 0)).toEqual({ lock: 'Touch ID', device: 'Mac' });
  expect(deviceLock(UA.mac, 5).device).toBe('iPad'); // an iPad says that it is a Mac
  expect(deviceLock(UA.windows, 10).lock).toBe('Windows Hello');
  expect(deviceLock(UA.android, 5).device).toBe('Android');
  expect(deviceLock(UA.linux, 0).lock).toBe('');
});

it('says why there is no passkey', () => {
  const error = (name: string) => Object.assign(new Error('internal words'), { name });
  expect(whyNoPasskey(error('NotAllowedError'))).toContain('Cancelled');
  expect(whyNoPasskey(error('InvalidStateError'))).toContain('already has a passkey');
  expect(whyNoPasskey(new Error('There is already an account with this address.'))).toContain('already an account');
});
