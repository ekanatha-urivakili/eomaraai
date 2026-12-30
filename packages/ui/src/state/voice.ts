import { asMe, messageOf, readReply } from '../api/client';
import type { Message } from '../api/types';
import { encodeWav, parts, Quiet, RATE, spoken, withoutMarks } from '../lib/speech';
import { app, beforeLeaving, refreshModels, toast } from './app';
import { afterReply, chat } from './chat';
import { createStore } from './store';

// Dictation and reading aloud. Both run on the person's own machines: a recording goes to the gateway only,
// and only voices that work without a network are used.

interface VoiceState { open: boolean; mic: 'idle' | 'waiting' | 'recording' | 'busy'; seconds: number; speaking: string } // open: it hears all the time, // speaking: the id of a message
export const voice = createStore<VoiceState>({ open: false, mic: 'idle', seconds: 0, speaking: '' });

// Smoothed live microphone RMS amplitude (0..1) for audio-reactive UI without store churn.
let liveLevel = 0;
const recordLevel = (rms: number) => {
  const scaled = Math.min(1, Math.max(0, rms * 6));
  liveLevel = liveLevel * 0.55 + scaled * 0.45;
};
export const audioLevel = () => liveLevel;

// ---- Reading aloud ----

let speechTurn = 0;
export const localVoices = () => ('speechSynthesis' in window ? speechSynthesis.getVoices().filter((v) => v.localService) : []);
export function stopSpeaking(): void {
  speechTurn++;
  voice.set({ speaking: '' });
  if ('speechSynthesis' in window) speechSynthesis.cancel();
}
let said = { text: '', until: 0 };
/** What the computer says at this moment, or said just now. The microphone hears it too. */
const saying = () => (Date.now() < said.until ? said.text : '');
voice.subscribe(() => { if (!voice.get().speaking && said.until === Infinity) said.until = Date.now() + 400; });
/** Says something, and resolves to true when it finished naturally (false if cancelled). */
export const say = (content: string) => new Promise<boolean>((done) => {
  if (!localVoices().length) { done(true); return; }
  const id = 'say' + Date.now() + '-' + (speechTurn + 1);
  speak(id, content);
  if (voice.get().speaking !== id) { done(true); return; }
  const myTurn = speechTurn;
  const started = Date.now();
  // Some browsers forget to tell the end, and stopping it does not always count as one.
  const t = setInterval(() => {
    if (voice.get().speaking !== id) {
      clearInterval(t);
      done(myTurn === speechTurn);
      return;
    }
    if (Date.now() - started > 1500 && 'speechSynthesis' in window && !speechSynthesis.speaking && !speechSynthesis.pending) {
      clearInterval(t);
      if (voice.get().speaking === id) voice.set({ speaking: '' });
      done(myTurn === speechTurn);
    }
  }, 120);
});
export function speak(id: string, content: string): void {
  const again = voice.get().speaking === id;
  stopSpeaking();
  if (again) return; // the second press stops it
  const { voice_name, rate } = app.get().voice;
  const voices = localVoices();
  const lang = navigator.language.slice(0, 2);
  const chosen = voices.find((v) => v.name === voice_name) ?? voices.find((v) => v.default && v.lang.startsWith(lang)) ?? voices.find((v) => v.lang.startsWith(lang)) ?? voices[0];
  if (!chosen) { toast('This browser has no voice that works on the device.'); return; }
  const all = parts(spoken(content));
  if (!all.length) return;
  said = { text: content, until: Infinity };
  voice.set({ speaking: id });
  const done = () => { if (voice.get().speaking === id) voice.set({ speaking: '' }); };
  all.forEach((text, i) => {
    const u = new SpeechSynthesisUtterance(text);
    u.voice = chosen; u.lang = chosen.lang; u.rate = Number(rate) || 1;
    if (i === all.length - 1) u.onend = done;
    u.onerror = done;
    speechSynthesis.speak(u);
  });
}

let asked = false; // the question was dictated, so its answer may be read aloud
export const askedByVoice = () => { asked = true; };
afterReply((reply: Message) => {
  const wanted = asked && app.get().voice.read_replies;
  asked = false;
  if (wanted && !document.hidden) speak(reply.id, reply.sources ? withoutMarks(reply.content) : reply.content);
});

// ---- Dictation ----

const MOST_MS = 5 * 60 * 1000 - 2000; // the gateway takes five minutes
let recording: { stop(cancel: boolean): void } | null = null;
let turn = 0; // changes when a recording is given up, so that a late permission or answer is ignored
export function cancelDictation(): void {
  if (voice.get().mic === 'idle') return;
  turn++;
  recording?.stop(true);
  voice.set({ mic: 'idle', seconds: 0 });
}
beforeLeaving(() => { asked = false; stopSpeaking(); cancelDictation(); endAttending(); });

