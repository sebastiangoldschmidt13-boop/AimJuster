// SPDX-License-Identifier: MIT
// The browser flick test: the room, the round, the result card and the challenge link.
import * as C from "./core.js";
import * as D from "./duel.js";

const $ = id => document.getElementById(id);
const REL = "https://github.com/sebastiangoldschmidt13-boop/AimJuster/releases/latest";
const phone = matchMedia("(pointer: coarse)").matches && !matchMedia("(any-pointer: fine)").matches;
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
document.body.classList.toggle("phone", phone);

// Degrees per mouse count at sensitivity 1 (the app's src/core/games.rs) and a usual sensitivity.
const GAMES = [["VALORANT", 0.07, 0.35], ["Counter-Strike 2", 0.022, 1.2], ["Apex Legends", 0.022, 1.5], ["Overwatch 2", 0.0066, 5], ["Any Source game (TF2, CS:S)", 0.022, 2]];
const DEFAULT_ROUND = "skill-flick-2";

const store = {
  get: (k, d) => { try { return JSON.parse(localStorage.getItem("aj-" + k)) ?? d; } catch { return d; } },
  set: (k, v) => { try { localStorage.setItem("aj-" + k, JSON.stringify(v)); } catch { /* private mode */ } },
};

if (phone) $("lead").textContent = "20 targets. Get your Aim DNA card and a link that lets a friend race your ghost.";
let rounds = {}, round, seed, rival = null, ghost = null, ghostPhone = false;
let view = { yaw: 0, pitch: 0 }, state = "intro", g = null, result = null;
let tally = [0, 0], challenge = ""; // rematches: the other player's wins, then yours; the code played
let find = null; // the sensitivity finder's round
let duel = null; // a live duel

// ---------------------------------------------------------------- the link that opened this page

const q = new URLSearchParams(location.search);
async function open() {
  rounds = await (await fetch("rounds.json")).json();
  round = rounds[DEFAULT_ROUND];
  if (q.get("duel")) return openDuel();
  if (q.get("find") === "1" && !phone) return openFind();
  const code = q.get("c");
  if (code) {
    const c = C.decode(code);
    const id = c.error ? null : Object.keys(rounds).find(k => C.fnv(k) === c.fp);
    if (c.error) problem(c.error + " You can still play a new round.");
    else if (!id) {
      problem("");
      const a = Object.assign(document.createElement("a"), { href: "aimjuster://play/" + encodeURIComponent(code), textContent: "Open it in AimJuster" });
      const b = Object.assign(document.createElement("a"), { href: REL, textContent: "get the free app" });
      $("problem").append(c.name + "'s challenge uses a moving or tracking round that only the app can play. ", a, " or ", b, ". You can still play a flick round here.");
    } else {
      round = rounds[id];
      rival = c;
      ghost = C.unpackGhost(q.get("g"));
      ghostPhone = q.get("p") === "1";
      challenge = code;
      tally = C.readTally(q.get("r"));
      if (tally[0] + tally[1]) tallyLine($("channel"), rival.name, tally);
      const ch = C.readChannel(q.get("t"));
      if (ch) {
        const a = Object.assign(document.createElement("a"), { href: ch.url, target: "_blank", rel: "noopener nofollow", textContent: `${ch.name} on ${ch.site}` });
        if (!$("channel").hidden) $("channel").append(" · ");
        $("channel").append(a);
        $("channel").hidden = false;
      }
      if (ghost && ghost.length !== round.targets) ghost = null;
      $("headline").textContent = `Beat ${c.name}'s ${Math.round(c.score)}`;
      $("lead").textContent = `Same ${round.targets} targets${phone ? "" : ", at your own game sensitivity"}.` + (ghost ? ` The faint crosshair is ${c.name}'s ghost: get there first.` : "") + (ghostPhone && !phone ? ` (${c.name} played on a phone.)` : "");
      $("start").textContent = "Accept the challenge";
      $("applink").href = "aimjuster://play/" + code + (ghost ? "?g=" + q.get("g") : "") + (tally[0] + tally[1] ? `${ghost ? "&" : "?"}r=${tally.join("-")}` : "");
      $("inapp").hidden = false;
      if (ghost && q.get("clip") === "1") {
        // Opened from the app's "Make a video": the player's own run.
        $("headline").textContent = "Your best streak as a video";
        $("lead").textContent = "A vertical clip for TikTok, Shorts or Reels, made here in your browser. It takes about ten seconds.";
        $("mine").hidden = false;
        $("start").textContent = "Play this round here";
        $("start").classList.remove("play");
        document.body.classList.add("cliponly");
      }
    }
  }
}
/** "Nova 2 : 1 You" */
function tallyLine(el, name, t) {
  el.textContent = `${name} ${t[0]} : ${t[1]} You`;
  el.hidden = false;
}
function problem(t) {
  $("problem").hidden = false;
  $("problem").textContent = t;
}

for (const [i, [name]] of GAMES.entries()) $("game").append(new Option(name, i));
$("game").value = store.get("game", 0);
$("sens").value = store.get("sens", GAMES[$("game").value][2]);
$("look").value = store.get("look", 0.16);
$("name").value = $("dname").value = q.get("name") ? C.cleanName(q.get("name")) : store.get("name", "");
{
  const [site, name] = store.get("channel", ":").split(":");
  $("site").value = C.CHANNELS.includes(site) ? site : "";
  $("chan").value = name || "";
}
// From the sensitivity converter (../sens/): its game and result.
const from = { valorant: 0, cs2: 1, apex: 2, overwatch: 3, source: 4, quake: 4 }[q.get("game")];
if (from !== undefined && +q.get("sens") > 0) {
  $("game").value = from;
  $("sens").value = +q.get("sens");
}
$("game").onchange = () => ($("sens").value = GAMES[$("game").value][2]);

// ---------------------------------------------------------------- sound

let ac, tape = null; // tape: where a clip being recorded hears the sounds
function blip(freq, len, vol, slide = 0) {
  if (!ac) return;
  const o = ac.createOscillator(), a = ac.createGain(), t = ac.currentTime;
  o.type = "triangle";
  o.frequency.setValueAtTime(freq, t);
  if (slide) o.frequency.exponentialRampToValueAtTime(freq * slide, t + len);
  a.gain.setValueAtTime(vol, t);
  a.gain.exponentialRampToValueAtTime(0.0001, t + len);
  o.connect(a).connect(ac.destination);
  if (tape) a.connect(tape);
  o.start(t);
  o.stop(t + len);
}

