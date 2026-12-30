import type { PilotVisualMode } from './pilotMode';

export type BustRegion = 'head' | 'neck' | 'torso';

export interface Particle {
  /** Base 3D position on the procedural humanoid bust (y negative = top of head, y positive = chest). */
  bx: number;
  by: number;
  bz: number;
  /** Outward surface unit normal for Fresnel rim-lit shading. */
  nx: number;
  ny: number;
  nz: number;
  /** Current animated 3D position. */
  x: number;
  y: number;
  z: number;
  /** Anatomical region for state-specific animation. */
  region: BustRegion;
  /** Bottom-edge opacity fade (1 = solid, 0 = faded out at chest base). */
  fade: number;
  /** Deterministic per-particle phase and size weight. */
  phase: number;
  size: number;
  /** Color blend weight (0 = primary, 1 = accent). */
  mix: number;
  /** Normalized vertical coordinate 0 (crown) .. 1 (chest base). */
  band: number;
}

export interface ParticleTarget {
  x: number;
  y: number;
  z: number;
}

/** Deterministic PRNG (Mulberry32) so particle sampling is repeatable and testable. */
function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function normalize3(x: number, y: number, z: number): [number, number, number] {
  const len = Math.hypot(x, y, z) || 1;
  return [x / len, y / len, z / len];
}

/**
 * Computes the horizontal half-width (rx) and half-depth (rz) of the neck/trapezius/shoulders/chest
 * at vertical coordinate y in [-0.12 .. 1.05].
 */
function torsoProfile(y: number): { rx: number; rz: number } {
  if (y < 0.08) {
    // Slender neck with subtle collar flare
    const t = Math.max(0, (y + 0.12) / 0.2);
    const rx = 0.165 + 0.032 * t * t;
    const rz = 0.155 + 0.025 * t * t;
    return { rx, rz };
  }
  if (y < 0.54) {
    // Smooth trapezius-to-shoulder slope
    const t = (y - 0.08) / 0.46;
    const s = t * t * (3 - 2 * t); // smoothstep
    const rx = 0.197 + 0.88 * Math.pow(s, 0.88);
    const rz = 0.18 + 0.23 * s;
    return { rx, rz };
  }
  // Upper torso / deltoids tapering very gently downward
  const t = Math.min(1, (y - 0.54) / 0.51);
  const rx = 1.077 - 0.04 * t + 0.02 * Math.sin(t * Math.PI);
  const rz = 0.41 - 0.03 * t;
  return { rx, rz };
}

/**
 * Creates a deterministic 3D humanoid bust point cloud (head, jaw, neck, trapezius, shoulders,
 * and softly fading upper chest) with outward surface normals for Fresnel rim lighting (LR-30).
 */
