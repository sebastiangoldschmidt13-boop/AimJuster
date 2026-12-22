// SPDX-License-Identifier: MIT
// The browser flick test's maths, the same as the app's (src/core: rng, training, challenge,
// ghost, aimdna), so one challenge link plays the same targets with the same score in both.
// Checked against the app by test.mjs with vectors written by the app's own tests.

const M = (1n << 64n) - 1n;
const rotl = (x, k) => ((x << BigInt(k)) | (x >> BigInt(64 - k))) & M;

/** xoshiro256** seeded by splitmix64 (src/core/rng.rs). */
export class Rng {
  constructor(seed) {
    let z = (BigInt(seed) + 0x9e3779b97f4a7c15n) & M;
    const next = () => {
      z = (z + 0x9e3779b97f4a7c15n) & M;
      let x = z;
      x = ((x ^ (x >> 30n)) * 0xbf58476d1ce4e5b9n) & M;
      x = ((x ^ (x >> 27n)) * 0x94d049bb133111ebn) & M;
      return x ^ (x >> 31n);
    };
    this.s = [next(), next(), next(), next()];
  }
  u64() {
    const s = this.s;
    const r = (rotl((s[1] * 5n) & M, 7) * 9n) & M;
    const t = (s[1] << 17n) & M;
    s[2] ^= s[0];
    s[3] ^= s[1];
    s[1] ^= s[2];
    s[0] ^= s[3];
    s[2] ^= t;
    s[3] = rotl(s[3], 45);
    return r;
  }
  f64() {
    return Number(this.u64() >> 11n) * (1 / 2 ** 53);
  }
  range(lo, hi) {
    return lo + (hi - lo) * this.f64();
  }
}

const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
export { clamp };

/** Where the next target appears from the current view (degrees), like Arena::spawn. */
export function spawn(rng, round, view) {
  const a = rng.range(round.min, Math.max(round.max, round.min + 0.5));
  const phi = rng.range(0, Math.PI * 2);
  const dx = Math.cos(phi);
  const dy = Math.sin(phi) * clamp(round.vertical, 0.05, 1);
  const len = Math.max(Math.hypot(dx, dy), 1e-6);
  rng.f64(); // the app draws the sway direction here (moving targets only)
  return { yaw: view.yaw + (a * dx) / len, pitch: clamp(view.pitch + (a * dy) / len, -55, 55) };
}

const rad = Math.PI / 180;
export const dir = (yaw, pitch) => [Math.sin(yaw * rad) * Math.cos(pitch * rad), Math.sin(pitch * rad), Math.cos(yaw * rad) * Math.cos(pitch * rad)];
export function angleBetween(a, b) {
  const d = dir(a.yaw, a.pitch), e = dir(b.yaw, b.pitch);
  return Math.acos(clamp(d[0] * e[0] + d[1] * e[1] + d[2] * e[2], -1, 1)) / rad;
}

/** How far a first click landed along the flick, in degrees (+ = past the target). */
export function along(view, target, start) {
  const v = [target.yaw - start.yaw, target.pitch - start.pitch];
  const c = [view.yaw - start.yaw, view.pitch - start.pitch];
  const vl = Math.max(Math.hypot(v[0], v[1]), 1e-6);
  return (c[0] * v[0] + c[1] * v[1]) / vl - vl;
}

export const parTime = r => 0.25 + 0.12 * Math.log2((r.min + r.max) / 2 / Math.max(r.radius * 2, 0.1) + 1);

/** 100 = par for the targets' size and distance (src/core/training.rs score). */
export function score(round, res) {
  if (!res.hits || !(res.time > 0)) return 0;
  const speed = clamp(parTime(round) / res.time, 0, 3);
  const acc = clamp(res.firstHit, 0, 1);
  return clamp((100 * speed ** 0.8 * (0.4 + 0.6 * acc)) / (0.4 + 0.6 * 0.85), 0, 250);
}
export const stars = s => (s >= 105 ? 3 : s >= 85 ? 2 : s >= 55 ? 1 : 0);

// ---------------------------------------------------------------- challenge codes (AJ1-…)

const ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
export function fnv(s) {
  let h = 0x811c9dc5;
  for (const b of new TextEncoder().encode(s)) h = Math.imul(h ^ b, 0x01000193) >>> 0;
  return h;
}
function b32enc(d) {
  let out = "", buf = 0, bits = 0;
  for (const b of d) {
    buf = ((buf << 8) | b) & 0xffff;
    bits += 8;
    while (bits >= 5) {
      bits -= 5;
      out += ALPHABET[(buf >> bits) & 31];
    }
  }
  if (bits > 0) out += ALPHABET[(buf << (5 - bits)) & 31];
  return out;
}
function b32dec(s) {
  const out = [];
  let buf = 0, bits = 0;
  for (let c of s.toUpperCase()) {
    c = c === "O" ? "0" : c === "I" || c === "L" ? "1" : c;
    const v = ALPHABET.indexOf(c);
    if (v < 0) return null;
    buf = ((buf << 5) | v) & 0xffff;
    bits += 5;
    if (bits >= 8) {
      bits -= 8;
      out.push((buf >> bits) & 255);
    }
  }
  return out;
}
export const cleanName = n => (n || "").replace(/[^A-Za-z0-9_-]/g, "").slice(0, 16) || "Player";
const check = d => d.reduce((a, b) => (a * 31 + b) & 255, 0);

export function encode({ id, seed, score, name }) {
  const n = cleanName(name), f = fnv(id), s = Math.round(clamp(score, 0, 6553.5) * 10);
  const d = [1, f >>> 24, (f >>> 16) & 255, (f >>> 8) & 255, f & 255, seed >>> 24, (seed >>> 16) & 255, (seed >>> 8) & 255, seed & 255, s >> 8, s & 255, n.length, ...new TextEncoder().encode(n)];
  d.push(check(d));
  return "AJ1-" + b32enc(d).match(/.{1,5}/g).join("-");
}
/** Read a code: {fp, seed, score, name} or {error}. */
export function decode(code) {
  const t = (code || "").trim();
  if (!/^aj1-/i.test(t)) return { error: "That isn't an AimJuster challenge." };
  const d = b32dec(t.slice(4).replace(/[\s-]/g, ""));
  if (!d || d.length < 13 || d[0] !== 1) return { error: "This challenge link is damaged." };
  const n = d[11];
  if (n > 16 || d.length < 13 + n) return { error: "This challenge link is cut off: copy all of it." };
  if (check(d.slice(0, 12 + n)) !== d[12 + n]) return { error: "This challenge link has a typo: copy it again." };
  const u32 = i => ((d[i] << 24) | (d[i + 1] << 16) | (d[i + 2] << 8) | d[i + 3]) >>> 0;
  return { fp: u32(1), seed: u32(5), score: ((d[9] << 8) | d[10]) / 10, name: cleanName(String.fromCharCode(...d.slice(12, 12 + n))) };
}

// ---------------------------------------------------------------- ghosts in a link

/** A sample every 60 ms, offsets from the target, one byte each (src/core/ghost.rs packs the same). */
export const STEP = 0.06;
const MAX_SAMPLES = 40;
// Up to 110 degrees: steps of a hundredth of a degree on the target, about one degree far out.
const toByte = v => (Math.sign(v) * Math.min(127, Math.round(127 * Math.sqrt(Math.abs(v) / 110)))) & 255;
const fromByte = b => { const q = (((b & 255) << 24) >> 24) / 127; return 110 * q * Math.abs(q); };

