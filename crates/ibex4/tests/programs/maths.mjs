// `Math` functions with missing and odd arguments.
let seed = 5; const rnd = () => { seed = (seed * 16807) % 2147483647; return (seed / 2147483647 - 0.5) * 10 ** (seed % 12 - 6); };
let s = '';
for (let i = 0; i < 3000; i++) { const a = rnd(), b = rnd(), c = rnd(), d = rnd(); s = Math.hypot(a, b, c) + ' ' + Math.hypot(a, b, c, d) + ' ' + Math.hypot(...[a, b, c, d, a]); if (i % 100 === 0) console.log(s); }
let h = 0; for (let i = 0; i < 100000; i++) { const x = Math.hypot(rnd(), rnd(), rnd()); h = (h * 31 + (x * 1e6) % 1000003) % 1000003; } console.log(h);
console.log(Math.hypot(), Math.hypot(-3), Math.hypot(3, 4), Math.hypot(NaN, Infinity), Math.hypot(1, NaN, -Infinity), Math.hypot(1, NaN, 2), Math.hypot(0, -0, 0), Math.hypot('3', [4]), Math.hypot(undefined, 1));
const list = [3, -4.5, 0, -0, NaN, 1e300, -Infinity, undefined, null, '7', true, [5]];
for (const x of list) console.log(Math.sign(x), Object.is(Math.sign(x), -0), Math.max(x, 2), Math.min(x, 2), Math.max(1, x), Object.is(Math.max(-0, x), -0), Object.is(Math.min(0, x), -0), Math.atan2(x, 2), Math.clz32(x), Math.fround(x), Math.log1p(x), Math.sinh(x));
const t = [[1, 2], [3]]; console.log(Math.max(t[1][1], 4), Math.max(t[0][1], t[1][0]), Math.min(t[0][5], 1), Math.max({ valueOf() { console.log('one'); return 5; } }, { valueOf() { console.log('two'); return 7; } }));
try { Math.max(1, { valueOf() { throw new Error('no'); } }, { valueOf() { console.log('never'); return 7; } }); } catch (e) { console.log(e.message); }