// ---------------------------------------------------------------- the round

const room = $("room");
let cx = room.getContext("2d");
$("setup").onsubmit = async e => {
  e.preventDefault();
  if (!round) return;
  store.set("game", $("game").value);
  store.set("sens", $("sens").value);
  store.set("look", $("look").value);
  ac ??= new (window.AudioContext || window.webkitAudioContext)();
  ac.resume();
  if (duel) return duelReady();
  await begin();
};
$("again").onclick = begin;
// New targets, same score line: the friend gets a fresh round to beat.
$("rematch").onclick = () => {
  rival = ghost = null;
  begin();
};

async function begin() {
  const [, yaw] = GAMES[$("game").value];
  seed = rival ? rival.seed : crypto.getRandomValues(new Uint32Array(1))[0];
  const deg = phone ? +$("look").value : yaw * (+$("sens").value || 1);
  if (find) find = { ks: C.findLevels(), order: C.findSchedule(C.FIND_LEVELS, C.FIND_EACH, seed ^ 0x5f1), trials: [], sens: +$("sens").value || 1 };
  g = { rng: new C.Rng(seed), base: deg, deg, started: false, times: [], first: [], offs: [], paths: [], clicks: 0, pops: [], lead: 0, combo: 0 };
  view = { yaw: 0, pitch: 0 };
  $("intro").hidden = $("result").hidden = $("found").hidden = $("duelend").hidden = true;
  $("hud").hidden = false;
  $("race").textContent = "";
  $("last").textContent = "";
  $("ready").textContent = duel ? duelWaiting() : phone ? "Press Fire to start" : "Click to start";
  $("count").textContent = `0 / ${round.targets}`;
  document.body.classList.add("playing");
  scrollTo(0, 0);
  state = "ready";
  await grab();
}
async function grab() {
  if (!phone) {
    try {
      // Raw mouse counts, like a game (no Windows acceleration) where the browser allows it.
      await room.requestPointerLock({ unadjustedMovement: true });
    } catch {
      try { await room.requestPointerLock(); } catch { quit("Your browser didn't hand over the mouse. Click the button again."); }
    }
  }
}
function quit(msg) {
  if (duel) duelStop();
  state = "intro";
  document.exitPointerLock?.();
  document.body.classList.remove("playing");
  $("hud").hidden = $("result").hidden = $("found").hidden = $("duelend").hidden = true;
  $("intro").hidden = false;
  if (msg) problem(msg);
}
document.addEventListener("pointerlockchange", () => {
  if (!document.pointerLockElement && (state === "ready" || state === "round")) quit();
});

function next(now) {
  if (find) g.deg = g.base * find.ks[find.order[g.times.length]];
  g.start = { ...view };
  g.target = C.spawn(g.rng, round, view);
  g.shown = now;
  g.clicked = false;
  g.path = [];
}
function fire(now = performance.now()) {
  if (state === "ready") {
    if (duel) return;
    state = "round";
    $("ready").textContent = "";
    next(now);
    return;
  }
  if (state !== "round" || !g.target) return;
  g.clicks++;
  const err = C.angleBetween(view, g.target), hit = err <= round.radius;
  if (!g.clicked) {
    g.clicked = true;
    g.first.push(hit);
    g.offs.push(C.along(view, g.target, g.start));
    if (find) find.trials.push({ level: find.order[g.times.length], error: err / Math.max(C.angleBetween(g.start, g.target), 1), hit, time: 0 });
  }
  if (!hit) {
    g.combo = 0;
    blip(180, 0.09, 0.12);
    return;
  }
  const t = (now - g.shown) / 1000;
  if (duel) return duelHit(now, t);
  if (find) find.trials.at(-1).time = t;
  sample(now, true);
  g.times.push(t);
  g.paths.push({ time: t, path: g.path });
  g.pops.push({ ...g.target, at: now });
  g.combo++;
  blip(420 * 2 ** (Math.min(g.combo, 12) / 12), 0.12, 0.2, 1.5);
  $("count").textContent = `${g.times.length} / ${round.targets}`;
  $("last").textContent = `${Math.round(t * 1000)} ms`;
  if (ghost) {
    g.lead += ghost[g.times.length - 1].time - t;
    const r = $("race");
    r.className = g.lead >= 0 ? "ahead" : "behind";
    r.textContent = `${g.lead >= 0 ? "Ahead by" : "Behind by"} ${Math.abs(g.lead).toFixed(2)} s`;
  }
  if (g.times.length >= round.targets) finish();
  else next(now);
}
function sample(now, force) {
  const t = (now - g.shown) / 1000, l = g.path[g.path.length - 1];
  if (force || !l || t - l[0] >= 0.03) g.path.push([t, view.yaw - g.target.yaw, view.pitch - g.target.pitch]);
}
function turn(dx, dy) {
  view.yaw += dx * g.deg;
  view.pitch = C.clamp(view.pitch - dy * g.deg, -89, 89);
}
document.addEventListener("mousemove", e => {
  if (document.pointerLockElement === room && (state === "round" || state === "ready")) turn(e.movementX, e.movementY);
});
document.addEventListener("mousedown", e => {
  if (document.pointerLockElement === room && e.button === 0) fire(performance.now());
});
// Touch: drag anywhere to look, Fire button to shoot.
let drag = null;
room.addEventListener("pointerdown", e => { if (phone && state !== "intro") drag = { id: e.pointerId, x: e.clientX, y: e.clientY }; });
addEventListener("pointermove", e => {
  if (!drag || e.pointerId !== drag.id || !g) return;
  turn(e.clientX - drag.x, e.clientY - drag.y);
  drag.x = e.clientX;
  drag.y = e.clientY;
});
for (const k of ["pointerup", "pointercancel"]) addEventListener(k, e => { if (drag?.id === e.pointerId) drag = null; });
$("fire").addEventListener("pointerdown", e => { e.preventDefault(); e.stopPropagation(); fire(); });

