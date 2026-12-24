// Branches that do the same thing share their code. These look alike and mostly aren't.
const box = { a: 1, b: 2, c: 'three', d: 4.5, e: [1, 2, 3], f: [4, 5], g: null };
function pick(o, k) {
  switch (k) {
    case 0: return o.a + 1; case 1: return o.b + 1; case 2: return o.a + 1; case 3: return o.a + 2; case 4: return 1 + o.a; case 5: return o.a - 1;
    case 6: return o.d + 1; case 7: return o.c.length + 1; case 8: return o.c.length + 1; case 9: return o.b - o.a; case 10: return o.a - o.b; case 11: return o.a + 1;
    default: return o.b + 1;
  }
}
{ const out = []; for (let r = 0; r < 3; r++) for (let k = 0; k < 13; k++) out.push(pick(r === 1 ? { ...box, a: 10, d: 0.25 } : box, k)); console.log(out.join()); }

// Loops: the same, with another step, start, end, array, order of operations, or value carried round.
function sum(o, k) {
  let s = 0;
  switch (k) {
    case 0: for (let i = 0; i < o.e.length; i++) s += o.e[i]; break;
    case 1: for (let i = 0; i < o.f.length; i++) s += o.f[i]; break;
    case 2: for (let i = 0; i < o.e.length; i++) s += o.e[i]; break;
    case 3: for (let i = 1; i < o.e.length; i++) s += o.e[i]; break;
    case 4: for (let i = 0; i < o.e.length; i += 2) s += o.e[i]; break;
    case 5: for (let i = 0; i < o.e.length; i++) s -= o.e[i]; break;
    case 6: for (let i = 0; i < o.e.length; i++) s = o.e[i] - s; break;
    case 7: for (let i = 0; i < o.e.length; i++) s = s * 2 + o.e[i]; break;
    case 8: for (let i = 0; i < o.e.length; i++) s = s * 3 + o.e[i]; break;
    case 9: for (let i = 0; i < o.e.length; i++) { s += o.e[i]; if (s > 2) break; } break;
    case 10: for (let i = 0; i < o.e.length; i++) { if (s > 2) break; s += o.e[i]; } break;
    case 11: for (let i = 0; i < o.e.length; i++) { s += o.e[i]; if (s > 3) break; } break;
  }
  return s;
}
{ const out = []; for (let k = 0; k < 13; k++) out.push(sum(box, k)); console.log(out.join()); }

// Two values that swap places, and ends that meet with different values.
function swap(k, x, y) { let a, b; if (k === 1) { a = x * 2; b = y * 2; } else if (k === 2) { a = y * 2; b = x * 2; } else if (k === 3) { a = x * 2; b = x * 2; } else { b = x * 2; a = y * 2; } return a * 100 + b; }
console.log(swap(1, 3, 4), swap(2, 3, 4), swap(3, 3, 4), swap(4, 3, 4));
function flip(k, x) { let r = 0; if (k & 1) r = x > 3 ? 1 : 2; else r = x > 3 ? 2 : 1; if (k & 2) { if (x > 5) r += 10; else r += 20; } else { if (x > 5) r += 20; else r += 10; } return r; }
console.log([0, 1, 2, 3].flatMap((k) => [2, 4, 6].map((x) => flip(k, x))).join());

// Writes, calls, what they return, and errors that are caught in different places.
const log = []; const note = (x) => { log.push(x); return log.length; };
function act(o, k) { switch (k) { case 0: o.a = 5; note('x'); return o.a; case 1: o.b = 5; note('x'); return o.b; case 2: o.a = 5; note('x'); return o.a; case 3: note('x'); o.a = 5; return o.a; case 4: o.a = 5; note('y'); return o.a; default: return note('z'); } }
{ const out = []; for (let k = 0; k < 6; k++) { const o = { a: k, b: -k }; out.push([act(o, k), o.a, o.b].join('/')); } console.log(out.join(), log.join('')); }
function guard(k, x) { let w = 'none'; try { if (k === 0) { try { return x.a.length; } catch { w = 'in'; } } else if (k === 1) { try { return x.a.length; } catch { w = 'IN'; } } else return x.a.length; } catch { w = 'out'; } return w; }
console.log([0, 1, 2].flatMap((k) => [guard(k, { a: 'abc' }), guard(k, { a: null })]).join());

