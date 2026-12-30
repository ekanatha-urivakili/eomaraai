import { describe, expect, it } from 'vitest';
import type { AgentRun } from '../api/types';
import { createParticles, stepParticles, targetForParticle } from './particleMath';
import { MODE_PALETTES, pilotModeCaption, resolvePilotMode, type PilotVisualMode } from './pilotMode';

const baseRun = (over: Partial<AgentRun> = {}): AgentRun => ({
  id: 'run-1',
  agent: 'pilot',
  goal: 'Open Notes',
  model: 'llama3',
  state: 'thinking',
  tainted: false,
  mode: 'ask',
  steps: [],
  created_at: '2026-12-29T00:00:00Z',
  ...over,
});

describe('resolvePilotMode (LR-22)', () => {
  it('maps each individual state deterministically', () => {
    expect(resolvePilotMode({ mic: 'idle', open: false, speaking: '' })).toBe('idle');
    expect(resolvePilotMode({ mic: 'recording', open: false, speaking: '' })).toBe('listening');
    expect(resolvePilotMode({ mic: 'waiting', open: false, speaking: '' })).toBe('listening');
    expect(resolvePilotMode({ mic: 'idle', open: true, speaking: '' })).toBe('listening');
    expect(resolvePilotMode({ mic: 'busy', open: false, speaking: '' })).toBe('transcribing');
    expect(resolvePilotMode({ mic: 'idle', open: false, speaking: 'say-1' })).toBe('speaking');
    expect(resolvePilotMode({ mic: 'idle', open: false, speaking: '', run: baseRun({ state: 'thinking' }) })).toBe('thinking');
    expect(resolvePilotMode({ mic: 'idle', open: false, speaking: '', run: baseRun({ state: 'waiting' }) })).toBe('thinking');
    expect(resolvePilotMode({ mic: 'idle', open: false, speaking: '', run: baseRun({ state: 'executing' }) })).toBe('working');
    expect(resolvePilotMode({ mic: 'idle', open: false, speaking: '', run: baseRun({ state: 'executing', paused: true }) })).toBe('paused');
    expect(resolvePilotMode({ mic: 'idle', open: false, speaking: '', run: baseRun({ state: 'halted' }) })).toBe('halted');
    expect(resolvePilotMode({ mic: 'idle', open: false, speaking: '', error: 'offline' })).toBe('halted');
    expect(
      resolvePilotMode({
        mic: 'idle',
        open: false,
        speaking: '',
        run: baseRun({
          state: 'awaiting_approval',
          pending_approval: { step_id: 's1', tool: 'click', args: {}, action_digest: 'abc', reason: 'First time', says: 'Opens Notes', taint_forced: false, expires_at: '2026-12-29T01:00:00Z' },
        }),
      }),
    ).toBe('awaiting_approval');
  });

  it('enforces priority order: awaiting_approval > halted > transcribing > listening > speaking > paused > thinking > working > idle', () => {
    const approvalRun = baseRun({
      state: 'awaiting_approval',
      paused: true,
      pending_approval: { step_id: 's1', tool: 'click', args: {}, action_digest: 'abc', reason: 'Ask', says: 'Presses Send', taint_forced: false, expires_at: '2026-12-29T01:00:00Z' },
    });
    expect(resolvePilotMode({ mic: 'busy', open: true, speaking: 'say-1', run: approvalRun, error: 'err' })).toBe('awaiting_approval');
    expect(resolvePilotMode({ mic: 'recording', open: false, speaking: 'say-1', run: approvalRun })).toBe('awaiting_approval');
    expect(resolvePilotMode({ mic: 'idle', open: true, speaking: 'say-1', run: approvalRun, error: 'err' })).toBe('awaiting_approval');
    expect(resolvePilotMode({ mic: 'idle', open: true, speaking: 'say-1', run: baseRun({ state: 'halted' }) })).toBe('halted');
    expect(resolvePilotMode({ mic: 'idle', open: true, speaking: '', run: baseRun({ state: 'halted' }) })).toBe('halted');
    expect(resolvePilotMode({ mic: 'idle', open: true, speaking: '', run: baseRun({ state: 'executing', paused: true }) })).toBe('listening');
    expect(resolvePilotMode({ mic: 'idle', open: false, speaking: '', run: baseRun({ state: 'executing', paused: true }) })).toBe('paused');
  });

  it('keeps a stopped run above voice activity when no approval is pending', () => {
    const run = baseRun({ state: 'halted' });
    expect(resolvePilotMode({ mic: 'busy', open: true, speaking: 'say-1', run })).toBe('halted');
  });

  it('provides accessible captions and palettes for every mode', () => {
    const modes: PilotVisualMode[] = [
      'idle', 'listening', 'transcribing', 'thinking', 'working', 'speaking', 'awaiting_approval', 'paused', 'halted',
    ];
    for (const m of modes) {
      expect(MODE_PALETTES[m].badge.length).toBeGreaterThan(0);
      expect(pilotModeCaption(m, { mic: 'idle', open: false, speaking: '', pilotOn: true }).length).toBeGreaterThan(0);
    }
    expect(pilotModeCaption('idle', { mic: 'idle', open: false, speaking: '', pilotOn: false })).toBe('Pilot is off');
    // Keep listening goes on after a task has stopped, so the words say that the microphone is still open.
    const halted = { mic: 'idle', speaking: '', pilotOn: true } as const;
    expect(pilotModeCaption('halted', { ...halted, open: false })).toBe('Pilot stopped');
    expect(pilotModeCaption('halted', { ...halted, open: true })).toBe('Pilot stopped. Still listening…');
    expect(pilotModeCaption('halted', { ...halted, open: true, error: 'offline' })).toBe('Could not reach Pilot. Still listening…');
    expect(pilotModeCaption('listening', { mic: 'waiting', open: false, speaking: '', pilotOn: true })).toContain('microphone');
  });
});