// ---------------------------------------------------------------- the result

let rematchOf = null;
function finish() {
  state = "result";
  document.exitPointerLock?.();
  if (find) return foundIt();
  const n = g.times.length, half = round.radius * 0.5;
  const res = { hits: n, clicks: g.clicks, time: g.times.reduce((a, b) => a + b) / n, firstHit: g.first.filter(Boolean).length / n, over: g.offs.filter(o => o > half).length / n, under: g.offs.filter(o => o < -half).length / n };
  res.score = C.score(round, res);
  result = { res, dna: C.dna(round, res), ghost: C.packGhost(g.paths), seed, round };
  blip(523, 0.18, 0.18);
  setTimeout(() => blip(784, 0.3, 0.18), 130);
  const s = Math.round(res.score), st = C.stars(res.score);
  $("verdict").textContent = rival
    ? s > Math.round(rival.score) ? `You beat ${rival.name} by ${s - Math.round(rival.score)}. Send it back.` : s === Math.round(rival.score) ? `A draw with ${rival.name}. Go again.` : `${rival.name} wins by ${Math.round(rival.score) - s}. Go again.`
    : st === 3 ? "Better than par. Who can beat it?" : st === 2 ? "Right around par." : "First clicks win points: slow down, land them, then speed up.";
  // Rematches: the first try at each challenge counts.
  $("tally").hidden = true;
  if (rival) {
    const tries = store.get("tries", {});
    if (!(challenge in tries)) {
      const won = s - Math.round(rival.score);
      tries[challenge] = Math.sign(won);
      store.set("tries", Object.fromEntries(Object.entries(tries).slice(-60)));
    }
    result.tally = [tally[0] + (tries[challenge] < 0), tally[1] + (tries[challenge] > 0)];
    result.against = rival.name;
  } else if (rematchOf) {
    result.tally = rematchOf.tally;
    result.against = rematchOf.name;
  }
  if (result.tally && result.tally[0] + result.tally[1]) {
    rematchOf = { tally: result.tally, name: result.against };
    tallyLine($("tally"), result.against, result.tally);
    if (rival) $("tally").textContent += " · your first try counts";
  }
  $("rematch").hidden = !rival;
  $("starline").innerHTML = "★".repeat(st) + (st < 3 ? `<span>${"★".repeat(3 - st)}</span>` : "");
  $("stats").replaceChildren(...[["Time per target", `${Math.round(res.time * 1000)} ms`], ["First clicks that hit", `${Math.round(res.firstHit * 100)}%`], ["Went past", `${Math.round(res.over * 100)}%`], ["Stopped short", `${Math.round(res.under * 100)}%`]].map(([k, v]) => {
    const d = document.createElement("div");
    d.append(Object.assign(document.createElement("dt"), { textContent: k }), Object.assign(document.createElement("dd"), { textContent: v }));
    return d;
  }));
  $("note").textContent = "";
  document.body.classList.remove("playing");
  $("hud").hidden = true;
  $("result").hidden = false;
  scrollTo(0, 0);
  drawCard();
  const t0 = performance.now();
  (function up() {
    const k = calm ? 1 : Math.min(1, (performance.now() - t0) / 700);
    $("points").textContent = Math.round(s * (1 - (1 - k) ** 3));
    if (k < 1) requestAnimationFrame(up);
  })();
}
function link() {
  const id = Object.keys(rounds).find(k => rounds[k] === result.round);
  const u = new URL(location.pathname, location.origin);
  u.searchParams.set("c", C.encode({ id, seed: result.seed, score: result.res.score, name: $("name").value }));
  if (phone) u.searchParams.set("p", "1");
  // In the link, whoever sends it comes first.
  if (result.tally && result.tally[0] + result.tally[1]) u.searchParams.set("r", `${Math.min(99, result.tally[1])}-${Math.min(99, result.tally[0])}`);
  const ch = $("site").value && C.cleanChannel($("site").value, $("chan").value);
  if (ch) u.searchParams.set("t", ch);
  u.searchParams.set("g", result.ghost);
  return u.href;
}
$("site").onchange = $("chan").oninput = () => {
  const id = $("site").value, ch = id && C.cleanChannel(id, $("chan").value);
  store.set("channel", ch || ":");
  $("channote").textContent = !id ? "" : ch ? `Your page will link to ${C.readChannel(ch).url.replace("https://www.", "").replace("https://", "")}. Press "Challenge a friend" to copy it.` : "Type your channel's name.";
};
$("name").oninput = () => { store.set("name", C.cleanName($("name").value)); drawCard(); };
$("share").onclick = async () => {
  const url = link(), text = `I hit ${Math.round(result.res.score)} on AimJuster. Race my ghost:`;
  if (phone && navigator.share) {
    try { await navigator.share({ text, url }); return; } catch (e) { if (e.name === "AbortError") return; }
  }
  try {
    await navigator.clipboard.writeText(`${text} ${url}`);
    $("note").textContent = "Copied. Paste it to a friend: they play the same targets and see your ghost.";
  } catch {
    prompt("Copy this link:", url);
  }
};
$("card").onclick = () => $("dna").toBlob(async b => {
  const file = new File([b], "my-aim-dna.png", { type: "image/png" });
  if (phone && navigator.canShare?.({ files: [file] })) {
    try { await navigator.share({ files: [file] }); return; } catch (e) { if (e.name === "AbortError") return; }
  }
  const a = Object.assign(document.createElement("a"), { href: URL.createObjectURL(b), download: "my-aim-dna.png" });
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  $("note").textContent = "Card saved.";
});

const icon = new Image();
icon.src = "icon.png";
icon.onload = () => result && drawCard();

