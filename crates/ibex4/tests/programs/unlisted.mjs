// Properties that aren't listed, and copies of objects that have such.
const o = { a: 1 }; Object.defineProperty(o, 'h', { value: 5 }); const c = { ...o }; console.log(c, c.h, Object.keys(c)); const { a, ...r } = o; console.log(r, r.h);
const p = { a: 1, h: 2 }; Object.defineProperty(p, 'h', { enumerable: false }); const d = { ...p }; console.log(d, d.h, Object.keys(p), JSON.stringify(p), p.h); for (const k in p) console.log(k);
console.log(Object.entries(p), Object.values(p), Object.assign({}, p).h);