/** targets: per target {time, path: [[seconds, yaw offset, pitch offset], …]} → text for a link. */
export function packGhost(targets) {
  const d = [1];
  for (const t of targets.slice(0, 60)) {
    const n = clamp(Math.ceil(t.time / STEP), 1, MAX_SAMPLES);
    d.push(n, clamp(Math.round(t.time / 0.02), 1, 255));
    for (let i = 0; i < n; i++) {
      const [x, y] = pathAt(t.path, i * STEP);
      d.push(toByte(x), toByte(y));
    }
  }
  return btoa(String.fromCharCode(...d)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}
export function unpackGhost(text) {
  if (!text || text.length > 9000 || !/^[A-Za-z0-9_-]+$/.test(text)) return null;
  let d;
  try {
    d = [...atob(text.replace(/-/g, "+").replace(/_/g, "/"))].map(c => c.charCodeAt(0));
  } catch {
    return null;
  }
  if (d[0] !== 1) return null;
  const out = [];
  for (let p = 1; p + 1 < d.length; ) {
    const n = d[p], time = d[p + 1] * 0.02;
    p += 2;
    if (n < 1 || n > MAX_SAMPLES || p + n * 2 > d.length || out.length >= 60) return null;
    const path = [];
    for (let i = 0; i < n; i++, p += 2) path.push([i * STEP, fromByte(d[p]), fromByte(d[p + 1])]);
    out.push({ time, path });
  }
  return out.length ? out : null;
}
/** The path's offset at a time (between samples; its ends beyond them). */
export function pathAt(path, t) {
  if (!path.length) return [0, 0];
  if (t <= path[0][0]) return [path[0][1], path[0][2]];
  for (let i = 1; i < path.length; i++) {
    if (t <= path[i][0]) {
      const a = path[i - 1], b = path[i], f = (t - a[0]) / Math.max(b[0] - a[0], 1e-4);
      return [a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f];
    }
  }
  const l = path[path.length - 1];
  return [l[1], l[2]];
}
/** The ghost's crosshair for a target: offset from it, and whether it already hit (then on it). */
export function ghostAt(target, t) {
  if (t >= target.time) return { x: 0, y: 0, done: true };
  const last = target.path[target.path.length - 1];
  if (t > last[0]) {
    // From the last sample to the hit: glide onto the target.
    const f = (t - last[0]) / Math.max(target.time - last[0], 1e-4);
    return { x: last[1] * (1 - f), y: last[2] * (1 - f), done: false };
  }
  const [x, y] = pathAt(target.path, t);
  return { x, y, done: false };
}

// ---------------------------------------------------------------- a first look at your Aim DNA

export const TRAITS = ["Flicking", "Tracking", "Precision", "Speed", "Consistency", "Control"];
/** Four of the app's six traits from one round; tracking and consistency need the app (null). */
export function dna(round, res) {
  const pct = x => clamp(x, 0, 100);
  const traits = [pct(res.score / 1.5), null, pct(res.firstHit * 100), pct((1 - (res.time - 0.25) / 0.75) * 100), null, pct(100 - (res.over + res.under) * 100)];
  const seen = traits.map((v, i) => [v, i]).filter(x => x[0] !== null);
  const max = seen.reduce((a, b) => (b[0] > a[0] ? b : a)), min = seen.reduce((a, b) => (b[0] < a[0] ? b : a));
  const names = {
    0: ["The Flicker", "Fast, decisive first flicks: you commit and you land."],
    2: ["The Sniper", "Small targets, first click, no second chances needed."],
    3: ["The Speedster", "Target to target before most players react."],
    5: ["The Surgeon", "Barely any overshoot or undershoot: clean, controlled stops."],
  };
  const [archetype, tagline] = max[0] - min[0] < 12 ? ["The All-rounder", "No weak spot in your flicks: all at one level."] : names[max[1]];
  return { traits, archetype, tagline };
}

// ---------------------------------------------------------------- sensitivity finder (src/core/sensfind.rs)

export const FIND_LEVELS = 5, FIND_EACH = 12;
/** Multipliers around your sensitivity, from about 30% slower to 40% faster. */
export const findLevels = (n = FIND_LEVELS, step = 1.19) => Array.from({ length: n }, (_, i) => Math.round(step ** (i - (n - 1) / 2) * 1000) / 1000);
/** Which level each target uses: blocks with every level once, each block shuffled. */
export function findSchedule(levels, each, seed) {
  const rng = new Rng(seed), out = [];
  for (let b = 0; b < each; b++) {
    const block = Array.from({ length: levels }, (_, i) => i);
    for (let i = levels - 1; i > 0; i--) {
      const j = Math.min(Math.trunc(rng.range(0, i + 1)), i);
      [block[i], block[j]] = [block[j], block[i]];
    }
    out.push(...block);
  }
  return out;
}
const median = v => (v.length ? [...v].sort((a, b) => a - b)[v.length >> 1] : NaN);
function levelStats(groups, ks) {
  const raw = groups.map(g => [median(g.map(m => m.error)), g.reduce((a, m) => a + m.time, 0) / g.length, g.filter(m => m.hit).length / g.length]);
  const e0 = Math.max(raw.reduce((a, r) => a + r[0], 0) / raw.length, 1e-9), t0 = Math.max(raw.reduce((a, r) => a + r[1], 0) / raw.length, 1e-9);
  return raw.map((r, i) => ({ k: ks[i], n: groups[i].length, error: r[0], time: r[1], hitRate: r[2], score: r[0] / e0 + (0.5 * r[1]) / t0 + 0.5 * (1 - r[2]) }));
}
/** The lowest point of a parabola through (log k, score), or the best level if it has none inside. */
function bestLevel(levels) {
  const pts = levels.map(l => [Math.log(l.k), l.score]), fallback = levels.reduce((a, b) => (b.score < a.score ? b : a)).k;
  const S = [0, 0, 0, 0, 0], R = [0, 0, 0];
  for (const [x, y] of pts) { for (let i = 0; i < 5; i++) S[i] += x ** i; for (let i = 0; i < 3; i++) R[i] += y * x ** i; }
  const m = [0, 1, 2].map(i => [S[i], S[i + 1], S[i + 2]]);
  const det = a => a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0]) + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
  const d = det(m);
  if (Math.abs(d) < 1e-12) return fallback;
  const col = i => det(m.map((r, row) => r.map((v, c) => (c === i ? R[row] : v)))) / d;
  const b = col(1), c = col(2);
  if (c <= 1e-9) return fallback;
  const x = -b / (2 * c);
  return x < pts[0][0] || x > pts.at(-1)[0] ? fallback : Math.round(Math.exp(x) * 1000) / 1000;
}
/** trials: [{level, error (first click's distance from the target / flick distance), time, hit}]. */
export function findBest(ks, trials, seed) {
  const groups = ks.map((_, i) => trials.filter(t => t.level === i));
  if (groups.some(g => g.length < 3)) return null;
  const levels = levelStats(groups, ks), best = bestLevel(levels);
  const target = ks.reduce((a, k, i) => (Math.abs(Math.log(k) - Math.log(best)) < Math.abs(Math.log(ks[a]) - Math.log(best)) ? i : a), 0);
  const rng = new Rng(seed);
  let agree = 0;
  for (let r = 0; r < 150; r++) {
    const l = levelStats(groups.map(g => g.map(() => g[Math.min(Math.trunc(rng.range(0, g.length)), g.length - 1)])), ks);
    const win = l.reduce((a, s, i) => (s.score < l[a].score ? i : a), 0);
    if (win === target || (Math.abs(win - target) === 1 && Math.abs(Math.log(ks[win] / ks[target])) < 0.2)) agree++;
  }
  return { levels, best, confidence: agree / 150 };
}