/** The app's Aim DNA card (Holo style), 1080 x 1920, with two traits still locked. */
function drawCard() {
  if (!result) return;
  const c = $("dna").getContext("2d"), W = 1080, H = 1920, { dna, res } = result;
  const font = (px, w = 400) => (c.font = `${w} ${px}px "Segoe UI", system-ui, sans-serif`);
  const bg = c.createLinearGradient(0, 0, 0, H);
  bg.addColorStop(0, "#46348c");
  bg.addColorStop(1, "#0c0a1a");
  c.fillStyle = bg;
  c.fillRect(0, 0, W, H);
  const sh = c.createLinearGradient(W * 0.55, 0, W, H * 0.6);
  sh.addColorStop(0, "rgba(255,255,255,0)");
  sh.addColorStop(0.5, "rgba(255,255,255,.10)");
  sh.addColorStop(1, "rgba(255,255,255,0)");
  c.fillStyle = sh;
  c.fillRect(0, 0, W, H);
  c.strokeStyle = "#bea0ff";
  c.lineWidth = 8;
  c.strokeRect(4, 4, W - 8, H - 8);
  c.textAlign = "center";
  c.textBaseline = "middle";
  const put = (t, y, px, w, col, max = W - 140) => {
    font(px, w);
    const s = Math.min(1, max / c.measureText(t).width);
    font(px * s, w);
    c.fillStyle = col;
    c.fillText(t, W / 2, y);
  };
  put("My Aim DNA", 150, 50, 600, "rgba(255,255,255,.8)");
  put(C.cleanName($("name").value), 240, 88, 700, "#fff");
  put(dna.archetype.toUpperCase(), 385, 104, 700, "#ffd666");
  put(dna.tagline, 480, 38, 400, "rgba(255,255,255,.86)");
  const cxx = W / 2, cy = 1000, R = 285, at = (i, f) => [cxx + Math.cos(-Math.PI / 2 + (i * Math.PI) / 3) * R * f, cy + Math.sin(-Math.PI / 2 + (i * Math.PI) / 3) * R * f];
  const poly = f => { c.beginPath(); for (let i = 0; i < 6; i++) c.lineTo(...at(i, f(i))); c.closePath(); };
  c.lineWidth = 2;
  c.strokeStyle = "rgba(255,255,255,.2)";
  for (const k of [0.25, 0.5, 0.75, 1]) { poly(() => k); c.stroke(); }
  for (let i = 0; i < 6; i++) { c.beginPath(); c.moveTo(cxx, cy); c.lineTo(...at(i, 1)); c.stroke(); }
  // The four traits this round showed; the locked two are left open, not guessed.
  const known = [0, 2, 3, 5];
  c.beginPath();
  for (const i of known) c.lineTo(...at(i, Math.max(0.04, dna.traits[i] / 100)));
  c.closePath();
  c.fillStyle = "rgba(190,160,255,.38)";
  c.fill();
  c.strokeStyle = "#bea0ff";
  c.lineWidth = 6;
  c.stroke();
  for (let i = 0; i < 6; i++) {
    const v = dna.traits[i], [x, y] = at(i, 1.32);
    if (v !== null) { c.beginPath(); c.arc(...at(i, Math.max(0.04, v / 100)), 11, 0, 7); c.fillStyle = "#fff"; c.fill(); }
    c.fillStyle = v === null ? "rgba(255,255,255,.55)" : "#fff";
    font(34, 600);
    c.fillText(C.TRAITS[i], x, y - 22);
    font(v === null ? 28 : 40, v === null ? 400 : 700);
    c.fillText(v === null ? "in the app" : Math.round(v), x, y + 22);
  }
  const cell = (x, v, l) => { font(92, 700); c.fillStyle = "#fff"; c.fillText(v, x, 1500); font(34, 400); c.fillStyle = "rgba(255,255,255,.72)"; c.fillText(l, x, 1570); };
  cell(W * 0.22, Math.round(res.score), "score");
  cell(W * 0.5, Math.round(res.time * 1000), "ms per target");
  cell(W * 0.8, Math.round(res.firstHit * 100) + "%", "first clicks hit");
  c.strokeStyle = "rgba(255,255,255,.2)";
  c.lineWidth = 2;
  c.beginPath(); c.moveTo(80, 1680); c.lineTo(W - 80, 1680); c.stroke();
  if (icon.complete && icon.naturalWidth) c.drawImage(icon, 80, 1720, 110, 110);
  c.textAlign = "left";
  font(48, 700);
  c.fillStyle = "#fff";
  c.fillText("AimJuster", 220, 1752);
  font(34, 400);
  c.fillStyle = "rgba(255,255,255,.75)";
  c.fillText("Free aim trainer. Play it in your browser.", 220, 1808);
}

// ---------------------------------------------------------------- drawing the room

let W = 0, H = 0, F = 1;
function size() {
  const d = Math.min(devicePixelRatio || 1, 2);
  W = innerWidth;
  H = innerHeight;
  room.width = W * d;
  room.height = H * d;
  cx.setTransform(d, 0, 0, d, 0, 0);
  // 103° across on a screen; a phone held upright shows 60°.
  F = W / 2 / Math.tan(((W > H ? 103 : 60) * Math.PI) / 360);
}
addEventListener("resize", size);
size();

const rad = Math.PI / 180;
function project(p) {
  const sy = Math.sin(view.yaw * rad), cy = Math.cos(view.yaw * rad), sp = Math.sin(view.pitch * rad), cp = Math.cos(view.pitch * rad);
  const x = p[0] * cy - p[2] * sy, f = p[0] * sy + p[2] * cy;
  return [x, p[1] * cp - f * sp, f * cp + p[1] * sp];
}
function line(a, b, alpha) {
  let p = project(a), r = project(b);
  const n = 0.1;
  if (p[2] < n && r[2] < n) return;
  const cut = (u, v) => { const k = (n - u[2]) / (v[2] - u[2]); return [u[0] + (v[0] - u[0]) * k, u[1] + (v[1] - u[1]) * k, n]; };
  if (p[2] < n) p = cut(p, r);
  else if (r[2] < n) r = cut(r, p);
  cx.globalAlpha = alpha;
  cx.beginPath();
  cx.moveTo(W / 2 + (p[0] / p[2]) * F, H / 2 - (p[1] / p[2]) * F);
  cx.lineTo(W / 2 + (r[0] / r[2]) * F, H / 2 - (r[1] / r[2]) * F);
  cx.stroke();
}
function ball(yaw, pitch, radius, alpha = 1, grow = 1) {
  const p = project(C.dir(yaw, pitch).map(v => v * 10));
  if (p[2] < 0.2) return null;
  const x = W / 2 + (p[0] / p[2]) * F, y = H / 2 - (p[1] / p[2]) * F, r = ((10 * Math.tan(radius * rad)) / p[2]) * F * grow;
  const s = cx.createRadialGradient(x - r * 0.35, y - r * 0.4, r * 0.1, x, y, r);
  s.addColorStop(0, "#d6fffa");
  s.addColorStop(0.35, "#40e0d0");
  s.addColorStop(1, "#136a66");
  cx.globalAlpha = alpha;
  cx.fillStyle = s;
  cx.beginPath();
  cx.arc(x, y, r, 0, 7);
  cx.fill();
  return [x, y];
}
// A few still targets behind the title.
const deco = [[-6, 9, 2.6], [17, 3, 1.7], [31, 15, 3.4], [44, -4, 1.4], [8, 21, 1.2], [-24, 16, 1.6]];

