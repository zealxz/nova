import React, { useEffect, useRef } from 'react';

interface AmbientParticlesProps {
  theme: 'dark' | 'light';
  pulseTrigger: number;
}

interface Star {
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  size: number;
  accent: boolean;
}

export const AmbientParticles: React.FC<AmbientParticlesProps> = ({ theme, pulseTrigger }) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const pulseRef = useRef<{ radius: number; alpha: number }>({ radius: 0, alpha: 0 });
  const pointerRef = useRef<{ x: number; y: number }>({ x: 0.5, y: 0.5 });

  useEffect(() => {
    if (pulseTrigger > 0) {
      pulseRef.current = { radius: 12, alpha: 0.42 };
    }
  }, [pulseTrigger]);

  useEffect(() => {
    const prefersReduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (prefersReduced) return;

    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let rafId = 0;
    let width = window.innerWidth;
    let height = window.innerHeight;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);

    const resize = () => {
      width = window.innerWidth;
      height = window.innerHeight;
      canvas.width = Math.floor(width * dpr);
      canvas.height = Math.floor(height * dpr);
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    resize();

    const count = Math.min(48, Math.max(24, Math.floor((width * height) / 34000)));
    const stars: Star[] = Array.from({ length: count }, (_, i) => ({
      x: Math.random() * width,
      y: Math.random() * height,
      z: 0.25 + Math.random() * 0.85,
      vx: (Math.random() - 0.5) * 0.24,
      vy: (Math.random() - 0.5) * 0.24,
      size: 1.1 + Math.random() * 1.6,
      accent: i % 4 === 0,
    }));

    const onMove = (e: PointerEvent) => {
      pointerRef.current.x = e.clientX / Math.max(1, width);
      pointerRef.current.y = e.clientY / Math.max(1, height);
    };
    window.addEventListener('resize', resize);
    window.addEventListener('pointermove', onMove, { passive: true });

    const draw = () => {
      if (document.hidden) {
        rafId = requestAnimationFrame(draw);
        return;
      }
      ctx.clearRect(0, 0, width, height);

      const isDark = theme === 'dark';
      const px = (pointerRef.current.x - 0.5) * 26;
      const py = (pointerRef.current.y - 0.5) * 26;

      // Subtle atmospheric radial aura
      const grad = ctx.createRadialGradient(
        width * 0.5 + px * 2,
        height * 0.14 + py * 1.5,
        20,
        width * 0.5,
        height * 0.35,
        Math.max(width, height) * 0.72
      );
      if (isDark) {
        grad.addColorStop(0, 'rgba(45, 212, 191, 0.085)');
        grad.addColorStop(0.45, 'rgba(56, 189, 248, 0.035)');
        grad.addColorStop(1, 'rgba(7, 9, 14, 0)');
      } else {
        grad.addColorStop(0, 'rgba(13, 148, 136, 0.08)');
        grad.addColorStop(0.5, 'rgba(217, 119, 6, 0.03)');
        grad.addColorStop(1, 'rgba(247, 245, 240, 0)');
      }
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, width, height);

      // Memory recall shockwave ripple
      if (pulseRef.current.alpha > 0.004) {
        pulseRef.current.radius += 11;
        pulseRef.current.alpha *= 0.94;
        ctx.beginPath();
        ctx.arc(width * 0.55, height * 0.45, pulseRef.current.radius, 0, Math.PI * 2);
        ctx.strokeStyle = isDark
          ? `rgba(45, 212, 191, ${pulseRef.current.alpha.toFixed(3)})`
          : `rgba(13, 148, 136, ${pulseRef.current.alpha.toFixed(3)})`;
        ctx.lineWidth = 1.5;
        ctx.stroke();
      }

      // Update & draw 3D-layered constellation nodes
      const projected: Array<{ sx: number; sy: number; z: number; accent: boolean; size: number }> = [];
      for (const s of stars) {
        s.x += s.vx * s.z;
        s.y += s.vy * s.z;
        if (s.x < -30) s.x = width + 30;
        if (s.x > width + 30) s.x = -30;
        if (s.y < -30) s.y = height + 30;
        if (s.y > height + 30) s.y = -30;
        projected.push({
          sx: s.x + px * s.z,
          sy: s.y + py * s.z,
          z: s.z,
          accent: s.accent,
          size: s.size * s.z,
        });
      }

      const maxDist = 148;
      for (let i = 0; i < projected.length; i++) {
        const a = projected[i];
        for (let j = i + 1; j < projected.length; j++) {
          const b = projected[j];
          const dx = a.sx - b.sx;
          const dy = a.sy - b.sy;
          const d2 = dx * dx + dy * dy;
          if (d2 < maxDist * maxDist) {
            const dist = Math.sqrt(d2);
            const alpha = (1 - dist / maxDist) * (isDark ? 0.14 : 0.09);
            ctx.beginPath();
            ctx.moveTo(a.sx, a.sy);
            ctx.lineTo(b.sx, b.sy);
            ctx.strokeStyle =
              a.accent || b.accent
                ? isDark
                  ? `rgba(45, 212, 191, ${alpha.toFixed(3)})`
                  : `rgba(13, 148, 136, ${alpha.toFixed(3)})`
                : isDark
                  ? `rgba(148, 163, 184, ${(alpha * 0.75).toFixed(3)})`
                  : `rgba(71, 85, 105, ${(alpha * 0.7).toFixed(3)})`;
            ctx.lineWidth = 0.8;
            ctx.stroke();
          }
        }
      }

      for (const p of projected) {
        ctx.beginPath();
        ctx.arc(p.sx, p.sy, p.size, 0, Math.PI * 2);
        const alpha = (0.28 + p.z * 0.42) * (isDark ? 1 : 0.7);
        ctx.fillStyle = p.accent
          ? isDark
            ? `rgba(45, 212, 191, ${alpha.toFixed(2)})`
            : `rgba(13, 148, 136, ${alpha.toFixed(2)})`
          : isDark
            ? `rgba(203, 213, 225, ${(alpha * 0.6).toFixed(2)})`
            : `rgba(51, 65, 85, ${(alpha * 0.55).toFixed(2)})`;
        ctx.fill();
      }

      rafId = requestAnimationFrame(draw);
    };

    rafId = requestAnimationFrame(draw);
    return () => {
      cancelAnimationFrame(rafId);
      window.removeEventListener('resize', resize);
      window.removeEventListener('pointermove', onMove);
    };
  }, [theme]);

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      className="pointer-events-none fixed inset-0 z-0"
    />
  );
};
