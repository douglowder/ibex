// Replacing with a function: every kind of pattern and text, and what the function is given.
const show = (...a) => a.map(x => x === undefined ? '?' : JSON.stringify(x)).join(' ');
const texts = ['', 'a', 'abc abc', 'a1b22c333', '2024-01-31 and 1999-12-24', 'x', 'aXbXc', 'über größer', 'ab€cd€ef', '😀 a😀', 'ab'.repeat(300), '  lead and trail  '];
const patterns = [/[a-z]/g, /[a-z]/, /b/g, /(\d+)-(\d+)-(\d+)/g, /(\d+)-(\d+)-(\d+)/, /(a)|(b)|(c)/g, /(?:)/g, /$/, /^/g, /(x)?/g, /\d+/g, /[^a-z]/gi, /(\w)(\w)/g, /a(?=b)/g, /(?<=a)b/g, /€/g, /[€ü]/g, /(.)\1?/g, /\s+/g, /^\s+|\s+$/g, /./gu, /./gs, /(a)(b)?(c)?(d)?/g, /b{2,3}|a{2}/g, /ab|c/g, /c|ab/g, /(b|ca)( ?)/g, /a|bc|/g, /\b/g, /[0-9]{2}/g];
let n = 0, h = 7;
const add = t => { n++; for (let i = 0; i < t.length; i++) h = Math.imul(h, 31) + t.charCodeAt(i) | 0; };
for (const t of texts) for (const p of patterns) { p.lastIndex = 0; add(t.replace(p, (...a) => '<' + show(...a.slice(0, -1)) + '>')); }
console.log(n, h);
const T = 'The quick brown fox, 12 times 3.5 over 2024-01-31; a €uro and 1,234 more';
const W = 'Größe 12€, 3.5€ — 2024-01-31';
for (const s of [T, W, '']) {
  console.log(s.replace(/[a-z]/g, c => String.fromCharCode(97 + (c.charCodeAt(0) - 97 + 13) % 26)));
  console.log(s.replace(/[aeiou]/gi, c => c.toUpperCase()));
  console.log(s.replace(/\d+/g, d => d * 2));
  console.log(s.replace(/\d+/g, (d, at) => `${d}@${at}`));
  console.log(s.replace(/(\d+)-(\d+)-(\d+)/g, (all, y, m, d) => `${d}.${m}.${y}`));
  console.log(s.replace(/(\d+)(\.\d+)?/g, (all, a, b) => b === undefined ? `[${a}]` : `{${a}|${b}}`));
  console.log(s.replace(/(\w+) (\w+)/, (all, a, b) => b + ' ' + a));
  console.log(s.replace(/\w+/g, (w, at, whole) => at + w.length === whole.length ? w + '.' : w[0].toUpperCase() + w.slice(1)));
  console.log(s.replaceAll(/o/g, () => '0'));
  console.log(s.replace(/q/, () => undefined), s.replace(/q/, () => null), s.replace(/q/, () => 5));
}
const sticky = /[a-z]/y;
for (const at of [0, 1, 4, 100, -1, NaN, 2.7]) { sticky.lastIndex = at; console.log(at, 'abc def'.replace(sticky, c => c.toUpperCase()), sticky.lastIndex); }
const both = /[a-z]/gy;
both.lastIndex = 5;
console.log('abc def'.replace(both, c => c.toUpperCase()), both.lastIndex);
const g = /o/g;
g.lastIndex = 9;
console.log('foo boo'.replace(g, () => { g.lastIndex = 3; return '0'; }), g.lastIndex);
// The function uses patterns itself, or throws.
console.log('a1 b2 c3'.replace(/[a-z]\d/g, x => x.replace(/\d/, d => d + d).replace(/[a-z]/, l => l + l)));
let seen = 0;
try { 'abcabc'.replace(/b/g, () => { if (++seen === 2) throw new Error('second'); return 'x'; }); } catch (e) { console.log(e.message, seen); }
const known = { a: 1, b: 2 };
console.log('{a} and {b} and {c}'.replace(/\{(\w+)\}/g, (all, k) => known[k] ?? all));
console.log('one-two-three'.replace(/-([a-z])/g, (_, c) => c.toUpperCase()), 'oneTwoThree'.replace(/[A-Z]/g, c => '-' + c.toLowerCase()));
console.log('<a href="x">&</a>'.replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]));
const any = [/a/g, /(b)/g, /[^c]/][seen - 1];
console.log('abcabc'.replace(any, (...a) => a.length));
let long = '';
for (let i = 0; i < 3000; i++) long += i % 7 ? 'xy' : 'z' + i;
console.log(long.replace(/z(\d+)/g, (all, d) => d % 2 ? '!' : all).length, long.replace(/[xy]/g, c => c === 'x' ? 'long piece of text ' : '').length);
// Ways through a pattern that aren't equally long, in a call that names the pattern.
for (const s of ['abcab cab', 'cc ab', 'bbb', '']) console.log(s.replace(/ab|c/g, m => `<${m}>`), s.replace(/c|ab/g, (m, at) => m + at), s.replace(/(?:ab|c) ?/g, m => m.length), s.replace(/a|bc|/g, m => `[${m}]`), s.replace(/[ab]{2}|c/g, m => m.length), s.replace(/(ab)|(c)/g, (m, x, y) => x ? 'X' : y), s.replace(/b{1,2}/g, m => m.length), s.replace(/(?:bc|ab)c?/, m => `{${m}}`));