function frame(now) {
  requestAnimationFrame(frame);
  if (clip) return;
  if (state === "result" || state === "over") {
    if (!frame.still) paint(now);
    frame.still = true;
    return;
  }
  frame.still = false;
  paint(now);
}
function paint(now) {
  if (state === "intro" && !calm) view = { yaw: Math.sin(now / 9000) * 7, pitch: Math.sin(now / 13000) * 2.5 };
  floor();
  if (state === "intro") for (const d of deco) ball(...d);
  if (!g || state === "intro" || state === "result" || state === "over") return;
  if (duel) duelFrame(now);
  if (state === "round" && g.target) {
    sample(now);
    const on = ball(g.target.yaw, g.target.pitch, round.radius);
    const p = project(C.dir(g.target.yaw, g.target.pitch));
    if (!on || Math.abs(p[0] / p[2]) * F > W / 2 || Math.abs(p[1] / p[2]) * F > H / 2) {
      const l = Math.hypot(p[0], p[1]) || 1;
      cx.globalAlpha = 1;
      cx.fillStyle = "#40e0d0";
      cx.beginPath();
      cx.arc(W / 2 + (p[0] / l) * W * 0.42, H / 2 - (p[1] / l) * H * 0.42, 9, 0, 7);
      cx.fill();
    }
    if (ghost) {
      const o = C.ghostAt(ghost[g.times.length], (now - g.shown) / 1000);
      other(g.target.yaw + o.x, g.target.pitch + o.y, o.done);
    }
  }
  g.pops = g.pops.filter(p => now - p.at < 260);
  for (const p of g.pops) { const k = (now - p.at) / 260; ball(p.yaw, p.pitch, round.radius, 0.7 * (1 - k), 1 + k * 1.4); }
  cx.globalAlpha = 1;
  cx.strokeStyle = "#fff";
  cx.lineWidth = 2;
  cx.beginPath();
  for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { cx.moveTo(W / 2 + a * 4, H / 2 + b * 4); cx.lineTo(W / 2 + a * 12, H / 2 + b * 12); }
  cx.stroke();
}
/** Another player's crosshair in the room: a ghost's or, in a duel, your friend's. */
function other(yaw, pitch, done, name) {
  const p = project(C.dir(yaw, pitch));
  if (p[2] <= 0.02) return;
  const x = W / 2 + (p[0] / p[2]) * F, y = H / 2 - (p[1] / p[2]) * F;
  cx.globalAlpha = done ? 0.9 : name ? 0.85 : 0.6;
  cx.strokeStyle = done ? "#ffd666" : name ? "#ff9d6e" : "#bcd2ff";
  cx.lineWidth = 2;
  cx.beginPath();
  cx.arc(x, y, 11, 0, 7);
  for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { cx.moveTo(x + a * 14, y + b * 14); cx.lineTo(x + a * 21, y + b * 21); }
  cx.stroke();
  if (name) {
    cx.font = '600 14px "Segoe UI", system-ui, sans-serif';
    cx.textAlign = "center";
    cx.fillStyle = "#ff9d6e";
    cx.fillText(name, x, y + 40);
  }
}
function floor() {
  const sky = cx.createLinearGradient(0, 0, 0, H);
  sky.addColorStop(0, "#0a0d13");
  sky.addColorStop(1, "#111a26");
  cx.globalAlpha = 1;
  cx.fillStyle = sky;
  cx.fillRect(0, 0, W, H);
  cx.strokeStyle = "#5f7da0";
  cx.lineWidth = clip ? 3 : 1;
  for (let i = -40; i <= 40; i += 2.5) {
    const a = 0.34 * (1 - Math.abs(i) / 44);
    line([i, -2, -40], [i, -2, 40], a);
    line([-40, -2, i], [40, -2, i], a);
  }
  cx.globalAlpha = 1;
}
// ---------------------------------------------------------------- the clip: a vertical video of the best streak