// Values read in different ways that only look the same: a whole number, a fraction, a string, true and nothing.
const mixed = [{ t: 'n', v: 7 }, { t: 'f', v: 0.5 }, { t: 's', v: 'seven' }, { t: 'b', v: true }, { t: 'z', v: null }, { t: 'l', v: [1, 2] }];
function show(m) { switch (m.t) { case 'n': return m.v + 1; case 'f': return m.v + 1; case 's': return m.v.length; case 'l': return m.v.length; case 'b': return m.v ? 1 : 0; case 'z': return m.v === null ? 1 : 0; } }
{ let s = ''; for (let r = 0; r < 4; r++) for (const m of mixed) s += show(m) + ' '; console.log(s); }

// The kind of tree a compiler walks, checked against a version that does nothing alike.
const leaf = (i) => (i % 3 === 0 ? { type: 'Ident', at: i, name: 'v' + i } : i % 3 === 1 ? { type: 'Num', at: i, value: i / 4 } : { type: 'Str', at: i, value: 's' + i * 7 });
function make(d, i) { if (d === 0) return leaf(i); switch (i % 6) { case 0: return { type: 'Block', at: i, body: [make(d - 1, i + 1), make(d - 1, i + 2)] }; case 1: return { type: 'Array', at: i, items: [make(d - 1, i + 3)] }; case 2: return { type: 'Bin', at: i, left: make(d - 1, i + 1), right: make(d - 1, i + 5) }; case 3: return { type: 'Member', at: i, object: make(d - 1, i + 2), property: leaf(i) }; case 4: return { type: 'Return', at: i, arg: make(d - 1, i + 4) }; default: return { type: 'Not', at: i, arg: make(d - 1, i + 1) }; } }
const list = (a) => { let s = 0; for (let i = 0; i < a.length; i++) s += walk(a[i]); return s; };
function walk(n) { const s = n.at; switch (n.type) { case 'Ident': return s + n.name.length; case 'Str': return s + n.value.length; case 'Num': return s + n.value; case 'Block': return s + list(n.body); case 'Array': return s + list(n.items); case 'Bin': return s + walk(n.left) + walk(n.right); case 'Member': return s + walk(n.object) + walk(n.property); case 'Return': return s + walk(n.arg); case 'Not': return s + walk(n.arg); } return -1; }
function slow(n) { let s = n.at; for (const [k, v] of Object.entries(n)) if (k !== 'at' && k !== 'type') s += typeof v === 'string' ? v.length : typeof v === 'number' ? v : Array.isArray(v) ? v.map(slow).reduce((a, b) => a + b, 0) : slow(v); return s; }
{ let a = 0, b = 0; for (let i = 0; i < 40; i++) { const t = make(5, i); a += walk(t); b += slow(t); } console.log(a, a === b); }
// Nothing differs but which value is returned, or whether an error is caught. Calling themselves keeps these whole.
function which(k, x) { if (k > 9) return which(k - 10, x + 1); const p = x * 3.5, q = x * 7.5, r = x * 11.5; switch (k) { case 0: return p; case 1: return q; case 2: return r; case 3: return p; case 4: return p + 1; default: return q; } }
console.log([0, 1, 2, 3, 4, 5, 21].map((k) => which(k, 2)).join());
const len = (x) => x.a.length;
function once(c, x, n) { if (n > 0) return once(!c, x, n - 1); for (;;) { try { if (c) { x.n = len(x); break; } } catch { return 'caught'; } x.n = len(x); break; } return x.n + 1; }
function tried(c, x) { try { return once(c, x, 2) + once(!c, x, 1); } catch { return 'thrown'; } }
console.log(tried(true, { a: 'ab', n: 0 }), tried(false, { a: 'abc', n: 0 }), tried(true, { a: null, n: 0 }), tried(false, { a: null, n: 0 }));
console.log([true, false].map((c) => { try { return once(c, { a: null, n: 0 }, 0); } catch { return 'thrown'; } }).join());
