// Statements, exceptions and collections.
outer: for (let i = 0; i < 3; i++) { for (let j = 0; j < 3; j++) { if (j === 1) continue outer; if (i === 2) break outer; console.log(i, j); } } let w = 0; do { w += 3; } while (w < 10); console.log(w); for (;;) { if (w-- < 5) break; } console.log(w);
function sw(x) { let r = ""; switch (x) { case 1: r += "one "; case 2: r += "two "; break; case "s": r += "str "; break; default: r += "def "; case 9: r += "nine "; } return r; } console.log(sw(1), sw(2), sw("s"), sw(5), sw(9), sw("1")); function dense(k) { switch (k) { case 0: return "a"; case 1: return "b"; case 2: return "c"; case 3: return "d"; case 4: return "e"; case 5: return "f"; case 6: return "g"; } return "?"; } let ds = ""; for (let i = -1; i < 9; i++) ds += dense(i); console.log(ds);
function t1(n) { try { if (n === 0) throw new Error("zero"); if (n === 1) return "one"; return "other"; } catch (e) { return "caught " + e.message; } finally { console.log("finally", n); } } console.log(t1(0), t1(1), t1(2));
function t2() { for (let i = 0; i < 3; i++) { try { if (i === 1) continue; if (i === 2) break; console.log("body", i); } finally { console.log("cleanup", i); } } return "done"; } console.log(t2()); function t3() { try { try { throw 1; } finally { console.log("inner"); } } catch (e) { return e + 1; } } console.log(t3()); function t4() { try { throw "a"; } catch { try { throw "b"; } catch (e) { return e; } } } console.log(t4()); function t5() { try { return "try"; } finally { return "finally"; } } console.log(t5());
function thrower(k) { if (k > 0) return thrower(k - 1) + 1; throw new TypeError("deep"); } try { thrower(10); } catch (e) { console.log(e.name, e.message, e instanceof TypeError, e instanceof RangeError); } let state = 1.5; let sv = "v"; try { state = 2; sv = [sv]; thrower(1); state = 3; } catch (e) { console.log(state, sv); }
try { [1, 2, 3].forEach((x) => { if (x === 2) throw new Error("in callback " + x); }); } catch (e) { console.log(e.message); } try { [3, 1, 2].sort((a, b) => { throw new Error("cmp"); }); } catch (e) { console.log(e.message); } for (const bad of [null, undefined]) { try { bad.x; } catch (e) { console.log(e instanceof TypeError); } } try { const f = 5; f(); } catch (e) { console.log(e instanceof TypeError); } try { undefinedName; } catch (e) { console.log(e.name); } try { early; let early = 1; } catch (e) { console.log(e.name); }
const m = new Map([["a", 1], ["b", 2]]); m.set("c", 3).set("a", 10); console.log(m, m.size, m.get("a"), m.get("zz"), m.has("b"), m.delete("b"), m.delete("b"), [...m], [...m.keys()], [...m.values()]); m.set(NaN, "nan").set(0, "zero").set("0", "text"); console.log(m.get(NaN), m.get(-0), m.get("0"), m.get(1.0)); const ok = {}; m.set(ok, "obj"); console.log(m.get(ok), m.get({}));
for (const [k, v] of m) if (typeof k === "string") console.log(k, v); m.forEach((v, k) => { if (k === "c") console.log("each", k, v); }); const s = new Set([1, 2, 2, 3]); s.add(4).add(1); console.log(s, s.size, s.has(2), s.delete(2), s.has(2)); let st = 0; for (const x of s) { st += x; if (x === 1) s.add(100); if (x === 3) s.delete(4); } console.log(st, [...s]); s.clear(); console.log(s, s.size);
const bigm = new Map(); for (let i = 0; i < 2000; i++) bigm.set("k" + (i % 500), i); let bs = 0; for (const v of bigm.values()) bs += v; console.log(bigm.size, bs); const im = new Map(); for (let i = 0; i < 1000; i++) im.set(i, i * i); for (let i = 0; i < 1000; i += 2) im.delete(i); let is = 0; for (const [k, v] of im) is += v - k; console.log(im.size, is); let comma = (1, 2); console.log(comma, void 0, !0, !!"a"); if (comma) console.log("then"); else console.log("else"); console.log(comma > 1 ? "big" : "small", comma && "and", null || "or");
const groups = {}; for (const x of [1, 2, 3, 4, 5]) (groups[x % 2 ? "odd" : "even"] ||= []).push(x); console.log(groups); let na = null; na ??= 5; na &&= na + 1; console.log(na); for (const k in [7, 8]) console.log(typeof k, k); for (const ch of "héy") console.log(ch); const it = [1, 2, 3].values(); console.log(it.next(), [...it]); console.log(new Map([[1, { a: 1 }]]), new Set(["x"]), [new Map()]); { let block = "inner"; { let block = "innermost"; console.log(block); } console.log(block); }
let chain = 0; const at = (x) => { chain = chain * 10 + x; return x; }; at(1) + at(2) * at(3); console.log(chain); const res = []; for (let i = 0, j = 10; i < j; i++, j--) res.push(i * j); console.log(res); while (true) { if (res.length < 3) break; res.pop(); } console.log(res); label: { if (res.length) break label; console.log("never"); } console.log("end");

