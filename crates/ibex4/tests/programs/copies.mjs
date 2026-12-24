// Objects that the runtime puts together, next to literals with the same properties.
const from = [{ a: 1, b: 2 }, { b: 3, a: 4 }, { a: 5, b: 6, z: 7 }];
const copies = from.map((o) => { const { a, ...r } = o; return r; });
const lit = { b: 10 }; for (const o of [...copies, lit]) console.log(o.b, o.z, 'z' in o, o);
const wide = from.map((o) => ({ ...o, c: o.a })); const plain = { a: 0, b: 0, c: 0, tag: 't' };
for (const o of [plain, ...wide]) console.log(o.a, o.b, o.c, o.tag, o.z);
function area(o) { switch (o.kind) { case 'sq': return o.s * o.s; case 'ci': return o.r * 3; case 're': return o.w * o.h; default: return -1; } }
const shapes = [{ kind: 'sq', s: 2 }, { kind: 'ci', r: 3 }, { kind: 're', w: 4, h: 5 }];
const again = shapes.map((o) => ({ ...o })); const moved = shapes.map((o) => ({ ...o, x: 1 }));
console.log(shapes.map(area), again.map(area), moved.map(area), Object.assign({}, shapes[0], { s: 9 }).s);
const base = { run() { return 'base'; } }, other = { run() { return 'other'; } }, mixed = { ...other, extra: 1 };
for (const o of [base, other, mixed, { ...base, ...other }, { ...(Math.random() < 2 ? base : other) }]) console.log(o.run());
class P { constructor(x) { this.x = x; } get() { return this.x; } } class Q { constructor(x) { this.x = x; } get() { return -this.x; } }
const q = new Q(3); q.note = 'later'; for (const o of [new P(1), q, new Q(2)]) console.log(o.get(), o.note);
for (const o of [{ a: 1, b: 2 }, { b: 3, a: 4 }]) { const { a, ...r } = o; console.log([r, { c: a }].map((x) => x.b), [{ c: a }, r].map((x) => 'b' in x)); }
const key = 'dyn', built = { x: 1, [key]: 2, y: 3, ...{ w: 4 } }; console.log([built, { q: 1 }].map((x) => x.y), [built, { q: 1 }].map((x) => x.w), [built, { q: 1 }].map((x) => x.dyn));
function put(n) { const o = { n, ...(n > 1 ? { m: n } : null), last: n * 2 }; return o; } console.log([put(1), put(2), { z: 0 }].map((x) => x.last), [put(1), put(2), { z: 0 }].map((x) => x.m));