/** Starts to listen, or ends it. take gets the words, unless there are none. pause: it ends by itself after somebody spoke. none: nobody said anything. */
export async function dictate(take: (words: string) => void, hands: { pause?: boolean; none?(): void } = {}): Promise<void> {
  if (voice.get().mic === 'recording') { recording?.stop(false); return; }
  if (voice.get().mic !== 'idle') return;
  const mine = ++turn;
  stopSpeaking();
  voice.set({ mic: 'waiting', seconds: 0 });
  const quit = (text: string) => { if (mine !== turn) return; voice.set({ mic: 'idle' }); toast(text); };
  if (!app.get().models?.voice) await refreshModels(); // it may have been set up since the page opened
  if (mine !== turn) return;
  if (!app.get().models?.voice) { quit('Voice input is not set up yet. The guide says what it needs.'); return; }
  if (!navigator.mediaDevices) { quit('The microphone needs the https address of this app.'); return; }
  let stream: MediaStream;
  try { stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true } }); }
  catch (err) {
    const name = (err as Error).name;
    quit(name === 'NotAllowedError' ? 'The microphone is blocked. Allow it for this address in the browser, and in the settings of this device.' : name === 'NotFoundError' ? 'No microphone was found.' : 'The microphone could not start.');
    return;
  }
  let ears: AudioContext | null = null;
  let listen: ReturnType<typeof setInterval> | null = null;
  let timer: ReturnType<typeof setInterval> | null = null;
  let released = false;
  const release = () => {
    if (released) return;
    released = true;
    if (timer) { clearInterval(timer); timer = null; }
    if (listen) { clearInterval(listen); listen = null; }
    stream.getTracks().forEach((track) => track.stop());
    void ears?.close();
    ears = null;
    liveLevel = 0;
  };
  if (mine !== turn) { release(); return; }
  try {
    const recorder = new MediaRecorder(stream);
    const chunks: Blob[] = [];
    const since = Date.now();
    const stop = (cancel: boolean) => {
      if (recorder.state !== 'inactive') recorder.stop();
      if (cancel) {
        chunks.length = 0;
        release();
      }
    };
    let level = () => 0;
    let quiet: Quiet | null = null;
    if (hands.pause) {
      ears = new AudioContext();
      if (ears.state === 'suspended') void ears.resume().catch(() => undefined);
      const meter = ears.createAnalyser();
      meter.fftSize = 1024;
      ears.createMediaStreamSource(stream).connect(meter);
      const now = new Float32Array(meter.fftSize);
      level = () => { meter.getFloatTimeDomainData(now); return Math.sqrt(now.reduce((sum, v) => sum + v * v, 0) / now.length); };
      quiet = new Quiet();
    }
    listen = quiet ? setInterval(() => {
      const rms = level();
      recordLevel(rms);
      const what = quiet!.hear(rms, Date.now() - since);
      if (what === 'ended') stop(false);
      if (what === 'nobody') { stop(true); if (mine === turn) { turn++; voice.set({ mic: 'idle', seconds: 0 }); hands.none?.(); } }
    }, 60) : null;
    timer = setInterval(() => {
      voice.set({ seconds: Math.floor((Date.now() - since) / 1000) });
      if (Date.now() - since > MOST_MS) stop(false);
    }, 250);
    recorder.ondataavailable = (e) => { if (e.data.size) chunks.push(e.data); };
    recorder.onstop = () => {
      release();
      if (recording?.stop === stop) recording = null;
      if (mine === turn) void transcribe(new Blob(chunks, { type: recorder.mimeType }), mine, take, hands);
    };
    recording = { stop };
    recorder.start();
    voice.set({ mic: 'recording' });
  } catch {
    release();
    quit('The microphone could not start.');
  }
}

// ---- Listening all the time, for Pilot ----

