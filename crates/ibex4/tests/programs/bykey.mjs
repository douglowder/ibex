// Arrays that are read under a name only the running program knows, so they could be anything that objects inherit. Every
// call has its own array and its own way of reading it: arrays that share a function are all stored alike.
const name = (i) => 'k' + (i & 7);
{ const o = {}; for (let i = 0; i < 3; i++) o[name(i)] = [{ s: 2 }, { s: 1 }, { s: 3 }]; const r = o[name(1)].toSorted((p, q) => p.s - q.s); console.log(r[0].s, r[1].s, r[2].s, r.length, o[name(1)][0].s); }
{ const o = {}; for (let i = 0; i < 3; i++) o[name(i)] = [3, 1, 2]; const r = o[name(1)].toSorted(); console.log(r[0] + r[1] * 10, r[2]); }
{ const o = {}; for (let i = 0; i < 3; i++) o[name(i)] = ['b', 'a', 'cc']; const r = o[name(1)].toReversed(); console.log(r[0] + r[1], r[2]); }
{ const o = {}; for (let i = 0; i < 3; i++) o[name(i)] = [[{ s: 1 }], [{ s: 2 }, { s: 3 }]]; const r = o[name(1)].flat(); console.log(r[0].s, r[2].s, r.length); }
{ const o = {}; for (let i = 0; i < 3; i++) o[name(i)] = [[1, 2], [3]]; const r = o[name(1)].flat(name(1).length); console.log(r[0] + r[2], r.length); }
{ const o = {}; for (let i = 0; i < 3; i++) o[name(i)] = [{ s: 4 }, { s: 5 }]; const r = o[name(1)].flatMap((x) => [x, x]); console.log(r[1].s, r[3].s, r.length); }
{ const o = {}; for (let i = 0; i < 3; i++) o[name(i)] = [1, 2, 3]; const r = o[name(1)].flatMap((x, i) => ({ s: i * x })); console.log(r[1].s, r[2].s); }
{ const o = {}; for (let i = 0; i < 3; i++) o[name(i)] = [{ s: 2 }, , { s: 3 }]; const r = o[name(1)].map((x) => x); console.log(r[0].s, 1 in r, r[2].s, r.map((x) => x.s).length); }
{ const o = {}; for (let i = 0; i < 3; i++) o[name(i)] = [{ s: 2 }, { s: 1 }, { s: 3 }]; const a = o[name(1)], r = a.copyWithin(0, 1); console.log(r[0].s, r[1].s, r === a, a.sort((p, q) => q.s - p.s)[0].s, a.findLast((x) => x.s < 3).s); }
{ const o = {}; for (let i = 0; i < 3; i++) o[name(i)] = [2.5, 0.5, 1.5]; const a = o[name(1)]; console.log(a.reduceRight((p, q) => p * 2 + q), a.reduceRight((p, q) => p + q, 'x'), a.findLastIndex((x) => x > 2), a.with(1, 9)[1], a.toSpliced(0, 1)[0]); }
{ const all = [{ r: 'x', s: 2 }, { r: 'y', s: 9 }, { r: 'x', s: 1 }], by = Object.groupBy(all, (x) => x.r); for (const k of Object.keys(by).sort()) { const r = by[k].toSorted((p, q) => p.s - q.s); console.log(k, r[0].s, r.at(-1).s, r.length); } }
// The same methods on something that may also be an object which only borrows them.
const pick = (i, a, b) => (i < 1 ? a : b);
for (let i = 0; i < 2; i++) { const a = pick(i, [{ s: 2 }, { s: 1 }], { toSorted: [].toSorted, length: 2, 0: { s: 8 }, 1: { s: 7 } }), r = a.toSorted((p, q) => p.s - q.s); console.log(r[0].s, r[1].s, r.length); }
for (let i = 0; i < 2; i++) { const a = pick(i, ['b', 'a'], { toReversed: [].toReversed, length: 2, 0: 'x', 1: 'y' }), r = a.toReversed(); console.log(r[0] + r[1]); }
for (let i = 0; i < 2; i++) { const a = pick(i, [[1], [2, 3]], { flat: [].flat, length: 2, 0: [4], 1: 5 }), r = a.flat(); console.log(r[0] + r[1], r.length); }
