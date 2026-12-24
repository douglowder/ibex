// Copies of built-in objects with properties of their own, and the names of text.
const m = new Map([[1, 2]]); m.a = 1; m.b = 'x'; Object.defineProperty(m, 'hid', { value: 9 }); const s = new Set(); s.z = [1]; const r = /x/; r.note = 'n'; const f = (x) => x; f.k = 5;
const p = Promise.resolve(1); p.tag = 't'; const e = new Error('m'); e.code = 7;
for (const x of [m, s, r, f, p, e, { o: 1 }]) { const { a = 'dflt', ...rest } = x; console.log({ ...x }, a, rest, Object.assign({ first: 1 }, x), Object.keys(x)); }
const names = (x) => { let all = ''; for (const k in x) all += k + ','; return all; }; for (const x of ['text', '', 5, true, null, undefined, { a: 1, b: 2 }, [7, 8], m, f, 'é…']) console.log(names(x));
let n = 0; for (const i in 'abc') n += +i; console.log(n); const only = (t) => { const out = []; for (const i in t) out.push(t[i]); return out.join('-'); }; console.log(only('hello'), only('x'));
const gone = (o) => { const out = []; for (const k in o) { out.push(k); delete o.b; } return out.join(); }; console.log(gone({ a: 1, b: 2, c: 3 })); for (const x of ['ab', { a: 1, b: 2, c: 3 }]) { const out = []; for (const k in x) { out.push(k); if (typeof x === 'object') delete x.b; } console.log(out.join()); }
console.log({ ...'' }, { ...5, ...null, ...undefined, ...true });
