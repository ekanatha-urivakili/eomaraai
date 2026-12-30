import { useEffect, useRef, useState } from 'react';
import { createParticles, stepParticles } from '../lib/particleMath';
import { MODE_PALETTES, type PilotVisualMode } from '../lib/pilotMode';
import { app } from '../state/app';
import { useStore } from '../state/store';
import { audioLevel } from '../state/voice';

function isDarkSurface(): boolean {
  if (typeof document === 'undefined') return true;
  const theme = document.documentElement.dataset.theme;
  if (theme) return theme === 'dark' || theme === 'midnight';
  return typeof window !== 'undefined' && window.matchMedia?.('(prefers-color-scheme: dark)').matches;
}

function useReducedMotion(): boolean {
  const pref = useStore(app, (s) => s.prefs.motion);
  const [osReduced, setOsReduced] = useState(() =>
    typeof window !== 'undefined' && !!window.matchMedia?.('(prefers-reduced-motion: reduce)').matches,
  );
  useEffect(() => {
    if (typeof window === 'undefined' || !window.matchMedia) return;
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    const onChange = () => setOsReduced(mq.matches);
    mq.addEventListener?.('change', onChange);
    return () => mq.removeEventListener?.('change', onChange);
  }, []);
  if (pref === 'reduced' || pref === 'reduce' || pref === 'off') return true;
  if (pref === 'full') return false;
  return osReduced;
}

/**
 * Zero-dependency Canvas 2D 3D-projected particle visualizer for Pilot states (IR-7, NF-11).
 * Automatically pauses when document.hidden is true and falls back to a calm orb under reduced motion.
 */
