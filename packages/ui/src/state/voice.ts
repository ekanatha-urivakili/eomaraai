import { messageOf, readReply } from '../api/client';
import type { Message } from '../api/types';
import { encodeWav, parts, Quiet, RATE, spoken, withoutMarks } from '../lib/speech';
import { app, beforeLeaving, refreshModels, toast } from './app';
import { afterReply, chat } from './chat';
import { createStore } from './store';

// Dictation and reading aloud. Both run on the person's own machines: a recording goes to the gateway only,
// and only voices that work without a network are used.

interface VoiceState { mic: 'idle' | 'waiting' | 'recording' | 'busy'; seconds: number; speaking: string } // speaking: the id of a message
export const voice = createStore<VoiceState>({ mic: 'idle', seconds: 0, speaking: '' });

// ---- Reading aloud ----

let speechTurn = 0;
export const localVoices = () => ('speechSynthesis' in window ? speechSynthesis.getVoices().filter((v) => v.localService) : []);
export function stopSpeaking(): void {
  speechTurn++;
  voice.set({ speaking: '' });
  if ('speechSynthesis' in window) speechSynthesis.cancel();
}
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
beforeLeaving(() => { asked = false; stopSpeaking(); cancelDictation(); });

/** Starts to listen, or ends it. take gets the words, unless there are none. pause: it ends by itself after somebody spoke. none: nobody said anything. */
export async function dictate(take: (words: string) => void, hands: { pause?: boolean; none?(): void } = {}): Promise<void> {
  if (voice.get().mic === 'recording') { recording?.stop(false); return; }
  if (voice.get().mic !== 'idle') return;
  const mine = ++turn;
  stopSpeaking();
  voice.set({ mic: 'waiting', seconds: 0 });
  const quit = (text: string) => { if (mine !== turn) return; voice.set({ mic: 'idle' }); toast(text); };
  if (!app.get().models?.voice) await refreshModels(); // it may have been set up since the page opened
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
  const release = () => {
    if (timer) { clearInterval(timer); timer = null; }
    if (listen) { clearInterval(listen); listen = null; }
    stream.getTracks().forEach((track) => track.stop());
    void ears?.close();
    ears = null;
  };
  if (mine !== turn) { release(); return; }
  try {
    const recorder = new MediaRecorder(stream);
    const chunks: Blob[] = [];
    const since = Date.now();
    const stop = (cancel: boolean) => { if (cancel) chunks.length = 0; if (recorder.state !== 'inactive') recorder.stop(); };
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
      const what = quiet!.hear(level(), Date.now() - since);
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

async function transcribe(blob: Blob, mine: number, take: (words: string) => void, hands: { pause?: boolean; none?(): void }): Promise<void> {
  voice.set({ mic: 'busy' });
  let words = '';
  let problem = '';
  try {
    const { wav, silent } = await toWav(blob);
    if (silent) problem = 'No sound was recorded. Check the microphone.';
    else {
      words = (await readReply<{ text: string }>(fetch('/api/voice/transcriptions' + (hands.pause ? '?for=pilot' : ''), { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'audio/wav' }, body: wav }))).text.trim();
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
