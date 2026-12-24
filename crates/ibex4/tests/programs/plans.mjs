// Copies that remember how the last one was made: many shapes, a setter, and old objects that get young values.
let bad = 0; for (let r = 0; r < 2; r++) for (let i = 0; i < 700; i++) { const o = { ['p' + i]: i, [`q${i % 7}`]: -i }, c = { ...o }, k = Object.keys(c); if (k.length !== 2 || k[0] !== 'p' + i || c['p' + i] !== i || c[`q${i % 7}`] !== -i) bad++; } console.log(bad);
let calls = 0; class Twice { set a(v) { calls++; Object.defineProperty(this, 'a', { value: v * 2, writable: true, enumerable: true, configurable: true }); } }
for (let i = 0; i < 4; i++) console.log(Object.assign(new Twice(), { a: i }).a, calls);
// Few large arrays fill the space for young objects as well as many small ones do.
const junk = []; const churn = () => { for (let i = 0; i < 1200; i++) junk[i % 8] = new Array(900).fill(i + 0.5); };
const olds = Array.from({ length: 60 }, (_, i) => ({ i })); churn(); churn();
for (const o of olds) { churn.last = o.i; Object.assign(o, { text: 'v' + o.i, list: [o.i, 'w' + o.i] }); for (let k = 0; k < 12; k++) junk[k] = { k, u: [k, k, k, k] }; }
junk.length = 0; churn(); churn(); console.log(olds.filter((o) => o.text !== 'v' + o.i || o.list[0] !== o.i || o.list[1] !== 'w' + o.i).length);