describe('particleMath (IR-7, LR-24, LR-30, NF-11)', () => {
  it('bounds particle counts and produces finite humanoid bust coordinates and normals for all modes', () => {
    expect(createParticles(10).length).toBe(24);
    expect(createParticles(5000).length).toBe(2500);
    const particles = createParticles(120);
    expect(particles.some((p) => p.region === 'head')).toBe(true);
    expect(particles.some((p) => p.region === 'neck')).toBe(true);
    expect(particles.some((p) => p.region === 'torso')).toBe(true);
    const modes: PilotVisualMode[] = [
      'idle', 'listening', 'transcribing', 'thinking', 'working', 'speaking', 'awaiting_approval', 'paused', 'halted',
    ];
    for (const mode of modes) {
      stepParticles(particles, mode, 1.25, 0.016, 0.4);
      for (const p of particles) {
        expect(Number.isFinite(p.x)).toBe(true);
        expect(Number.isFinite(p.y)).toBe(true);
        expect(Number.isFinite(p.z)).toBe(true);
        expect(Math.hypot(p.nx, p.ny, p.nz)).toBeCloseTo(1, 3);
      }
    }
  });

  it('expands listening particle radius in response to live microphone amplitude', () => {
    const p = createParticles(48)[10]!;
    const quiet = targetForParticle(p, 'listening', 1.0, 0.0);
    const loud = targetForParticle(p, 'listening', 1.0, 0.9);
    const rQuiet = Math.hypot(quiet.x, quiet.y, quiet.z);
    const rLoud = Math.hypot(loud.x, loud.y, loud.z);
    expect(rLoud).toBeGreaterThan(rQuiet);
  });
});

describe('Pilot routing (LR-23)', () => {
  it('routes /app/pilot/live and /app/pilot/small cleanly', async () => {
    const g = globalThis as Record<string, unknown>;
    const hadLocation = 'location' in g;
    const prevLocation = g.location;
    const hadWindow = 'window' in g;
    const prevWindow = g.window;
    const hadMatchMedia = 'matchMedia' in g;
    const prevMatchMedia = g.matchMedia;
    const mq = { matches: false, addEventListener: () => {} };
    g.location = { pathname: '/app/pilot/live', hostname: 'localhost' };
    g.window = { matchMedia: () => mq, addEventListener: () => {} };
    g.matchMedia = () => mq;
    try {
      const { routeOf } = await import('../state/app');
      expect(routeOf('/app/pilot/live')).toEqual({ tab: 'chats', page: 'pilot', section: 'live' });
      expect(routeOf('/app/pilot/small')).toEqual({ tab: 'chats', page: 'pilot', section: 'small' });
      expect(routeOf('/app/pilot')).toEqual({ tab: 'chats', page: 'pilot' });
    } finally {
      if (hadLocation) g.location = prevLocation; else delete g.location;
      if (hadWindow) g.window = prevWindow; else delete g.window;
      if (hadMatchMedia) g.matchMedia = prevMatchMedia; else delete g.matchMedia;
    }
  });
});