export function createParticles(count: number): Particle[] {
  const n = Math.max(24, Math.min(2500, Math.floor(count)));
  const rand = mulberry32(0x5e0a91c3);
  const out: Particle[] = [];

  // Allocate ~46% head, ~10% neck, ~44% shoulders & upper chest (exact sum = n)
  const headCount = Math.max(10, Math.round(n * 0.46));
  const neckCount = Math.max(4, Math.round(n * 0.1));
  const torsoCount = n - headCount - neckCount;

  const golden = Math.PI * (3 - Math.sqrt(5));

  // 1. Head & sculpted jaw (y from -1.06 crown down to -0.09 chin)
  for (let i = 0; i < headCount; i++) {
    const t = (i + 0.5) / headCount;
    // Slight jitter around Fibonacci lattice for organic stippled point-cloud texture
    const u = Math.max(-0.995, Math.min(0.995, 1 - 2 * t + (rand() - 0.5) * 0.035));
    const phi = golden * i + (rand() - 0.5) * 0.12;
    const sinTheta = Math.sqrt(Math.max(0, 1 - u * u));

    // Base cranium ellipsoid centered at y = -0.58
    const cy = -0.58;
    const ry = 0.47;
    const rawY = cy - u * ry; // u=+1 -> crown (-1.05), u=-1 -> chin (-0.11)

    // Sculpt width & depth: fuller cranium at temples, tapering cleanly to jaw/chin
    let rx = 0.385;
    let rz = 0.42;
    if (u < 0.05) {
      // Lower face / jaw taper
      const jaw = Math.min(1, (0.05 - u) / 1.05);
      rx *= 1 - 0.34 * Math.pow(jaw, 1.35);
      rz *= 1 - 0.24 * Math.pow(jaw, 1.4);
    } else {
      // Subtle cranium fullness above brow
      const brow = Math.sin(((u - 0.05) / 0.95) * Math.PI);
      rx *= 1 + 0.05 * brow;
    }

    const bx = Math.cos(phi) * sinTheta * rx;
    const by = rawY;
    const bz = Math.sin(phi) * sinTheta * rz;
    const [nx, ny, nz] = normalize3(bx / (rx * rx), (by - cy) / (ry * ry), bz / (rz * rz));

    out.push({
      bx,
      by,
      bz,
      nx,
      ny,
      nz,
      x: bx,
      y: by,
      z: bz,
      region: 'head',
      fade: 1,
      phase: rand() * Math.PI * 2,
      size: 0.65 + rand() * 0.72,
      mix: rand(),
      band: Math.max(0, Math.min(1, (by + 1.06) / 2.1)),
    });
  }

  // 2. Neck (y from -0.12 to +0.10)
  for (let i = 0; i < neckCount; i++) {
    const t = (i + rand() * 0.85) / neckCount;
    const by = -0.12 + t * 0.22;
    const phi = golden * (i + headCount) + (rand() - 0.5) * 0.25;
    const { rx, rz } = torsoProfile(by);
    const bx = Math.cos(phi) * rx;
    const bz = Math.sin(phi) * rz;
    const [nx, ny, nz] = normalize3(bx / (rx * rx), -0.08, bz / (rz * rz));

    out.push({
      bx,
      by,
      bz,
      nx,
      ny,
      nz,
      x: bx,
      y: by,
      z: bz,
      region: 'neck',
      fade: 1,
      phase: rand() * Math.PI * 2,
      size: 0.62 + rand() * 0.68,
      mix: rand(),
      band: Math.max(0, Math.min(1, (by + 1.06) / 2.1)),
    });
  }

  // 3. Shoulders, trapezius & fading upper chest (y from +0.08 to +1.04)
  for (let i = 0; i < torsoCount; i++) {
    // Slightly denser near the trapezius/shoulder silhouette, tapering softly at bottom
    const u = Math.pow(rand(), 0.92);
    const by = 0.08 + u * 0.96;
    const phi = golden * (i + headCount + neckCount) + (rand() - 0.5) * 0.28;
    const { rx, rz } = torsoProfile(by);

    // Subtle organic surface jitter
    const rScale = 0.97 + rand() * 0.06;
    const bx = Math.cos(phi) * rx * rScale;
    const bz = Math.sin(phi) * rz * rScale;

    // Approximate slope normal along trapezius so top shoulder rim catches Fresnel light cleanly
    const eps = 0.02;
    const pNext = torsoProfile(Math.min(1.04, by + eps));
    const drx = (pNext.rx - rx) / eps;
    const slopeY = -Math.min(1.2, Math.max(-0.3, drx * 0.55));
    const [nx, ny, nz] = normalize3(bx / (rx * rx), slopeY, bz / (rz * rz));

    // Soft fade out below y = 0.58 so the bust dissolves cleanly into the backdrop
    const fade = by < 0.58 ? 1 : Math.max(0.02, 1 - Math.pow((by - 0.58) / 0.46, 1.35));

    out.push({
      bx,
      by,
      bz,
      nx,
      ny,
      nz,
      x: bx,
      y: by,
      z: bz,
      region: 'torso',
      fade,
      phase: rand() * Math.PI * 2,
      size: 0.62 + rand() * 0.72,
      mix: rand(),
      band: Math.max(0, Math.min(1, (by + 1.06) / 2.1)),
    });
  }

  return out;
}

/**
 * Computes the target 3D position for a humanoid bust particle in the given PilotVisualMode.
 * Pure and deterministic so it can be tested directly (LR-30).
 */