let clip = null;
const MIMES = ["video/mp4;codecs=avc1.64002A,mp4a.40.2", "video/mp4;codecs=avc1.4D402A,mp4a.40.2", "video/mp4", "video/webm;codecs=vp9,opus", "video/webm"];
/** The fastest run of targets that fits in `max` seconds, replayed from the recorded path. */
export function streak(path, max = 8) {
  let best = { from: 0, n: 0, time: 0 };
  for (let i = 0; i < path.length; i++) {
    let t = 0;
    for (let j = i; j < path.length && (t + path[j].time <= max || j === i); j++) {
      t += path[j].time;
      const n = j - i + 1;
      if (n > best.n || (n === best.n && t < best.time)) best = { from: i, n, time: t };
    }
  }
  return best;
}
/** What the clip shows: { path, seed, round, score, name }. */
async function makeClip(run) {
  const box = $("clipbox"), c = $("clip"), k = c.getContext("2d"), CW = c.width, CH = c.height;
  const mime = window.MediaRecorder && c.captureStream ? MIMES.find(m => MediaRecorder.isTypeSupported(m)) : null;
  $("clipsave").hidden = true;
  box.showModal();
  if (!mime) return void ($("clipnote").textContent = "This browser can't record video. Chrome, Edge and Safari can.");
  ac ??= new (window.AudioContext || window.webkitAudioContext)();
  await ac.resume();
  // The same targets as in the run, each one from where the last was hit.
  const rng = new C.Rng(run.seed), targets = [];
  for (let i = 0, v = { yaw: 0, pitch: 0 }; i < run.path.length; i++) targets.push((v = C.spawn(rng, run.round, v)));
  const best = streak(run.path), END = 2.4, marks = [0];
  for (let i = 0; i < best.n; i++) marks.push(marks[i] + run.path[best.from + i].time);
  tape = ac.createMediaStreamDestination();
  const stream = c.captureStream(60);
  for (const t of tape.stream.getAudioTracks()) stream.addTrack(t);
  const opts = { mimeType: mime, videoBitsPerSecond: 14e6, audioBitsPerSecond: 160e3 }, rec = new MediaRecorder(stream, opts), parts = [];
  rec.ondataavailable = e => e.data.size && parts.push(e.data);
  const me = (clip = { rec, stop: false });
  const text = (t, x, y, px, w, col, align = "center", max = CW - 200) => {
    const f = s => (k.font = `${w} ${s}px "Segoe UI", system-ui, sans-serif`);
    f(px);
    f(px * Math.min(1, max / k.measureText(t).width));
    k.textAlign = align;
    k.textBaseline = "middle";
    k.globalAlpha = 1;
    k.fillStyle = col;
    k.fillText(t, x, y);
  };
  let done = 0, chime = false;
  const draw = t => {
    // Borrow the page's room drawing for this canvas.
    const saved = { cx, W, H, F, view };
    cx = k; W = CW; H = CH; F = CW / 2 / Math.tan((48 * Math.PI) / 360);
    const n = marks.findIndex((m, i) => i > 0 && t < m) - 1, i = n < 0 ? best.n - 1 : n, at = best.from + i;
    const o = C.ghostAt(run.path[at], n < 0 ? 99 : t - marks[i]);
    view = { yaw: targets[at].yaw + o.x, pitch: targets[at].pitch + o.y };
    floor();
    if (n >= 0) ball(targets[at].yaw, targets[at].pitch, run.round.radius);
    for (let j = Math.max(1, i - 1); j < marks.length; j++) {
      const a = (t - marks[j]) / 0.26;
      if (a >= 0 && a < 1) ball(targets[best.from + j - 1].yaw, targets[best.from + j - 1].pitch, run.round.radius, 0.7 * (1 - a), 1 + a * 1.4);
    }
    const hits = marks.filter((m, j) => j > 0 && t >= m).length;
    if (hits > done) { done = hits; blip(420 * 2 ** (Math.min(done, 12) / 12), 0.12, 0.2, 1.5); }
    k.globalAlpha = 1;
    if (n >= 0) {
      k.strokeStyle = "#fff";
      k.lineWidth = 5;
      k.beginPath();
      for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { k.moveTo(CW / 2 + a * 10, CH / 2 + b * 10); k.lineTo(CW / 2 + a * 32, CH / 2 + b * 32); }
      k.stroke();
      text("Can you beat this?", CW / 2, 330, 88, 700, "#fff");
      text(`${hits} hit in ${Math.min(t, best.time).toFixed(1)} s`, CW / 2, 440, 52, 600, "#40e0d0");
    } else {
      if (!chime) { chime = true; blip(523, 0.18, 0.18); setTimeout(() => blip(784, 0.3, 0.18), 130); }
      const a = Math.min(1, (t - best.time) / 0.35);
      k.globalAlpha = 0.72 * a;
      k.fillStyle = "#0a0d13";
      k.fillRect(0, 0, CW, CH);
      text(String(Math.round(run.score * (1 - (1 - a) ** 3))), CW / 2, 800, 380, 700, "#40e0d0");
      text(run.name, CW / 2, 1050, 76, 700, "#fff");
      text(`${best.n} targets in ${best.time.toFixed(1)} s`, CW / 2, 1145, 50, 400, "#c4cede");
      if (icon.complete && icon.naturalWidth) k.drawImage(icon, CW / 2 - 60, 1270, 120, 120);
      text("Play it free in your browser: AimJuster", CW / 2, 1450, 46, 600, "#fff");
    }
    ({ cx, W, H, F, view } = saved);
  };
  // The first recording of a page loses its first seconds while the video encoder starts, so a
  // throwaway one runs until it delivers.
  $("clipnote").textContent = "Getting the recorder ready…";
  await new Promise(ok => {
    const warm = new MediaRecorder(stream, opts), late = performance.now() + 6000;
    let up = false;
    warm.ondataavailable = e => { if (e.data.size) up = true; };
    warm.start(200);
    (function step() {
      if (up || me.stop || performance.now() > late) { warm.stop(); return ok(); }
      draw(0);
      requestAnimationFrame(step);
    })();
  });
  draw(0);
  rec.start();
  const t0 = performance.now(), all = best.time + END;
  await new Promise(ok => {
    (function step() {
      const t = (performance.now() - t0) / 1000;
      if (me.stop || t >= all) return ok();
      draw(t);
      $("clipnote").textContent = `Recording: ${Math.ceil(all - t)} s left. Keep this tab open.`;
      requestAnimationFrame(step);
    })();
  });
  await new Promise(ok => { rec.onstop = ok; rec.stop(); });
  stream.getTracks().forEach(t => t.stop());
  tape = clip = null;
  frame.still = false;
  if (me.stop) return;
  const mp4 = mime.startsWith("video/mp4"), file = new File(parts, "my-aim-clip." + (mp4 ? "mp4" : "webm"), { type: mp4 ? "video/mp4" : "video/webm" });
  makeClip.last = file;
  $("clipnote").textContent = `Done: ${(file.size / 1e6).toFixed(1)} MB, ready for TikTok, Shorts or Reels.` + (mp4 ? "" : " It's a WebM file; for an MP4 use Chrome or Edge.");
  $("clipsave").hidden = false;
  $("clipsave").focus();
}
$("clipsave").onclick = async () => {
  const file = makeClip.last;
  if (phone && navigator.canShare?.({ files: [file] })) {
    try { await navigator.share({ files: [file] }); return; } catch (e) { if (e.name === "AbortError") return; }
  }
  const a = Object.assign(document.createElement("a"), { href: URL.createObjectURL(file), download: file.name });
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 20000);
};
$("clipbox").addEventListener("close", () => { if (clip) clip.stop = true; });
$("clipclose").onclick = () => $("clipbox").close();
$("video").onclick = () => makeClip({ path: C.unpackGhost(result.ghost), seed: result.seed, round: result.round, score: result.res.score, name: C.cleanName($("name").value) });
$("mine").onclick = () => makeClip({ path: ghost, seed: rival.seed, round, score: rival.score, name: rival.name });