// ---------------------------------------------------------------- rematches and creator links

/** "2-1" in a link: wins of whoever sent it, then yours. */
export function readTally(t) {
  const m = /^(\d{1,2})-(\d{1,2})$/.exec(t || "");
  return m ? [+m[1], +m[2]] : [0, 0];
}
const SITES = { twitch: ["Twitch", "https://www.twitch.tv/"], youtube: ["YouTube", "https://www.youtube.com/@"], tiktok: ["TikTok", "https://www.tiktok.com/@"], kick: ["Kick", "https://kick.com/"] };
export const CHANNELS = Object.keys(SITES);
/** "twitch:name" → {site, name, url}; only these sites, only plain names (never a free address). */
export function readChannel(t) {
  const m = /^([a-z]+):([A-Za-z0-9_.-]{2,30})$/.exec(t || "");
  return m && Object.hasOwn(SITES, m[1]) ? { id: m[1], site: SITES[m[1]][0], name: m[2], url: SITES[m[1]][1] + m[2] } : null;
}
/** What someone typed or pasted as their channel, for a link. */
export const cleanChannel = (id, text) => {
  const name = (text || "").trim().replace(/^https?:\/\/[^/]+\//i, "").replace(/^@/, "").replace(/[/?#].*$/, "");
  return readChannel(`${id}:${name}`) ? `${id}:${name}` : "";
};
