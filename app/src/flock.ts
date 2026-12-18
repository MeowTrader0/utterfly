// Small page-butterflies: each one is a page an agent finished, leaving the gutter in its own language.

import { FORE_D, HIND_D, BODY_D } from "./geometry";

const PAPER = "#FDF6EC", INK = "rgba(163,45,37,.5)", PLUM = "#3A0E1A", CORAL = "#FF7A6B";
type Fly = { x: number; y: number; vx: number; vy: number; born: number; size: number; phase: number; rate: number; seed: number; label: string; la: number };
/** Is this box (viewport px) over a wing, the body or an antenna? A label only shows where it is clear. */
export type Blocked = (x0: number, y0: number, x1: number, y1: number) => boolean;

export function flock(canvas: HTMLCanvasElement, blocked: Blocked, stack: string) {
  const ctx = canvas.getContext("2d")!;
  const fore = new Path2D(FORE_D), hind = new Path2D(HIND_D), body = new Path2D(BODY_D);
  const flies: Fly[] = [];
  let dpr = 1, W = 0, H = 0, running = false, prev = 0;

  function resize() {
    dpr = Math.min(devicePixelRatio || 1, 2); W = innerWidth; H = innerHeight;
    canvas.width = W * dpr; canvas.height = H * dpr;
  }

  // faint lines of type across a wing, so a small butterfly still reads as a page
  function wing(path: Path2D, y0: number, y1: number) {
    ctx.fillStyle = PAPER; ctx.fill(path);
    ctx.save(); ctx.clip(path); ctx.fillStyle = INK;
    for (let y = y0; y < y1; y += 115) ctx.fillRect(-900, y, 900, 46);
    ctx.restore();
  }

  function draw(f: Fly, t: number, dt: number) {
    const age = (t - f.born) / 1000;
    const grow = Math.min(1, age / 0.9), s = (f.size / 1700) * (0.35 + 0.65 * grow);
    const edge = Math.min(f.y / 50, (W - Math.abs(f.x - W / 2) * 2) / 160, 1);
    let alpha = Math.max(0, Math.min(grow * 1.6, edge, age > 13 ? 1 - (age - 13) / 2 : 1));
    if (alpha <= 0) return false;
    const flap = 0.22 + 0.78 * (0.5 + 0.5 * Math.cos(f.phase + age * f.rate));
    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.translate(f.x, f.y); ctx.rotate(Math.atan2(f.vx, -f.vy) * 0.6); ctx.scale(s, s);
    for (const side of [1, -1]) {
      ctx.save(); ctx.scale(side * flap, 1);
      wing(hind, -120, 640);
      ctx.strokeStyle = CORAL; ctx.lineWidth = 28; ctx.lineJoin = "round"; ctx.stroke(fore);
      wing(fore, -980, -20);
      ctx.restore();
    }
    ctx.fillStyle = PLUM; ctx.fill(body);
    ctx.restore();
    // a specimen label under the butterfly: its language and page, and for an older page how long ago
    if (f.label) {
      const [main, sub] = f.label.split("\n"), big = `500 13px ${stack}`, small = `italic 500 12px ${stack}`;
      ctx.font = big; let tw = ctx.measureText(main).width;
      if (sub) { ctx.font = small; tw = Math.max(tw, ctx.measureText(sub).width); }
      const y = f.y + f.size * 0.42 + 13, clear = !blocked(f.x - tw / 2 - 2, y - 11, f.x + tw / 2 + 2, y + (sub ? 18 : 3));
      f.la += ((clear ? 1 : 0) - f.la) * Math.min(1, dt * 7);
      if (f.la > 0.02) {
        ctx.globalAlpha = alpha * f.la; ctx.fillStyle = PLUM; ctx.textAlign = "center";
        ctx.font = big; ctx.fillText(main, f.x, y);
        if (sub) { ctx.font = small; ctx.fillText(sub, f.x, y + 15); }
        ctx.globalAlpha = 1;
      }
    }
    return true;
  }

  function tick(t: number) {
    const dt = Math.min(0.05, (t - (prev || t)) / 1000); prev = t;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0); ctx.clearRect(0, 0, W, H);
    for (let i = flies.length - 1; i >= 0; i--) {
      const f = flies[i], age = (t - f.born) / 1000;
      f.vx += Math.sin(age * 1.3 + f.seed) * 9 * dt;
      f.vy -= 4 * dt;
      f.x += f.vx * dt; f.y += f.vy * dt + Math.sin(age * 5 + f.seed) * 14 * dt;
      if (!draw(f, t, dt) || f.y < -60 || f.x < -60 || f.x > W + 60) flies.splice(i, 1);
    }
    if (flies.length) requestAnimationFrame(tick); else running = false;
  }

  /** Send one butterfly up from (x, y); dir -1 drifts left, 1 right. A startled one (the wings closing under it) leaves fast and wide. */
  function spawn(x: number, y: number, dir: number, label = "", startled = false) {
    // a slow flutter, and close speeds, so a later bird never overtakes an earlier one
    const speed = startled ? 70 + Math.random() * 50 : 24 + Math.random() * 6;
    flies.push({ x, y, vx: dir * speed * (startled ? 0.25 + Math.random() * 0.5 : 0.02 + Math.random() * 0.04), vy: -speed, born: performance.now(),
      size: 30 + Math.random() * 16, phase: Math.random() * 6, rate: 9 + Math.random() * 4, seed: Math.random() * 9, label, la: 0 });
    if (!running) { running = true; prev = 0; requestAnimationFrame(tick); }
  }

  resize();
  return { spawn, resize };
}
