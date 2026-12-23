/** The four ways of drawing a spectrum, all in one colour: the Accent. */
export const STYLES = ["spectrum", "ring", "wave", "aurora"] as const;
export type VisualizerStyle = (typeof STYLES)[number];

/** `bands` run from 0 to 1, low first; `time` is in seconds. */
export function draw(
  ctx: CanvasRenderingContext2D,
  style: VisualizerStyle,
  bands: number[],
  { width, height, color, time }: { width: number; height: number; color: string; time: number },
) {
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = ctx.strokeStyle = color;
  ctx.globalAlpha = 1;
  const n = bands.length;
  if (!n) return;

  if (style === "spectrum") {
    const step = width / n;
    // Bright at the tips, darker at the foot.
    const fade = ctx.createLinearGradient(0, 0, 0, height);
    fade.addColorStop(0, color);
    fade.addColorStop(1, `color-mix(in srgb, ${color} 35%, transparent)`);
    ctx.fillStyle = fade;
    bands.forEach((level, i) => {
      const h = Math.max(2, level * height * 0.8);
      ctx.fillRect(i * step + step * 0.15, height - h, step * 0.7, h);
    });
  } else if (style === "ring") {
    const radius = Math.min(width, height) * 0.22;
    ctx.lineWidth = Math.max(2, (radius * Math.PI) / n / 1.4);
    ctx.lineCap = "round";
    ctx.beginPath();
    // Mirrored, so the low end meets itself at the top.
    for (let i = 0; i < n * 2; i++) {
      const level = bands[i < n ? i : n * 2 - 1 - i];
      const angle = (i + 0.5) * (Math.PI / n) - Math.PI / 2;
      const to = radius * (1.02 + level);
      ctx.moveTo(width / 2 + Math.cos(angle) * radius, height / 2 + Math.sin(angle) * radius);
      ctx.lineTo(width / 2 + Math.cos(angle) * to, height / 2 + Math.sin(angle) * to);
    }
    ctx.stroke();
  } else if (style === "wave") {
    ctx.lineWidth = 3;
    for (const [alpha, scale] of [
      [1, 1],
      [0.35, -0.7],
    ]) {
      ctx.globalAlpha = alpha;
      ctx.beginPath();
      for (let x = 0; x <= width; x += 6) {
        const level = bands[Math.min(n - 1, Math.floor((x / width) * n))];
        const y = height / 2 + Math.sin((x / width) * Math.PI * 14 - time * 4) * level * height * 0.3 * scale;
        if (x === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
  } else {
    // Three curtains, one each for bass, middle and treble. No blur (ADR-0004).
    for (let c = 0; c < 3; c++) {
      const part = bands.slice((c * n) / 3, ((c + 1) * n) / 3);
      const level = part.reduce((sum, b) => sum + b, 0) / part.length;
      ctx.globalAlpha = 0.18 + level * 0.3;
      ctx.beginPath();
      ctx.moveTo(0, height);
      for (let i = 0; i <= 24; i++) {
        const x = (i / 24) * width;
        const sway = Math.sin(i * 0.45 + time * (0.6 + c * 0.3) + c * 2);
        ctx.lineTo(x, height * (0.75 - level * 0.45 - c * 0.06) + sway * height * 0.08 * (0.4 + level));
      }
      ctx.lineTo(width, height);
      ctx.fill();
    }
  }
  ctx.globalAlpha = 1;
}
