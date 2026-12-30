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
 * Zero-dependency Canvas 2D Fresnel-rim-lit 3D humanoid bust particle visualizer (IR-7, LR-30, NF-11).
 * Automatically pauses when document.hidden is true and falls back to a calm indicator under reduced motion.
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

    const particles = createParticles(compact ? 850 : 1850);
    let raf = 0;
    let lastMs = performance.now();
    let elapsed = 0;
    let width = 320;
    let height = 320;

    // Smoothly interpolated RGB color state
    let dark = isDarkSurface();
    const initial = MODE_PALETTES[modeRef.current];
    const curPrimary: [number, number, number] = [...(dark ? initial.darkPrimary : initial.lightPrimary)];
    const curAccent: [number, number, number] = [...(dark ? initial.darkAccent : initial.lightAccent)];

    const resize = () => {
      const rect = canvas.getBoundingClientRect();
      width = Math.max(120, Math.round(rect.width || (compact ? 200 : 340)));
      height = Math.max(120, Math.round(rect.height || (compact ? 200 : 340)));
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

      // Subtle sculptural head/bust gaze sway instead of spinning a sphere 360°
      const yawAmp = activeMode === 'thinking' ? 0.24 : activeMode === 'working' ? 0.16 : activeMode === 'paused' || activeMode === 'halted' ? 0.05 : 0.14;
      const yawSpeed = activeMode === 'working' ? 0.9 : activeMode === 'thinking' ? 0.7 : 0.42;
      const rotY = Math.sin(elapsed * yawSpeed) * yawAmp;
      const rotX = 0.04 + Math.sin(elapsed * 0.35) * 0.04;

      ctx.clearRect(0, 0, width, height);
      const cx = width / 2;
      const cy = height * 0.54;
      const scale = Math.min(width, height) * (compact ? 0.4 : 0.42);

      // Subtle atmospheric aura behind the silhouette
      const glowRadius = scale * (1.2 + amp * 0.3 + (activeMode === 'speaking' ? 0.1 * Math.sin(elapsed * 6) : 0));
      const glow = ctx.createRadialGradient(cx, cy - scale * 0.18, scale * 0.08, cx, cy - scale * 0.1, glowRadius);
      const pR = Math.round(curPrimary[0]);
      const pG = Math.round(curPrimary[1]);
      const pB = Math.round(curPrimary[2]);
      const aR = Math.round(curAccent[0]);
      const aG = Math.round(curAccent[1]);
      const aB = Math.round(curAccent[2]);
      glow.addColorStop(0, `rgba(${pR},${pG},${pB},${dark ? 0.12 : 0.1})`);
      glow.addColorStop(0.55, `rgba(${aR},${aG},${aB},${dark ? 0.04 : 0.035})`);
      glow.addColorStop(1, `rgba(${aR},${aG},${aB},0)`);
      ctx.fillStyle = glow;
      ctx.beginPath();
      ctx.arc(cx, cy - scale * 0.1, glowRadius, 0, Math.PI * 2);
      ctx.fill();

      const cosY = Math.cos(rotY);
      const sinY = Math.sin(rotY);
      const cosX = Math.cos(rotX);
      const sinX = Math.sin(rotX);
      const camera = 3.6;

      // In idle/dark mode keep the iconic luminous silver-white Fresnel rim blended gently with mode hue
      const rimWhite = dark ? (activeMode === 'idle' ? 0.72 : 0.46) : 0;

      for (let i = 0; i < particles.length; i++) {
        const pt = particles[i]!;
        // Rotate position
        const x1 = pt.x * cosY - pt.z * sinY;
        const z1 = pt.x * sinY + pt.z * cosY;
        const y2 = pt.y * cosX - z1 * sinX;
        const z2 = pt.y * sinX + z1 * cosX;

        // Rotate surface normal for true 3D Fresnel rim lighting
        const nz1 = pt.nx * sinY + pt.nz * cosY;
        const nz2 = pt.ny * sinX + nz1 * cosX;
        // Grazing angle -> bright silhouette rim; camera-facing interior -> dark sculptural core
        const ndotv = Math.min(1, Math.abs(nz2));
        const fresnel = Math.pow(1 - ndotv, 2.05);
        // Slightly attenuate back-facing interior dots so front silhouette reads crisply
        const backAtten = nz2 < 0 ? 0.58 : 1.0;

        const perspective = camera / (camera - z2);
        const sx = cx + x1 * scale * perspective;
        const sy = cy + y2 * scale * perspective;
        const dotR = Math.max(0.65, pt.size * (compact ? 1.05 : 1.28) * perspective * (0.62 + fresnel * 0.62));

        // Base mode color blended with crisp white/rim highlight on dark surfaces
        const baseR = curPrimary[0] + (curAccent[0] - curPrimary[0]) * pt.mix;
        const baseG = curPrimary[1] + (curAccent[1] - curPrimary[1]) * pt.mix;
        const baseB = curPrimary[2] + (curAccent[2] - curPrimary[2]) * pt.mix;
        const lift = rimWhite * (0.35 + fresnel * 0.65);
        const r = Math.round(baseR + (255 - baseR) * lift);
        const g = Math.round(baseG + (255 - baseG) * lift);
        const b = Math.round(baseB + (255 - baseB) * lift);

        const dimMode = activeMode === 'paused' ? 0.55 : activeMode === 'halted' ? 0.72 : 1.0;
        const rimAlpha = (dark ? 0.085 : 0.12) + fresnel * (dark ? 0.88 : 0.84);
        const alpha = Math.min(0.98, rimAlpha * pt.fade * backAtten * dimMode);
        if (alpha < 0.015) continue;

        ctx.fillStyle = `rgba(${r},${g},${b},${alpha.toFixed(3)})`;
        // Crisp 1-2px stippled dots matching the fine sculptural point-cloud aesthetic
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
