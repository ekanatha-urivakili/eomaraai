import type { PilotVisualMode } from './pilotMode';

export interface Particle {
  /** Base spherical unit vector on a Fibonacci lattice. */
  bx: number;
  by: number;
  bz: number;
  /** Current 3D position in normalized space (~ -1.6 .. 1.6). */
  x: number;
  y: number;
  z: number;
  /** Deterministic per-particle phase and size weight. */
  phase: number;
  size: number;
  /** Color blend weight (0 = primary, 1 = accent). */
  mix: number;
  /** Ring/band index 0..1. */
  band: number;
}

export interface ParticleTarget {
  x: number;
  y: number;
  z: number;
}

const GOLDEN_ANGLE = Math.PI * (3 - Math.sqrt(5));

/** Creates a deterministic Fibonacci-sphere particle field. */
export function createParticles(count: number): Particle[] {
  const n = Math.max(24, Math.min(600, Math.floor(count)));
  const out: Particle[] = [];
  for (let i = 0; i < n; i++) {
    const t = (i + 0.5) / n;
    const y = 1 - 2 * t;
    const r = Math.sqrt(Math.max(0, 1 - y * y));
    const theta = GOLDEN_ANGLE * i;
    const bx = Math.cos(theta) * r;
    const bz = Math.sin(theta) * r;
    out.push({
      bx,
      by: y,
      bz,
      x: bx,
      y,
      z: bz,
      phase: (i * 1.6180339887) % (Math.PI * 2),
      size: 0.72 + ((i * 37) % 100) / 115,
      mix: ((i * 53) % 100) / 100,
      band: t,
    });
  }
  return out;
}

/**
 * Computes the target 3D position for a particle in the given PilotVisualMode.
 * Pure and deterministic so it can be tested directly.
 */
export function targetForParticle(
  p: Particle,
  mode: PilotVisualMode,
  timeSec: number,
  audioAmp: number,
): ParticleTarget {
  const amp = Math.max(0, Math.min(1, audioAmp));

  switch (mode) {
    case 'idle': {
      // Calm breathing Fibonacci sphere
      const breathe = 0.88 + 0.045 * Math.sin(timeSec * 1.2 + p.phase);
      return { x: p.bx * breathe, y: p.by * breathe, z: p.bz * breathe };
    }
    case 'listening': {
      // Audio-reactive pulsing sphere with responsive outward ripples
      const wave = Math.sin(p.by * 5 + timeSec * 4.5 + p.phase) * (0.06 + amp * 0.28);
      const radius = 0.86 + amp * 0.32 + wave;
      return { x: p.bx * radius, y: p.by * radius, z: p.bz * radius };
    }
    case 'transcribing': {
      // Converging luminous orbital ring
      const angle = p.phase * 3 + timeSec * 2.4;
      const ringR = 0.74 + 0.12 * Math.sin(p.band * Math.PI * 4 + timeSec * 3);
      const lift = (p.band - 0.5) * 0.24 * Math.cos(timeSec * 2 + p.phase);
      return {
        x: Math.cos(angle) * ringR,
        y: lift,
        z: Math.sin(angle) * ringR,
      };
    }
    case 'thinking': {
      // Dual counter-rotating neural helices around an active core
      const dir = p.mix > 0.5 ? 1 : -1;
      const twist = p.by * 3.2 + timeSec * 1.9 * dir;
      const cos = Math.cos(twist);
      const sin = Math.sin(twist);
      const rx = p.bx * cos - p.bz * sin;
      const rz = p.bx * sin + p.bz * cos;
      const pulse = 0.78 + 0.18 * Math.sin(timeSec * 2.6 + p.band * 6.28);
      return { x: rx * pulse, y: p.by * (0.85 + 0.1 * Math.cos(timeSec * 2 + p.phase)), z: rz * pulse };
    }
    case 'working': {
      // Energetic toroidal stream representing active step execution
      const u = p.phase * 2 + timeSec * 2.2;
      const v = p.band * Math.PI * 2 + timeSec * 3.1;
      const major = 0.78;
      const minor = 0.26 + 0.05 * Math.sin(timeSec * 4 + p.phase);
      const radial = major + minor * Math.cos(v);
      return {
        x: Math.cos(u) * radial,
        y: minor * Math.sin(v),
        z: Math.sin(u) * radial,
      };
    }
    case 'speaking': {
      // Organic multi-harmonic voice bloom
      const cadence = 0.5 + 0.5 * Math.sin(timeSec * 7.5) * Math.cos(timeSec * 3.1);
      const vocal = Math.max(amp, cadence * 0.75);
      const harmonic =
        Math.sin(p.bx * 4.5 + timeSec * 5.2) *
        Math.cos(p.by * 4.5 - timeSec * 4.1) *
        (0.14 + vocal * 0.3);
      const radius = 0.86 + vocal * 0.22 + harmonic;
      return { x: p.bx * radius, y: p.by * radius, z: p.bz * radius };
    }
    case 'awaiting_approval': {
      // Distinct pulsing double-ring beacon
      const inner = p.mix < 0.45;
      const angle = p.band * Math.PI * 2 + timeSec * (inner ? -0.9 : 0.7);
      const pulse = 1 + 0.07 * Math.sin(timeSec * 3.4 + (inner ? 0 : Math.PI));
      const r = (inner ? 0.56 : 0.94) * pulse;
      const thickness = (p.by * 0.12);
      return { x: Math.cos(angle) * r, y: thickness, z: Math.sin(angle) * r };
    }
    case 'paused': {
      // Softly suspended, flattened slow drift
      const drift = 0.04 * Math.sin(timeSec * 0.6 + p.phase);
      return { x: p.bx * 0.82, y: p.by * 0.52 + drift, z: p.bz * 0.82 };
    }
    case 'halted': {
      // Settled dispersed halo
      const settle = 0.96 + 0.04 * Math.cos(timeSec * 0.9 + p.phase);
      return { x: p.bx * settle, y: p.by * 0.68 - 0.08, z: p.bz * settle };
    }
  }
}

/** Smoothly advances particles toward their current mode formation. */
export function stepParticles(
  particles: Particle[],
  mode: PilotVisualMode,
  timeSec: number,
  dtSec: number,
  audioAmp: number,
): void {
  const dt = Math.min(0.05, Math.max(0.001, dtSec));
  const stiffness = mode === 'listening' || mode === 'speaking' ? 10 : mode === 'working' ? 8 : 5.5;
  const lerp = 1 - Math.exp(-stiffness * dt);

  for (let i = 0; i < particles.length; i++) {
    const p = particles[i]!;
    const target = targetForParticle(p, mode, timeSec, audioAmp);
    p.x += (target.x - p.x) * lerp;
    p.y += (target.y - p.y) * lerp;
    p.z += (target.z - p.z) * lerp;
  }
}
