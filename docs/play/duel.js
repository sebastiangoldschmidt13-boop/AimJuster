// SPDX-License-Identifier: MIT
// Live duel: two browsers, the same 15 targets at the same moment, each player's crosshair visible
// to the other. Messages go through a throwaway channel on AimJuster's server (Supabase Realtime
// broadcast): a name, crosshair positions and hit times. Nothing is stored, and only someone with
// the link knows the channel's name.
import * as C from "./core.js";

const URL_ = "wss://hshcssiwdpkprootjzzu.supabase.co/realtime/v1/websocket";
const KEY = "sb_publishable_hsUW9R8i2vL7MqTOn73z-w_K4QtkIq1"; // public by design, like the app's
export const TARGETS = 15;
/** Crosshair samples 50 ms apart, sent four at a time: 5 messages a second for each player. */
const EVERY = 50, PACK = 4, DELAY = 300;
const LETTERS = "23456789ABCDEFGHJKMNPQRSTVWXYZ";

export const newRoom = () => [...crypto.getRandomValues(new Uint8Array(12))].map(b => LETTERS[b % LETTERS.length]).join("");
export const validRoom = r => /^[0-9A-Z]{12}$/.test(r || "");

/** The same targets for both: each one starts from the last target, not from a player's view. */
export function duelTargets(seed, round, n = TARGETS) {
  const rng = new C.Rng(seed), out = [];
  let at = { yaw: 0, pitch: 0 };
  for (let i = 0; i < n; i++) out.push((at = C.spawn(rng, round, at)));
  return out;
}
/** Who won each target: the faster hit counted from when it appeared on your own screen. Both
 *  browsers hold the same two lists, so both get the same score. `first` settles exact ties. */
export function duelScore(mine, theirs, first) {
  let a = 0, b = 0;
  for (const k of new Set([...Object.keys(mine), ...Object.keys(theirs)])) {
    const m = mine[k] ?? Infinity, t = theirs[k] ?? Infinity;
    if (m < t || (m === t && first)) a++;
    else b++;
  }
  return [a, b];
}

/** The connection: pairs the first two players in a room and hands on their messages. */
export class Room {
  /** on: {peer(name, phone), full(), left(), msg(data), down()} */
  constructor(room, name, phone, on) {
    Object.assign(this, { room, name, phone, on, id: newRoom(), peer: null, seen: 0, ref: 0, closed: false, tries: 0 });
    this.connect();
    // A worker's timer keeps going while the page is in the background (you're pasting the link into a chat).
    this.beat = new Worker(URL.createObjectURL(new Blob(["setInterval(()=>postMessage(0),1000)"], { type: "text/javascript" })));
    this.beat.onmessage = () => this.tick();
  }
  connect() {
    const ws = (this.ws = new WebSocket(`${URL_}?apikey=${KEY}&vsn=1.0.0`));
    this.topic = "realtime:aj-duel-" + this.room;
    ws.onopen = () => this.raw(this.topic, "phx_join", { config: { broadcast: { self: false, ack: false }, presence: { key: "" }, private: false } });
    ws.onmessage = e => {
      let m;
      try { m = JSON.parse(e.data); } catch { return; }
      if (m.topic !== this.topic) return;
      if (m.event === "phx_reply" && m.payload?.status === "ok" && !this.joined) { this.joined = true; this.tries = 0; this.hello(); }
      else if (m.event === "phx_reply" && m.payload?.status === "error") ws.close();
      else if (m.event === "broadcast") this.got(m.payload?.payload);
    };
    ws.onclose = () => {
      this.joined = false;
      if (this.closed) return;
      if (++this.tries > 5) return this.on.down();
      setTimeout(() => !this.closed && this.connect(), 600 * this.tries);
    };
  }
  raw(topic, event, payload) {
    if (this.ws.readyState === 1) this.ws.send(JSON.stringify({ topic, event, payload, ref: String(++this.ref), join_ref: "1" }));
  }
  send(data) {
    if (this.joined) this.raw(this.topic, "broadcast", { type: "broadcast", event: "m", payload: { ...data, from: this.id } });
  }
  hello() {
    this.send({ hi: this.name, phone: this.phone, with: this.peer });
  }
  tick() {
    if (++this.beats % 25 === 0) this.raw("phoenix", "heartbeat", {});
    // Say hello until the other side has answered to us, then only as a sign of life.
    this.hello();
    if (this.peer && performance.now() - this.seen > 7000) {
      this.peer = null;
      this.on.left();
    }
  }
  beats = 0;
  got(d) {
    if (!d || typeof d.from !== "string" || d.from.length > 20 || d.from === this.id) return;
    if (!this.peer) {
      if (d.hi === undefined) return;
      // Two others are already playing each other here.
      if (d.with && d.with !== this.id) return this.on.full();
      this.peer = d.from;
      this.seen = performance.now();
      this.hello();
      this.on.peer(C.cleanName(String(d.hi)), !!d.phone);
      return;
    }
    if (d.from !== this.peer) return;
    this.seen = performance.now();
    if (d.hi === undefined) this.on.msg(d);
  }
  /** Decides who starts the round and wins exact ties: the same answer on both sides. */
  get first() {
    return this.id < this.peer;
  }
  close() {
    this.closed = true;
    this.beat.terminate();
    this.send({ bye: 1 });
    setTimeout(() => this.ws.close(), 150);
  }
}

const num = (v, max) => typeof v === "number" && Number.isFinite(v) && Math.abs(v) <= max;
/** The other player's hit times out of a message: {target: ms}, nothing else. */
export function readHits(h) {
  const out = {};
  if (h && typeof h === "object") for (const [k, t] of Object.entries(h)) if (/^\d{1,2}$/.test(k) && +k < TARGETS && num(t, 600000) && t >= 0) out[k] = t;
  return out;
}

/** Your crosshair, collected into packs; the other player's, played back smoothly a moment later. */
export class Crosshairs {
  pack = [];
  last = 0;
  path = [];
  /** Returns a pack to send when one is full. */
  add(now, view) {
    if (now - this.last < EVERY) return null;
    this.last = now;
    this.pack.push(+view.yaw.toFixed(2), +view.pitch.toFixed(2));
    return this.pack.length >= PACK * 2 ? this.pack.splice(0) : null;
  }
  got(now, p) {
    if (!Array.isArray(p) || p.length !== PACK * 2 || !p.every(v => num(v, 1e6))) return;
    for (let i = 0; i < PACK; i++) this.path.push([now + DELAY + (i - PACK + 1) * EVERY, p[i * 2], p[i * 2 + 1]]);
    this.path.sort((a, b) => a[0] - b[0]);
    if (this.path.length > 60) this.path.splice(0, 20);
  }
  at(now) {
    return this.path.length ? C.pathAt(this.path, now) : null;
  }
}
