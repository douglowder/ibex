// Loops over an object's names while the object changes.
const log = [];
const say = (...a) => log.push(a.map((x) => typeof x === "string" ? x : JSON.stringify(x) ?? String(x)).join(" "));
const has = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
class Pt { constructor() { this.x = 1; this.y = "two"; this.z = null; } sum() { return 1; } }
function Old() { this.a = 1; this.b = 2; }
Old.prototype.shared = 3;
Old.prototype.other = 4;
const many = () => Object.fromEntries(Array.from({ length: 90 }, (_, i) => ["k" + i, i]));
const makers = [
  () => ({ a: 1, b: "x", c: [3], d: 4.5 }), () => new Pt(), () => new Old(), () => Object.create({ up: 1, a: 2 }), () => Object.assign(Object.create({ up: 1, a: 2 }), { a: 3, q: 4 }),
  () => ["p", "q", "r"], () => "text", () => 12, () => null, () => undefined, () => ({ 2: "b", 1: "a", z: 0, "-1": 1 }), () => Object.create(null), many, () => Object.assign([1], { k: 2 }), () => (() => 1),
];
const acts = {
  nothing: () => {},
  "delete this": (o, k) => { delete o[k]; },
  "delete the next": (o, k, all) => { delete o[all[all.indexOf(k) + 1]]; },
  "delete all others": (o, k, all) => { for (const j of all) if (j !== k) delete o[j]; },
  "add one": (o, k) => { o["new " + k.length] = 1; },
  "another kind of value": (o, k) => { o[k] = typeof o[k] === "string" ? 1 : "changed"; },
  "delete and put back": (o, k, all) => { const j = all[all.length - 1], v = o[j]; delete o[j]; o[j] = v; },
};
for (const [name, act] of Object.entries(acts)) {
  makers.forEach((make, i) => {
    const o = make(), all = o === null || o === undefined ? [] : Object.keys(o), seen = [];
    if (i === 12 && name !== "delete the next" && name !== "nothing") return;
    const still = (typeof o === "object" && o !== null || typeof o === "function") && !Array.isArray(o);
    let n = 0;
    for (const k in o) {
      const before = still ? has(o, k) : "-";
      if (still) act(o, k, all);
      seen.push(`${k}:${before}:${still ? has(o, k) : "-"}:${still ? k in o : "-"}`);
      if (++n > 200) break;
    }
    say(name, i, i === 12 ? seen.length + seen[1] : seen.join(" "));
  });
}
// The names of one object asked of another, and two loops over the same.
const a = { p: 1, q: 2, r: 3 }, b = { p: 1, r: 2 };
for (const k in a) say(k, has(a, k), has(b, k));
for (const k in a) { for (const j in a) { if (j === "q") delete a.q; say(k, j, has(a, k), has(a, j)); } }
let c = { m: 1, n: 2 };
for (const k in c) { say(k, has(c, k)); c = { n: 3 }; say(k, has(c, k)); }
// With a wait or a `yield` in between.
function* each(o) { for (const k in o) { const more = yield k; if (more) delete o[more]; if (has(o, k)) yield "still " + k; } }
const it = each({ s: 1, t: 2, u: 3 }), got = [];
let step = it.next();
while (!step.done) { got.push(step.value); step = it.next(step.value === "s" ? "t" : step.value === "u" ? "u" : undefined); }
say(got);
const over = async (o) => { const out = []; for (const k in o) { await null; if (k === "one") delete o.two; if (has(o, k)) out.push(k); } return out; };
say(await over({ one: 1, two: 2, three: 3 }));
// `hasOwnProperty` by itself.
for (const o of [{ p: 1 }, new Pt(), [1], "ab", 5, Object.create({ p: 1 }), Object.create(null), many()]) say(["p", "x", 0, "0", "length", "k3", Symbol.iterator].map((k) => has(o, k)).join());
for (const o of [null, undefined]) { try { has(o, "p"); } catch (e) { say(e.name, e.message); } }
console.log(log.join("\n"));