export function targetForParticle(
  p: Particle,
  mode: PilotVisualMode,
  timeSec: number,
  audioAmp: number,
): ParticleTarget {
  const amp = Math.max(0, Math.min(1, audioAmp));
  const isHead = p.region === 'head';
  const isTorso = p.region === 'torso';

  switch (mode) {
    case 'idle': {
      // Gentle chest breathing and calm micro-shimmer
      const breath = Math.sin(timeSec * 1.35) * (isTorso ? 0.022 : 0.008);
      const shimmer = Math.sin(timeSec * 1.6 + p.phase) * 0.008;
      return {
        x: p.bx * (1 + breath * 0.6) + p.nx * shimmer,
        y: p.by - breath * (isHead ? 0.6 : 1.0),
        z: p.bz * (1 + breath) + p.nz * shimmer,
      };
    }
    case 'listening': {
      // Audio-reactive outward expansion & acoustic ripple across the bust
      const wave = Math.sin(p.by * 5.2 - timeSec * 5.0 + p.phase) * (0.014 + amp * 0.08);
      const expand = 1 + amp * 0.24 + wave;
      const tilt = isHead ? Math.sin(timeSec * 1.4) * 0.03 : 0;
      return {
        x: p.bx * expand + tilt,
        y: p.by * (1 + amp * 0.1) - amp * 0.03,
        z: p.bz * expand + p.nz * (amp * 0.09),
      };
    }
    case 'transcribing': {
      // Crisp luminous vertical scan wave sweeping through the bust
      const scanY = -1.05 + ((timeSec * 1.15) % 2.1);
      const dist = Math.abs(p.by - scanY);
      const bandBoost = Math.exp(-dist * dist * 16) * 0.085;
      return {
        x: p.bx + p.nx * bandBoost,
        y: p.by + Math.sin(timeSec * 4 + p.phase) * 0.008,
        z: p.bz + p.nz * bandBoost,
      };
    }
    case 'thinking': {
      // Luminous neural crown pulse in the head while shoulders stay composed
      const cortex = isHead
        ? 0.045 * Math.sin(timeSec * 3.1 + p.band * 10 + p.phase) + 0.025
        : 0.01 * Math.sin(timeSec * 1.8 + p.phase);
      const swirl = isHead ? Math.sin(timeSec * 2.1 + p.phase) * 0.025 : 0;
      return {
        x: p.bx + p.nx * cortex + swirl,
        y: p.by - (isHead ? 0.018 * Math.sin(timeSec * 2.2) : 0),
        z: p.bz + p.nz * cortex,
      };
    }
    case 'working': {
      // Energetic directional flow rippling through shoulders & torso
      const flow = isTorso
        ? Math.sin(p.bx * 4.5 - timeSec * 5.2 + p.phase) * 0.045
        : Math.sin(timeSec * 3.4 + p.phase) * 0.018;
      return {
        x: p.bx + p.nx * flow,
        y: p.by + (isTorso ? Math.cos(p.bx * 3.5 + timeSec * 4.2) * 0.016 : -0.01),
        z: p.bz + p.nz * flow,
      };
    }
    case 'speaking': {
      // Expressive vocal resonance centered around jaw, neck, and upper chest
      const cadence = 0.5 + 0.5 * Math.sin(timeSec * 7.8) * Math.cos(timeSec * 3.3);
      const vocal = Math.max(amp, cadence * 0.78);
      const throatFocus = Math.exp(-Math.pow((p.by + 0.12) * 2.2, 2));
      const pulse = (0.018 + vocal * (0.06 + 0.085 * throatFocus)) *
        (0.65 + 0.35 * Math.sin(p.phase + timeSec * 6.5));
      return {
        x: p.bx + p.nx * pulse,
        y: p.by - vocal * 0.022 * (isHead ? 1 : 0.4),
        z: p.bz + p.nz * pulse,
      };
    }
    case 'awaiting_approval': {
      // Calm, unmistakable pulsing silhouette expansion to draw attention
      const beat = 0.5 + 0.5 * Math.sin(timeSec * 3.6);
      const lift = 0.025 + beat * 0.06;
      return {
        x: p.bx * (1 + lift * 0.7) + p.nx * (lift * 0.5),
        y: p.by - beat * 0.02,
        z: p.bz * (1 + lift * 0.7) + p.nz * (lift * 0.5),
      };
    }
    case 'paused': {
      // Softly suspended calm breath
      const drift = 0.012 * Math.sin(timeSec * 0.65 + p.phase);
      return { x: p.bx * 0.97, y: p.by + 0.03 + drift, z: p.bz * 0.97 };
    }
    case 'halted': {
      // Quiet, settled lower posture
      const settle = 0.008 * Math.cos(timeSec * 0.8 + p.phase);
      return { x: p.bx * 0.98 + settle, y: p.by + 0.06, z: p.bz * 0.98 };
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
  const stiffness = mode === 'listening' || mode === 'speaking' ? 11 : mode === 'working' ? 8.5 : 6;
  const lerp = 1 - Math.exp(-stiffness * dt);

  for (let i = 0; i < particles.length; i++) {
    const p = particles[i]!;
    const target = targetForParticle(p, mode, timeSec, audioAmp);
    p.x += (target.x - p.x) * lerp;
    p.y += (target.y - p.y) * lerp;
    p.z += (target.z - p.z) * lerp;
  }
}