// Leaving a `try` early changes nothing for what follows it in the text, and each exception is the one just thrown.
function boom(k) {
  if (k > 2) throw new Error('b' + k);
  return k;
}
function early(x, k) {
  try {
    if (x) return 1;
    boom(k);
    return 3;
  } catch (e) {
    return e.message;
  }
}
function turns(k) {
  let log = '';
  for (let i = 0; i < 5; i++) {
    try {
      if (i === k) return log + 'r';
      log += boom(i);
    } catch (e) {
      log += e.message;
    } finally {
      log += '|';
    }
  }
  return log;
}
console.log(early(true, 5), early(false, 5), early(false, 1), turns(1), turns(9));

// What an array pattern takes from an iterator ends when an assignment to it throws.
class Box {
  set x(v) {
    if (v > 1) throw new RangeError('no ' + v);
  }
}
const box = new Box();
for (const k of [1, 2]) {
  try {
    [box.x] = [k];
    console.log('kept', k);
  } catch (e) {
    console.log(e.name, e.message);
  }
}

// An object that only this function sees, changed on the way to a handler that reads it.
function risky(n, when) {
  if (n > 50) return risky(n - 1, when);
  if (n === when) throw new Error('risk ' + n);
  return n;
}
function ledger(n) {
  let total = 0;
  for (let i = 0; i < n; i++) {
    const o = { a: i, b: 0 };
    try {
      o.a += 10;
      risky(i, 1);
      o.b = o.a * 2;
      risky(i, 2);
      o.a = 1000;
      risky(i, 3);
      o.b += 5;
    } catch (e) {
      total += o.a * 3 + o.b * 7 + e.message.length;
    }
    total += o.a - o.b;
  }
  return total;
}
console.log(ledger(3), ledger(4), ledger(6));

// Loops that the compiler copies, with exceptions inside.
const letters = ['x', 'y', 'z'];
function caught(p, n) {
  let b = '';
  for (const k of letters) { n = (n + 1) % 3; try { b = p + p.slice(3, 7); if (n % 2 === 0) throw p; } catch (e) {} }
  return [b, n];
}
for (const [p, n] of [['', 0], ['par', 5], ['wide', 3]]) console.log(JSON.stringify(caught(p, n)));
function thrown(o, n) {
  let s = 0;
  for (let i = 0; i < n; i++) { s += o.x; try { if (i % 2) { o.x = 7; throw i; } } catch (e) { s += 100 * e; } }
  return s;
}
console.log(thrown({ x: 1 }, 5), thrown({ x: 2 }, 3));
