// SPDX-License-Identifier: MIT
// node docs/play/test.mjs : the browser's maths against vectors the app's own tests write
// (vectors.json), plus round trips. Exit code 1 on any mismatch.
import fs from "node:fs";
import * as C from "./core.js";
import * as D from "./duel.js";
const dir = new URL(".", import.meta.url);
const read = f => JSON.parse(fs.readFileSync(new URL(f, dir), "utf8"));
let bad = 0;
const ok = (name, pass, info = "") => { if (!pass) bad++; console.log(`${pass ? "ok  " : "FAIL"} ${name} ${pass ? "" : info}`); };
const near = (a, b, e = 1e-6) => Math.abs(a - b) <= e;
const rounds = read("rounds.json");

const code = C.encode({ id: "skill-flick-2", seed: 0xdeadbeef, score: 132.4, name: "FrSpeefe" }), d = C.decode(code);
ok("code round trip", d.fp === C.fnv("skill-flick-2") && d.seed === 0xdeadbeef && d.score === 132.4 && d.name === "FrSpeefe", JSON.stringify(d));
ok("typo is caught", !!C.decode(code.slice(0, 8) + (code[8] === "A" ? "B" : "A") + code.slice(9)).error);
const g = [{ time: 0.5, path: [[0, 20, -4], [0.25, 6, -1], [0.5, 0.1, 0]] }, { time: 0.31, path: [[0, -9, 3], [0.31, 0, 0]] }];
const u = C.unpackGhost(C.packGhost(g));
ok("ghost round trip", u.length === 2 && near(u[0].time, 0.5, 0.011) && near(C.ghostAt(u[0], 0.24).x, C.pathAt(g[0].path, 0.24)[0], 0.3) && C.ghostAt(u[0], 0.6).done);
const wide = C.unpackGhost(C.packGhost([{ time: 0.5, path: [[0, -98, 20], [0.5, 0, 0]] }]));
ok("wide flicks keep their ghost", near(C.ghostAt(wide[0], 0).x, -98, 1) && near(C.ghostAt(wide[0], 0).y, 20, 0.6));
ok("junk ghosts are refused", C.unpackGhost("!!") === null && C.unpackGhost("AAAA") === null && C.unpackGhost("") === null);
ok("a full link stays short", C.packGhost(Array(20).fill(g[0])).length < 700);

ok("rematch scores", C.readTally("2-1").join() === "2,1" && C.readTally("100-1").join() === "0,0" && C.readTally(null).join() === "0,0");
ok("only real channels", C.readChannel("twitch:nova_1").url === "https://www.twitch.tv/nova_1" && ["evil:nova", "constructor:nova", "twitch:a/b", "twitch:javascript:x", "", null].every(t => C.readChannel(t) === null) && C.cleanChannel("youtube", "https://www.youtube.com/@Nova?x=1") === "youtube:Nova");

// Live duel: the same targets and the same score on both sides, whatever arrives.
const r = rounds["skill-flick-2"], t1 = D.duelTargets(99, r), t2 = D.duelTargets(99, r);
ok("a duel's targets are the same for both", t1.length === D.TARGETS && JSON.stringify(t1) === JSON.stringify(t2));
const mine = { 0: 300, 1: 500, 2: 400, 4: 250 }, theirs = { 0: 310, 1: 450, 2: 400, 3: 700 };
ok("a duel's score is the same on both sides", D.duelScore(mine, theirs, true).join() === "3,2" && D.duelScore(theirs, mine, false).join() === "2,3");
ok("junk hits are dropped", JSON.stringify(D.readHits({ 1: 300, 99: 5, x: 1, 2: -4, 3: "9", 4: NaN, 5: 1e9 })) === '{"1":300}' && Object.keys(D.readHits("hi")).length === 0);
ok("room names", D.validRoom(D.newRoom()) && !D.validRoom("abc") && !D.validRoom(null) && !D.validRoom("AAAAAAAAAAA/"));
const ch = new D.Crosshairs();
ch.got(1000, [0, 0, 1, 1, 2, 2, 3, 3]);
ch.got(1000, [0, 0, 1]);
ch.got(1000, ["a", 0, 1, 1, 2, 2, 3, 3]);
ok("their crosshair moves smoothly", ch.path.length === 4 && near(ch.at(1300)[0], 3) && near(ch.at(1175)[0], 0.5));

if (fs.existsSync(new URL("vectors.json", dir))) {
  const v = read("vectors.json");
  const rng = new C.Rng(v.rng.seed);
  ok("same random numbers as the app", v.rng.values.every(x => near(rng.f64(), x, 1e-15)));
  ok("same code as the app", C.encode(v.code.from) === v.code.code, C.encode(v.code.from));
  const r2 = new C.Rng(v.spawn.seed);
  let view = { yaw: 0, pitch: 0 };
  ok("same targets as the app", v.spawn.targets.every(t => { const s = C.spawn(r2, rounds[v.spawn.round], view); view = s; return near(s.yaw, t[0]) && near(s.pitch, t[1]); }));
  ok("same scores as the app", v.scores.every(s => near(C.score(rounds[s.round], s), s.score, 1e-6)));
  const gg = C.unpackGhost(v.ghost.text);
  ok("same ghosts as the app", gg?.length === v.ghost.targets && v.ghost.at.every(a => { const o = C.ghostAt(gg[a.k], a.t); return near(o.x, a.x, 1e-3) && near(o.y, a.y, 1e-3) && o.done === a.done; }));
  const f = v.find, res = C.findBest(f.levels, f.trials.map(([level, error, time, hit]) => ({ level, error, time, hit })), f.seed);
  ok("same sensitivity finder as the app", near(res.best, f.best) && near(res.confidence, f.confidence) && res.levels.every((l, i) => near(l.score, f.scores[i])) && C.findLevels().every((k, i) => near(k, f.levels[i])) && C.findSchedule(C.FIND_LEVELS, C.FIND_EACH, f.planSeed).join() === f.plan.join(), JSON.stringify([res.best, f.best, res.confidence, f.confidence]));
} else console.log("(no vectors.json yet: run the app's tests)");
process.exit(bad ? 1 : 0);