// ---------------------------------------------------------------- sensitivity finder

function openFind() {
  find = {};
  round = { ...rounds[DEFAULT_ROUND], targets: C.FIND_LEVELS * C.FIND_EACH };
  document.title = "Find your best mouse sensitivity · AimJuster";
  $("headline").textContent = "Find your best sensitivity";
  $("lead").textContent = `One round of ${round.targets} targets, about two minutes. Your sensitivity changes a little from target to target, from 30% slower to 40% faster, in a shuffled order. Just aim normally: the page works out where you're most accurate and fastest.`;
  $("start").textContent = "Start the test";
  $("modes").hidden = true;
}
const fmt = x => String(+x.toFixed(x < 10 ? 3 : 2));
function foundIt() {
  document.body.classList.remove("playing");
  $("hud").hidden = true;
  $("found").hidden = false;
  scrollTo(0, 0);
  const r = C.findBest(find.ks, find.trials, seed), change = (r.best - 1) * 100, clear = r.confidence >= 0.5;
  const best = Math.abs(change) < 4 || !clear ? find.sens : find.sens * r.best;
  found = best;
  $("bestsens").textContent = fmt(best);
  $("bestline").textContent = !clear ? "No clear winner this time: you aimed about equally well at several. Keep the one you have, or test again."
    : Math.abs(change) < 4 ? "The one you play with is already about the best of what you tried."
    : `You aimed best about ${Math.abs(change).toFixed(0)}% ${change > 0 ? "faster" : "slower"} than your ${fmt(find.sens)}. When we shuffle your shots and check again, ${Math.round(r.confidence * 100)} of 100 checks agree.`;
  const near = r.levels.reduce((a, l, i) => (Math.abs(Math.log(l.k / r.best)) < Math.abs(Math.log(r.levels[a].k / r.best)) ? i : a), 0);
  $("levels").tBodies[0].replaceChildren(...r.levels.map((l, i) => {
    const tr = document.createElement("tr");
    if (clear && i === near) tr.className = "best";
    const th = Object.assign(document.createElement("th"), { scope: "row", textContent: fmt(find.sens * l.k) + (l.k === 1 ? " (now)" : "") });
    tr.append(th, ...[`${Math.round(l.error * 100)}%`, `${Math.round(l.time * 1000)} ms`, `${Math.round(l.hitRate * 100)}%`].map(t => Object.assign(document.createElement("td"), { textContent: t })));
    return tr;
  }));
  $("convfound").href = `../sens/?from=${["valorant", "cs2", "apex", "overwatch", "source"][$("game").value]}&s=${fmt(best)}`;
  blip(523, 0.18, 0.18);
}
let found = 1;
$("usefound").onclick = () => {
  $("sens").value = fmt(found);
  store.set("sens", $("sens").value);
  find = null;
  round = rounds[DEFAULT_ROUND];
  begin();
};
$("findagain").onclick = begin;

// ---------------------------------------------------------------- live duel (duel.js)

