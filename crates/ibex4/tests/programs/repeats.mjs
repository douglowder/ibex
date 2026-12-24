// `repeat`, `padStart` and `padEnd`, up to lengths that no text can have.
const t = (f) => { try { return JSON.stringify(f()); } catch (e) { return `${e.name}: ${e.message}`; } };
const s = ['', 'a', 'ab', 'abc', 'é', 'ü€', '€', 'x'.repeat(20), 'hello world '];
for (const x of s) for (const n of [0, 1, 2, 3, 7, 40]) console.log(t(() => x.repeat(n)), t(() => x.padStart(n)), t(() => x.padEnd(n)));
for (const x of s) for (const y of s) for (const n of [0, 1, 2, 5, 30]) console.log(t(() => x.padStart(n, y)), t(() => x.padEnd(n, y)));
for (const n of [-1, 2.9, 0.5, NaN, Infinity, -0.5]) console.log(t(() => 'ab'.repeat(n)), t(() => 'ab'.padStart(n, 'xy')));
let k = -1; console.log(t(() => 'a'.repeat(k)), t(() => 'ab'.padEnd(k)));
for (const n of ['3', undefined, null, '-1']) console.log(t(() => 'ab'.repeat(n)), t(() => 'ab'.padStart(n, 7)), t(() => 'ab'.padEnd(5, n)));
let r = 'ab' + s[8] + s[7]; for (let i = 0; i < 4; i++) r += i; console.log(r.repeat(2), r.padStart(50, r), 'é'.repeat(3) + '€'.repeat(2));
const f = (v, w) => String(v).padStart(w, '0'); let o = ''; for (let i = 0; i < 200; i += 7) o += f(i, 5) + ' '.repeat(i % 5) + f(i, 2); console.log(o);
const size = (f) => { try { return f().length; } catch (e) { return `${e.name}: ${e.message}`; } };
for (const n of [2 ** 29, 2 ** 30, 2 ** 31, 2 ** 40, Infinity, -Infinity]) console.log(n, size(() => 'ab'.repeat(n)), size(() => ''.repeat(n)), size(() => 'ab'.padStart(n)), size(() => 'ab'.padStart(n, '')), size(() => 'ab'.padEnd(n, 'xy')));
