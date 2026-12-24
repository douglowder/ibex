// Objects that get their properties one by one, with something in between that would see the difference.
const seen = [], peek = () => { seen.push(typeof later + ':' + Object.keys(later).join('+')); };
const later = {}; later.a = 1; peek(); later.b = 2; peek(); later.c = later.a + later.b; peek(); console.log(seen.join(' '), later);
function turns(n) { const o = {}, list = []; for (let i = 0; i < n; i++) { o.x = i; list.push(o); } return [list.length, list[0] === list[n - 1], list[0].x]; }
console.log(turns(3), turns(1));
function twice(n) { const o = {}; o.n = n; const p = {}; o.p = p; o.p.c = 1; p.d = n + 1; o.e = 3; return [o, p === o.p, p.c]; }
console.log(twice(4), twice(5));
function nested(n) { const a = {}; a.b = {}; a.b.c = {}; a.b.c.d = n; a.b.e = a.b.c; a.f = a.b.e.d + 1; a.b.c.d = 'x'; return a; }
console.log(nested(1), nested(2.5));
function until(n) { let o = {}; do { o.k = n; o = { up: o }; } while (n-- > 0); return o; } console.log(JSON.stringify(until(3)));
// The same name added to objects of different shapes at one place in the program.
function tag(o, k) { if (k > 3) return tag(o, k - 1); o.extra = k; return o; }
const kinds = [{ a: 1 }, { a: 1, b: 2 }, { b: 'b' }, { c: [1] }, { a: 1 }, { a: 2, b: 3, c: 4 }, { d: null }, { a: 1, b: 2 }, { extra: 'had', z: 1 }];
for (let r = 0; r < 3; r++) for (const o of kinds.map((o) => ({ ...o }))) { const t = tag(o, r + 4); console.log(Object.keys(t).join(), JSON.stringify(t)); }
const add = (o, v) => { o.note = v; o.more = [v]; return o; }; for (let r = 0; r < 40; r++) { const o = r % 3 === 0 ? { x: r } : r % 3 === 1 ? { y: r, x: 1 } : { z: 'z' + r }; const t = add(o, r); if (t.note !== r || t.more[0] !== r || Object.keys(t).length !== (r % 3 === 1 ? 4 : 3)) console.log('wrong', r, t); }