const ALONE_MS = 5 * 60 * 1000; // after so long without a word it ends
let attending: { end(): void; loud(): boolean } | null = null;
export const endAttending = () => attending?.end();
/** Whether somebody speaks at this moment, so that a sentence can still go on. */
export const isLoud = () => !!attending?.loud();
/** Hears everything that is said until it is ended, phrase by phrase, also while Pilot works or speaks. clear: a whole request, as the engine sees it. over: what the computer itself was saying when this began. */
export async function attend(take: (words: string, clear: boolean, over: string) => void, ended: (why: string) => void): Promise<void> {
  endAttending();
  cancelDictation();
  let on = true;
  let stream: MediaStream | null = null;
  let ears: AudioContext | null = null;
  let timer: ReturnType<typeof setInterval> | undefined;
  let drop = () => {};
  let quiet = new Quiet(700, Infinity);
  const end = (why = '') => {
    if (!on) return;
    on = false;
    if (attending === me) attending = null;
    clearInterval(timer);
    drop();
    stream?.getTracks().forEach((t) => t.stop());
    void ears?.close();
    liveLevel = 0;
    voice.set({ open: false });
    ended(why);
  };
  const me = { end: () => end(), loud: () => quiet.begun };
  attending = me;
  voice.set({ open: true });
  if (!app.get().models?.voice) await refreshModels();
  if (!on) return;
  if (!app.get().models?.voice) { end('Voice input is not set up yet. The guide says what it needs.'); return; }
  if (!navigator.mediaDevices) { end('The microphone needs the https address of this app.'); return; }
  try {
    const got = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true } });
    if (!on) { got.getTracks().forEach((t) => t.stop()); return; }
    stream = got;
    ears = new AudioContext();
    if (ears.state === 'suspended') void ears.resume().catch(() => undefined);
    const meter = ears.createAnalyser();
    meter.fftSize = 1024;
    ears.createMediaStreamSource(got).connect(meter);
    const now = new Float32Array(meter.fftSize);
    const level = () => { meter.getFloatTimeDomainData(now); return Math.sqrt(now.reduce((sum, v) => sum + v * v, 0) / now.length); };
    let queue = Promise.resolve(); // the phrases keep their order
    let failed = 0;
    let last = Date.now();
    const words = async (blob: Blob, over: string) => {
      try {
        const { wav, silent } = await toWav(blob);
        if (silent || !on) return;
        const r = await readReply<{ text: string; clear?: boolean }>(fetch('/api/voice/transcriptions?for=pilot', { method: 'POST', credentials: 'same-origin', headers: { ...asMe(), 'Content-Type': 'audio/wav' }, body: wav }));
        failed = 0;
        if (on && r.text.trim()) take(r.text.trim(), !!r.clear, over);
      } catch (err) { if (++failed > 2) end(messageOf(err)); }
    };
    const phrase = () => {
      const recorder = new MediaRecorder(got);
      const chunks: Blob[] = [];
      let use = false;
      let over = '';
      const since = Date.now();
      quiet = new Quiet(700, Infinity, quiet.floor * 1.5); // a room can get louder
      recorder.ondataavailable = (e) => { if (e.data.size) chunks.push(e.data); };
      recorder.onstop = () => { if (use) queue = queue.then(() => words(new Blob(chunks, { type: recorder.mimeType }), over)); };
      drop = () => { if (recorder.state !== 'inactive') recorder.stop(); };
      recorder.start();
      clearInterval(timer);
      timer = setInterval(() => {
        const ms = Date.now() - since;
        const before = quiet.begun;
        const rms = level();
        recordLevel(rms);
        const what = quiet.hear(rms, ms);
        if (!before && quiet.begun) over = saying();
        if (quiet.begun) last = Date.now();
        else if (Date.now() - last > ALONE_MS) { end('Nobody said anything for five minutes, so it stopped listening.'); return; }
        // Without a word, a new recording begins now and then, so that a phrase never carries a long silence.
        if (what !== 'ended' && !(quiet.begun ? ms > 30_000 : ms > 12_000)) return;
        use = quiet.begun;
        phrase(); // the next one begins before this one ends, so that no word gets lost
        if (recorder.state !== 'inactive') recorder.stop();
      }, 60);
    };
    got.getAudioTracks()[0]?.addEventListener('ended', () => end('The microphone was taken away.'));
    phrase();
  } catch (err) {
    end((err as Error).name === 'NotAllowedError' ? 'The microphone is blocked. Allow it for this address in the browser, and in the settings of this device.' : 'The microphone could not start.');
  }
}

async function transcribe(blob: Blob, mine: number, take: (words: string) => void, hands: { pause?: boolean; none?(): void }): Promise<void> {
  voice.set({ mic: 'busy' });
  let words = '';
  let problem = '';
  try {
    const { wav, silent } = await toWav(blob);
    if (mine !== turn) return;
    if (silent) problem = 'No sound was recorded. Check the microphone.';
    else {
      words = (await readReply<{ text: string }>(fetch('/api/voice/transcriptions' + (hands.pause ? '?for=pilot' : ''), { method: 'POST', credentials: 'same-origin', headers: { ...asMe(), 'Content-Type': 'audio/wav' }, body: wav }))).text.trim();
      if (!words) problem = 'No speech was recognized.';
    }
  } catch (err) { problem = messageOf(err); }
  if (mine !== turn) return;
  voice.set({ mic: 'idle', seconds: 0 });
  if (!problem) take(words); else if (hands.none) hands.none(); else toast(problem);
}

async function toWav(blob: Blob): Promise<{ wav: ArrayBuffer; silent: boolean }> {
  const context = new AudioContext();
  let audio: AudioBuffer;
  try { audio = await context.decodeAudioData(await blob.arrayBuffer()); } catch { throw new Error('The recording could not be read.'); } finally { void context.close(); }
  const slow = new OfflineAudioContext(1, Math.max(1, Math.ceil(audio.duration * RATE)), RATE);
  const source = slow.createBufferSource();
  source.buffer = audio;
  source.connect(slow.destination);
  source.start();
  return encodeWav((await slow.startRendering()).getChannelData(0));
}

let open = chat.get().id; // another chat: what is read belongs to the one that was left
chat.subscribe(() => { const { id } = chat.get(); if (id === open) return; const wasNew = !open; open = id; if (wasNew) return; asked = false; if (voice.get().speaking) stopSpeaking(); });
