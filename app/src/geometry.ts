// The butterfly of the approved logo (brand/final): page-wings, crease, ribbon body, antennae. Logo units, body on
// x = 0. The hero opens the wings a little wider than the logo's pose so the two pages read as a spread.

export type Pt = [number, number];
export type Span = [number, number];

export const FORE_D = "M-12,-140 C-60,-440 -310,-810 -590,-955 C-625,-972 -650,-960 -660,-925 C-740,-660 -760,-400 -680,-220 C-600,-100 -400,-50 -12,-30 Z";
export const HIND_D = "M-12,-60 C-200,-100 -380,-40 -480,80 C-600,220 -620,440 -500,540 C-380,630 -220,550 -130,410 C-60,300 -15,160 -12,80 Z";
export const BODY_D = "M-32,-238 A32,32 0 0 1 32,-238 L32,460 L0,395 L-32,460 Z";
export const ANTENNA = { from: [12, -257] as Pt, ctrl: [30, -570] as Pt, tip: [190, -680] as Pt, knob: 21 };

export type Wing = { fore: boolean; poly: Pt[]; crease: [Pt, Pt]; shade: Pt; centre: Pt; r: number };

function cubic(a: Pt, b: Pt, c: Pt, d: Pt, t: number): Pt {
  const u = 1 - t;
  return [u * u * u * a[0] + 3 * u * u * t * b[0] + 3 * u * t * t * c[0] + t * t * t * d[0],
          u * u * u * a[1] + 3 * u * u * t * b[1] + 3 * u * t * t * c[1] + t * t * t * d[1]];
}

// M and C only, which is all the wing outlines use
export function sample(d: string, steps = 32): Pt[] {
  const out: Pt[] = []; let cur: Pt = [0, 0];
  for (const [, cmd, args] of d.matchAll(/([MCZ])([^MCZ]*)/g)) {
    const v = args.trim() ? args.trim().split(/[\s,]+/).map(Number) : [];
    if (cmd === "M") { cur = [v[0], v[1]]; out.push(cur); }
    if (cmd === "C") for (let i = 0; i + 5 < v.length; i += 6) {
      const b: Pt = [v[i], v[i + 1]], c: Pt = [v[i + 2], v[i + 3]], e: Pt = [v[i + 4], v[i + 5]];
      for (let k = 1; k <= steps; k++) out.push(cubic(cur, b, c, e, k / steps));
      cur = e;
    }
  }
  return out;
}

export function rot(p: Pt, deg: number, o: Pt): Pt {
  const r = (deg * Math.PI) / 180, c = Math.cos(r), s = Math.sin(r), x = p[0] - o[0], y = p[1] - o[1];
  return [o[0] + x * c - y * s, o[1] + x * s + y * c];
}

/** One side's two wings, opened beyond the logo's pose: forewing tip outward and down, hindwing outward and up.
 *  side -1 is the left (as drawn in the logo), 1 the mirrored right. */
export function wings(side: -1 | 1, open: { fore: number; hind: number }): Wing[] {
  const defs = [
    { fore: true, d: FORE_D, pivot: [0, -90] as Pt, crease: [[0, -90], [-860, -500]] as [Pt, Pt], shade: [-300, 0] as Pt, r: 1077, deg: -open.fore },
    { fore: false, d: HIND_D, pivot: [0, 10] as Pt, crease: [[0, 10], [-460, 660]] as [Pt, Pt], shade: [-60, 400] as Pt, r: 729, deg: open.hind },
  ];
  const m = (p: Pt): Pt => (side === 1 ? [-p[0], p[1]] : p);
  return defs.map(w => {
    const t = (p: Pt) => m(rot(p, w.deg, w.pivot));
    return { fore: w.fore, poly: sample(w.d).map(t), crease: [t(w.crease[0]), t(w.crease[1])], shade: t(w.shade), centre: m(w.pivot), r: w.r };
  });
}

export function bbox(pts: Pt[]) {
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const [x, y] of pts) { x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x); y1 = Math.max(y1, y); }
  return { x0, y0, x1, y1, w: x1 - x0, h: y1 - y0 };
}

export const pathOf = (pts: Pt[]) => "M" + pts.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join("L") + "Z";

/** A big quad covering the side of line a-b that holds `toward`: the clip for the crease's shaded half. */
export function halfPlane(a: Pt, b: Pt, toward: Pt, K = 1e4): Pt[] {
  const L = Math.hypot(b[0] - a[0], b[1] - a[1]), ux = (b[0] - a[0]) / L, uy = (b[1] - a[1]) / L;
  let nx = -uy, ny = ux;
  if ((toward[0] - a[0]) * nx + (toward[1] - a[1]) * ny < 0) { nx = -nx; ny = -ny; }
  const p0: Pt = [a[0] - ux * K, a[1] - uy * K], p1: Pt = [a[0] + ux * K, a[1] + uy * K];
  return [p0, p1, [p1[0] + nx * K, p1[1] + ny * K], [p0[0] + nx * K, p0[1] + ny * K]];
}

/** Inside spans of a polygon along the horizontal line y. */
export function scan(poly: Pt[], y: number): Span[] {
  const xs: number[] = [];
  for (let i = 0; i < poly.length; i++) {
    const [ax, ay] = poly[i], [bx, by] = poly[(i + 1) % poly.length];
    if ((ay <= y && by > y) || (by <= y && ay > y)) xs.push(ax + ((y - ay) / (by - ay)) * (bx - ax));
  }
  xs.sort((a, b) => a - b);
  const out: Span[] = [];
  for (let i = 0; i + 1 < xs.length; i += 2) out.push([xs[i], xs[i + 1]]);
  return out;
}

export function intersect(a: Span[], b: Span[]): Span[] {
  const out: Span[] = [];
  for (const [a0, a1] of a) for (const [b0, b1] of b) { const lo = Math.max(a0, b0), hi = Math.min(a1, b1); if (hi > lo) out.push([lo, hi]); }
  return out;
}

export function subtract(a: Span[], b: Span[]): Span[] {
  let cur = a;
  for (const [b0, b1] of b) {
    const next: Span[] = [];
    for (const [a0, a1] of cur) {
      if (b1 <= a0 || b0 >= a1) { next.push([a0, a1]); continue; }
      if (b0 > a0) next.push([a0, b0]);
      if (b1 < a1) next.push([b1, a1]);
    }
    cur = next;
  }
  return cur;
}