function openDuel() {
  const id = q.get("duel");
  document.title = "Live aim duel · AimJuster";
  $("headline").textContent = "Duel a friend live";
  $("lead").textContent = `${D.TARGETS} targets, the same for both of you, at the same moment. You see each other's crosshair. Whoever hits first gets the point.`;
  $("modes").hidden = true;
  $("howto").classList.remove("desk");
  $("howto").textContent = "Your name, crosshair and hits go to your friend while you play. Nothing is stored.";
  $("duelname").hidden = false;
  duel = { room: null };
  if (D.validRoom(id)) {
    // Opened from AimJuster, which already sent the friend this duel's link.
    if (q.get("host") !== "1") $("headline").textContent = "You're invited to a duel";
    $("start").textContent = "Join the duel";
    duel.id = id;
  } else $("start").textContent = "Make a duel link";
}
const lobby = t => { $("lobby").hidden = false; $("lobbytext").textContent = t; };
function duelJoin() {
  const host = !duel.id || q.get("host") === "1";
  duel.id ??= D.newRoom();
  if (host) history.replaceState(null, "", `?duel=${duel.id}`);
  store.set("name", C.cleanName($("dname").value));
  $("start").hidden = true;
  $("copyduel").hidden = !host;
  lobby(host ? "Send this link to your friend and keep this page open. Waiting for them…" : "Connecting…");
  duel.wins = [0, 0];
  duel.room = new D.Room(duel.id, C.cleanName($("dname").value), phone, {
    peer: (name, ph) => {
      duel.peer = name;
      $("copyduel").hidden = true;
      lobby(`${name} is here${ph && !phone ? " (on a phone)" : ""}. Press Ready: it starts when you both have.`);
      $("start").hidden = false;
      $("start").textContent = "Ready";
      blip(660, 0.2, 0.18);
    },
    full: () => { duelStop(); lobby("Two players are already in this duel. Ask for a new link."); },
    left: () => duelGone(`${duel.peer} left the duel.`),
    down: () => duelGone("The connection was lost. Check your internet and open the link again."),
    msg: duelMsg,
  });
  if (!host) setTimeout(() => { if (duel?.room && !duel.peer) lobby("Nobody is waiting here yet. Keep this page open: it starts when your friend is back."); }, 5000);
}
function duelReady() {
  if (!duel.room) return duelJoin();
  duel.ready = true;
  duel.room.send({ ready: 1 });
  begin().then(duelGo);
}
const duelWaiting = () => `Waiting for ${duel.peer}…`;
/** Both pressed Ready: one side picks the targets and both count down. */
function duelGo() {
  if (!duel?.ready || !duel.theyReady || !duel.room.first || state !== "ready") return;
  const s = crypto.getRandomValues(new Uint32Array(1))[0];
  duel.room.send({ go: s });
  duelStart(s);
}
function duelStart(s) {
  Object.assign(duel, { ready: false, theyReady: false, mine: {}, theirs: {}, k: -1, cross: new D.Crosshairs(), targets: D.duelTargets(s, round), at: performance.now() + 3000 });
  g.target = null;
}
function duelMsg(d) {
  if (d.bye) return duelGone(`${duel.peer} left the duel.`);
  if (d.ready) { duel.theyReady = true; $("duelnote").textContent = `${duel.peer} wants a rematch.`; duelGo(); }
  if (Number.isInteger(d.go) && d.go >= 0 && d.go < 2 ** 32 && duel.ready && !duel.room.first) duelStart(d.go);
  if (!duel.targets) return;
  if (d.c) duel.cross.got(performance.now(), d.c);
  const now = performance.now();
  for (const [k, t] of Object.entries(D.readHits(d.h))) {
    if (duel.theirs[k] !== undefined) continue;
    duel.theirs[k] = t;
    if (+k >= duel.k && g.target) {
      // They were first: the target goes, the next one comes for both.
      g.pops.push({ ...g.target, at: now });
      g.target = null;
      duel.at = now + 700;
      duel.k = Math.max(duel.k, +k);
      blip(240, 0.12, 0.14);
    }
  }
  duelHud();
}
function duelHit(now, t) {
  duel.mine[duel.k] = Math.round(t * 1000);
  duel.room.send({ h: duel.mine });
  g.pops.push({ ...g.target, at: now });
  g.target = null;
  duel.at = now + 700;
  blip(620, 0.12, 0.2, 1.5);
  $("last").textContent = `${duel.mine[duel.k]} ms`;
  duelHud();
}
const duelNow = () => D.duelScore(duel.mine, duel.theirs, duel.room.first);
function duelHud() {
  const [a, b] = duelNow(), r = $("race");
  $("count").textContent = `${Math.min(duel.k + 1, D.TARGETS)} / ${D.TARGETS}`;
  r.className = a >= b ? "ahead" : "behind";
  r.textContent = `You ${a} : ${b} ${duel.peer}`;
}
/** Every drawn frame of a duel: countdown, next target, both crosshairs. */
function duelFrame(now) {
  if (!duel.targets) return;
  const pack = duel.cross.add(now, view);
  if (pack) duel.room.send({ c: pack, h: duel.mine });
  const p = duel.cross.at(now);
  if (p) other(p[0], p[1], false, duel.peer);
  if (duel.at === null || now < duel.at) {
    if (duel.k < 0 && duel.at !== null) $("ready").textContent = Math.ceil((duel.at - now) / 1000);
    return;
  }
  if (g.target) return;
  if (duel.k < 0) { state = "round"; $("ready").textContent = ""; }
  duel.k++;
  if (duel.k >= D.TARGETS) return duelOver();
  duel.at = null;
  g.start = { ...view };
  g.target = duel.targets[duel.k];
  g.shown = now;
  g.clicked = false;
  g.path = [];
  duelHud();
}
function duelOver() {
  const [a, b] = duelNow();
  duel.wins = [duel.wins[0] + (a > b), duel.wins[1] + (b > a)];
  duel.targets = null;
  state = "over";
  document.exitPointerLock?.();
  document.body.classList.remove("playing");
  $("hud").hidden = true;
  $("duelend").hidden = false;
  scrollTo(0, 0);
  $("duelverdict").textContent = a > b ? `You beat ${duel.peer}` : a < b ? `${duel.peer} wins` : "A draw";
  $("duelscore").textContent = `${a} : ${b}`;
  $("dthem").textContent = duel.peer;
  const v = o => Object.values(o), avg = o => (v(o).length ? `${Math.round(v(o).reduce((x, y) => x + y) / v(o).length)} ms` : "–"), fast = o => (v(o).length ? `${Math.min(...v(o))} ms` : "–");
  $("dueltable").tBodies[0].replaceChildren(...[["Average hit", avg(duel.mine), avg(duel.theirs)], ["Fastest hit", fast(duel.mine), fast(duel.theirs)], ["Duels won", duel.wins[0], duel.wins[1]]].map(([n, x, y]) => {
    const tr = document.createElement("tr");
    tr.append(Object.assign(document.createElement("th"), { scope: "row", textContent: n }), ...[x, y].map(t => Object.assign(document.createElement("td"), { textContent: t })));
    return tr;
  }));
  $("duelnote").textContent = duel.theyReady ? `${duel.peer} wants a rematch.` : "";
  $("duelagain").hidden = false;
  blip(a > b ? 523 : 330, 0.18, 0.18);
  if (a > b) setTimeout(() => blip(784, 0.3, 0.18), 130);
}
$("duelagain").onclick = duelReady;
$("duelleave").onclick = () => quit();
/** The other player or the connection is gone. */
function duelGone(why) {
  if (!duel) return;
  if (state === "over") {
    $("duelnote").textContent = why;
    $("duelagain").hidden = true;
    duel.room?.close();
    duel.room = null;
    return;
  }
  quit();
  lobby(why);
}
/** Leave the duel; the page is ready to open a new one. */
function duelStop() {
  duel.room?.close();
  duel = { room: null };
  $("start").hidden = false;
  $("start").textContent = "Make a duel link";
  $("copyduel").hidden = true;
  $("lobby").hidden = true;
}
$("copyduel").onclick = async () => {
  try {
    await navigator.clipboard.writeText(`Duel me live on AimJuster: ${location.origin}${location.pathname}?duel=${duel.id}`);
    lobby("Copied. Send it to your friend and keep this page open. Waiting for them…");
  } catch {
    prompt("Copy this link:", location.href);
  }
};
addEventListener("pagehide", () => duel?.room?.close());

requestAnimationFrame(frame);

open().catch(() => problem("The round couldn't load. Check your connection and reload."));
// For the page's own test (docs/play/test.mjs drives a round without a mouse).
window.__aj = { state: () => state, round: () => ({ g, view, round, seed, ghost, rival, duel, find }), fire, turnTo: (yaw, pitch) => { view.yaw = yaw; view.pitch = pitch; }, begin, link: () => link(), clip: () => makeClip.last };
