import type { AgentRun } from '../api/types';

/** Deterministic visual modes for the Pilot Particle Live Screen (LR-22). */
export type PilotVisualMode =
  | 'idle'
  | 'listening'
  | 'transcribing'
  | 'thinking'
  | 'working'
  | 'speaking'
  | 'awaiting_approval'
  | 'paused'
  | 'halted';

export interface PilotModeInput {
  mic: 'idle' | 'waiting' | 'recording' | 'busy';
  open: boolean;
  speaking: string;
  run?: AgentRun;
  error?: string;
  pilotOn?: boolean;
}

export const isRunActive = (run?: AgentRun) => !!run && run.state !== 'done' && run.state !== 'halted';

/**
 * Maps Pilot + voice state into one deterministic visual mode.
 * Active push-to-talk capture (`busy` / `recording` / `waiting`) always surfaces
 * so the user knows the microphone is live (even while answering an approval);
 * otherwise approval and halted states take precedence over passive states.
 */
export function resolvePilotMode(input: PilotModeInput): PilotVisualMode {
  const { mic, open, speaking, run, error } = input;
  const active = isRunActive(run);
  if (mic === 'busy') return 'transcribing';
  if (mic === 'recording' || mic === 'waiting') return 'listening';
  if (active && run?.pending_approval) return 'awaiting_approval';
  if (speaking.startsWith('say')) return 'speaking';
  if (error || run?.state === 'halted') return 'halted';
  if (open) return 'listening';
  if (active && run?.paused) return 'paused';
  if (run?.state === 'thinking' || run?.state === 'waiting') return 'thinking';
  if (run?.state === 'executing') return 'working';
  return 'idle';
}

/** Accessible live status caption matching the resolved mode. */
export function pilotModeCaption(mode: PilotVisualMode, input: PilotModeInput): string {
  if (input.pilotOn === false) return 'Pilot is off';
  if (input.mic === 'waiting') return 'Allow the microphone if you are asked';
  switch (mode) {
    case 'awaiting_approval': return 'Waiting for your answer';
    case 'halted': return (input.error ? 'Could not reach Pilot' : 'Pilot stopped') + (input.open ? '. Still listening…' : '');
    case 'transcribing': return 'Turning speech into text…';
    case 'listening': return 'Listening…';
    case 'speaking': return 'Speaking…';
    case 'paused': return 'Waiting while you use the mouse or the keyboard';
    case 'thinking': return 'Thinking…';
    case 'working': return 'Working…';
    case 'idle': return 'Press and say what to do';
  }
}

export interface ModePalette {
  /** Primary particle RGB on dark surfaces. */
  darkPrimary: [number, number, number];
  /** Secondary accent particle RGB on dark surfaces. */
  darkAccent: [number, number, number];
  /** Primary particle RGB on light surfaces. */
  lightPrimary: [number, number, number];
  /** Secondary accent particle RGB on light surfaces. */
  lightAccent: [number, number, number];
  /** Short badge title for HUD. */
  badge: string;
}

export const MODE_PALETTES: Record<PilotVisualMode, ModePalette> = {
  idle: {
    darkPrimary: [148, 179, 255],
    darkAccent: [96, 165, 250],
    lightPrimary: [59, 91, 219],
    lightAccent: [37, 99, 235],
    badge: 'Idle',
  },
  listening: {
    darkPrimary: [52, 211, 153],
    darkAccent: [45, 212, 191],
    lightPrimary: [5, 150, 105],
    lightAccent: [13, 148, 136],
    badge: 'Listening',
  },
  transcribing: {
    darkPrimary: [167, 139, 250],
    darkAccent: [129, 140, 248],
    lightPrimary: [109, 40, 217],
    lightAccent: [79, 70, 229],
    badge: 'Transcribing',
  },
  thinking: {
    darkPrimary: [192, 132, 252],
    darkAccent: [96, 165, 250],
    lightPrimary: [126, 34, 206],
    lightAccent: [37, 99, 235],
    badge: 'Thinking',
  },
  working: {
    darkPrimary: [56, 189, 248],
    darkAccent: [129, 140, 248],
    lightPrimary: [2, 132, 199],
    lightAccent: [67, 56, 202],
    badge: 'Working',
  },
  speaking: {
    darkPrimary: [244, 114, 182],
    darkAccent: [168, 85, 247],
    lightPrimary: [219, 39, 119],
    lightAccent: [126, 34, 206],
    badge: 'Voice',
  },
  awaiting_approval: {
    darkPrimary: [251, 191, 36],
    darkAccent: [245, 158, 11],
    lightPrimary: [180, 83, 9],
    lightAccent: [217, 119, 6],
    badge: 'Needs you',
  },
  paused: {
    darkPrimary: [148, 163, 184],
    darkAccent: [203, 213, 225],
    lightPrimary: [71, 85, 105],
    lightAccent: [100, 116, 139],
    badge: 'Paused',
  },
  halted: {
    darkPrimary: [248, 113, 113],
    darkAccent: [251, 146, 60],
    lightPrimary: [185, 28, 28],
    lightAccent: [220, 38, 38],
    badge: 'Stopped',
  },
};