export function ParticleAgent({ mode, compact = false, still = false }: { mode: PilotVisualMode; compact?: boolean; still?: boolean }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const modeRef = useRef<PilotVisualMode>(mode);
  modeRef.current = mode;
  const reducedMotion = useReducedMotion();
  const reduced = still || reducedMotion;
  const colorModePref = useStore(app, (s) => s.prefs.color_mode);

  useEffect(() => {
    if (reduced) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const particles = createParticles(compact ? 220 : 420);
    let raf = 0;
    let lastMs = performance.now();
    let elapsed = 0;
    let rotY = 0;
    let rotX = 0.25;
    let width = 300;
    let height = 300;

    // Smoothly interpolated RGB color state
    let dark = isDarkSurface();
    const initial = MODE_PALETTES[modeRef.current];
    const curPrimary: [number, number, number] = [...(dark ? initial.darkPrimary : initial.lightPrimary)];
    const curAccent: [number, number, number] = [...(dark ? initial.darkAccent : initial.lightAccent)];

    const resize = () => {
      const rect = canvas.getBoundingClientRect();
      width = Math.max(120, Math.round(rect.width || (compact ? 200 : 320)));
      height = Math.max(120, Math.round(rect.height || (compact ? 200 : 320)));
      const dpr = Math.min(2, window.devicePixelRatio || 1);
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    resize();

    const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(resize) : null;
    ro?.observe(canvas);

    const frame = (nowMs: number) => {
      if (document.hidden) {
        raf = 0;
        return;
      }
      const dt = Math.min(0.05, Math.max(0.001, (nowMs - lastMs) / 1000));
      lastMs = nowMs;
      elapsed += dt;

      const activeMode = modeRef.current;
      dark = isDarkSurface();
      const targetPal = MODE_PALETTES[activeMode];
      const tgtP = dark ? targetPal.darkPrimary : targetPal.lightPrimary;
      const tgtA = dark ? targetPal.darkAccent : targetPal.lightAccent;
      const colorLerp = 1 - Math.exp(-5 * dt);
      for (let c = 0; c < 3; c++) {
        curPrimary[c] = curPrimary[c]! + (tgtP[c]! - curPrimary[c]!) * colorLerp;
        curAccent[c] = curAccent[c]! + (tgtA[c]! - curAccent[c]!) * colorLerp;
      }

      const amp = activeMode === 'listening' ? audioLevel() : 0;
      stepParticles(particles, activeMode, elapsed, dt, amp);

      const spin = activeMode === 'working' ? 0.85 : activeMode === 'thinking' ? 0.65 : activeMode === 'transcribing' ? 1.1 : activeMode === 'paused' ? 0.08 : 0.28;
      rotY += dt * spin;
      rotX = 0.22 + 0.12 * Math.sin(elapsed * 0.45);

      ctx.clearRect(0, 0, width, height);
      const cx = width / 2;
      const cy = height / 2;
      const scale = Math.min(width, height) * (compact ? 0.34 : 0.32);

      // Soft ambient core glow behind the particle cloud
      const glowRadius = scale * (1.28 + amp * 0.35 + (activeMode === 'speaking' ? 0.15 * Math.sin(elapsed * 6) : 0));
      const glow = ctx.createRadialGradient(cx, cy, scale * 0.05, cx, cy, glowRadius);
      const pR = Math.round(curPrimary[0]);
      const pG = Math.round(curPrimary[1]);
      const pB = Math.round(curPrimary[2]);
      const aR = Math.round(curAccent[0]);
      const aG = Math.round(curAccent[1]);
      const aB = Math.round(curAccent[2]);
      glow.addColorStop(0, `rgba(${pR},${pG},${pB},${dark ? 0.24 : 0.18})`);
      glow.addColorStop(0.55, `rgba(${aR},${aG},${aB},${dark ? 0.08 : 0.06})`);
      glow.addColorStop(1, `rgba(${aR},${aG},${aB},0)`);
      ctx.fillStyle = glow;
      ctx.beginPath();
      ctx.arc(cx, cy, glowRadius, 0, Math.PI * 2);
      ctx.fill();

      const cosY = Math.cos(rotY);
      const sinY = Math.sin(rotY);
      const cosX = Math.cos(rotX);
      const sinX = Math.sin(rotX);
      const camera = 3.2;

      for (let i = 0; i < particles.length; i++) {
        const pt = particles[i]!;
        // Rotate around Y then X
        const x1 = pt.x * cosY - pt.z * sinY;
        const z1 = pt.x * sinY + pt.z * cosY;
        const y2 = pt.y * cosX - z1 * sinX;
        const z2 = pt.y * sinX + z1 * cosX;

        const perspective = camera / (camera - z2);
        const sx = cx + x1 * scale * perspective;
        const sy = cy + y2 * scale * perspective;
        const depth = Math.max(0.15, Math.min(1, (z2 + 1.4) / 2.6));
        const dotR = Math.max(0.9, pt.size * (compact ? 1.7 : 2.15) * perspective * (0.65 + depth * 0.45));

        const r = Math.round(curPrimary[0] + (curAccent[0] - curPrimary[0]) * pt.mix);
        const g = Math.round(curPrimary[1] + (curAccent[1] - curPrimary[1]) * pt.mix);
        const b = Math.round(curPrimary[2] + (curAccent[2] - curPrimary[2]) * pt.mix);
        const alpha = Math.min(0.96, (dark ? 0.25 : 0.3) + depth * (dark ? 0.72 : 0.66));

        ctx.fillStyle = `rgba(${r},${g},${b},${alpha.toFixed(3)})`;
        ctx.beginPath();
        ctx.arc(sx, sy, dotR, 0, Math.PI * 2);
        ctx.fill();
      }

      raf = requestAnimationFrame(frame);
    };

    const onVis = () => {
      if (document.hidden) {
        if (raf) { cancelAnimationFrame(raf); raf = 0; }
      } else if (!raf) {
        lastMs = performance.now();
        raf = requestAnimationFrame(frame);
      }
    };
    document.addEventListener('visibilitychange', onVis);
    if (!document.hidden) raf = requestAnimationFrame(frame);

    return () => {
      if (raf) cancelAnimationFrame(raf);
      document.removeEventListener('visibilitychange', onVis);
      ro?.disconnect();
    };
  }, [reduced, compact, colorModePref]);

  if (reduced) {
    return (
      <div
        className={`particle-stage reduced mode-${mode}${compact ? ' compact' : ''}`}
        data-pilot-mode={mode}
        aria-hidden="true"
      >
        <div className="particle-static-orb">
          <div className="particle-static-ring" />
          <div className="particle-static-core" />
        </div>
      </div>
    );
  }

  return (
    <div
      className={`particle-stage mode-${mode}${compact ? ' compact' : ''}`}
      data-pilot-mode={mode}
      aria-hidden="true"
    >
      <canvas ref={canvasRef} className="particle-canvas" />
    </div>
  );
}
