// SPDX-License-Identifier: MIT
// node docs/play/test.mjs : the browser's maths against vectors the app's own tests write
// (vectors.json), plus round trips. Exit code 1 on any mismatch.
import fs from "node:fs";
import * as C from "./core.js";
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
} else console.log("(no vectors.json yet: run the app's tests)");
process.exit(bad ? 1 : 0);
