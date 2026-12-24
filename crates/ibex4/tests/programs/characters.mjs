// Single characters: every way to get one, and every way to compare it. Strings of one byte or none exist once each.
const show = (...a) => console.log(...a);
const wide = 'aé€😀b'; // one and two bytes for each character, and a pair
const texts = ['', 'a', 'z', 'é', '€', '\u0100', '\0', 'ab', 'aé', 'a€', ' ', '0', '9', 'aaaaaaaa', 'aaaaaaab', 'aaaaaaaaa', '€€€€', '€€€€€'];
// Made at run time in many ways, so that nothing about them is known when this is compiled.
const again = (s) => [
  s, s + '', '' + s, `${s}`, s.slice(0), s.substring(0, s.length), ('x' + s).slice(1), (s + 'yy').slice(0, s.length), (s + '€').slice(0, -1), s.split('').join(''),
  [...s].join(''), s.replace(/$/, ''), JSON.parse(JSON.stringify(s)), String(s), s.concat(), s.repeat(1), ('  ' + s + '|').split('|')[0].slice(2), Array.from(s).reduce((a, c) => a + c, ''),
  s.padEnd(s.length), s.trimEnd() === s ? s.trimEnd() : s, Object.keys({ [s]: 1 })[0], new Map([[s, 1]]).keys().next().value, s.at(0) === undefined ? s : s.at(0) + s.slice(1),
];
let bad = 0;
for (const s of texts) for (const t of texts) for (const a of again(s)) for (const b of again(t)) {
  const same = s.length === t.length && [...Array(s.length).keys()].every((i) => s.charCodeAt(i) === t.charCodeAt(i));
  if ((a === b) !== same || (a !== b) === same || (a == b) !== same) { bad++; show('differ', [s, t, a, b]); }
  if ((a < b) !== (s < t) || (a <= b) !== !(a > b) || (a > b) !== (t < s)) { bad++; show('order', [s, t, a, b]); }
}
for (const s of texts) for (const a of again(s)) {
  if (!!a !== (s.length > 0) || (a ? 1 : 2) !== (s.length ? 1 : 2) || (a || 'none') !== (s === '' ? 'none' : s)) { bad++; show('truth', [s, a]); }
}
show(bad);

// Each character of a string against constants, in and out of bounds.
const kind = (c) => {
  if (c === undefined) return 'end';
  if (c === ' ' || c === '\t' || c === '\n') return 'space';
  if (c >= '0' && c <= '9') return 'digit';
  if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c === '_') return 'letter';
  if (c === '€') return 'euro';
  if (c > '\xff') return 'wide';
  return 'other';
};
const look = (s) => { const out = []; for (let i = -1; i <= s.length; i++) out.push(kind(s[i])); return out.join(' '); };
show(look('a1 _\n~'), '|', look(wide), '|', look(''), '|', look('Z9z0é€\u0100'));
const pick = (s, i) => {
  switch (s[i]) {
    case 'a': return 1;
    case 'b': return 2;
    case 'c': case 'd': return 3;
    case '€': return 4;
    case '': return 5;
    case 'ab': return 6;
    case undefined: return 7;
    default: return 8;
  }
};
for (const s of ['abcde€é', '€abcd', '', 'dcba']) show([...Array(s.length + 2).keys()].map((i) => pick(s, i - 1)).join());
const whole = (s) => { switch (s) { case 'a': return 'A'; case 'b': return 'B'; case '': return 'none'; case 'é': return 'É'; case '€': return 'EUR'; case 'if': return 'IF'; case 'b2': return 'B2'; } return '?'; };
show(texts.concat(['if', 'b', 'b2', 'i', 'f']).map((s) => again(s).map(whole)).map((l) => (l.every((x) => x === l[0]) ? l[0] : l)).join());

// Characters that go through functions, loops, fields and arrays.
const src = 'let x1 = "a b" + \'€\'; // é\n  y = [1, 22, 333]';
let at = 0;
const peek = () => src[at], next = () => src[at++], done = () => at >= src.length;
const tokens = [];
while (!done()) {
  let c = next();
  while (c === ' ' || c === '\n') c = next();
  if (c === undefined) break;
  if (c === '"' || c === "'") { let s = ''; while (peek() !== c) s += next(); at++; tokens.push(['text', s]); continue; }
  if (c === '/' && peek() === '/') { while (!done() && peek() !== '\n') at++; continue; }
  if (c >= '0' && c <= '9') { let n = c; while (peek() >= '0' && peek() <= '9') n += next(); tokens.push(['number', Number(n)]); continue; }
  if (/\w/.test(c)) { let n = c; while (!done() && /\w/.test(peek())) n += next(); tokens.push(['name', n]); continue; }
  tokens.push(['mark', c]);
}
show(JSON.stringify(tokens));
class Reader { constructor(s) { this.s = s; this.i = 0; this.c = s[0]; } step() { this.i++; this.c = this.s[this.i]; return this; } count(x) { let n = 0; while (this.c !== undefined) { if (this.c === x) n++; this.step(); } return n; } }
show(new Reader('banana').count('a'), new Reader('b€n€').count('€'), new Reader('').count(''), new Reader('aé😀').count('\ud83d'));
const last = (s) => { let c = ''; for (const x of s) c = x; return c; };
show(last('abc') === 'c', last('ab€') === '€', last('a😀') === '😀', last('') === '', last('é').length, last('a😀').length);

// The same characters at two places.
const alike = (a, b) => { let n = 0; for (let i = 0; i < 6; i++) for (let j = 0; j < 6; j++) if (a[i] === b[j]) n++; return n; };
show(alike('abcabc', 'cba'), alike('€b€', 'a€'), alike('é', 'é'), alike('', ''), alike('abc', '€€€'), alike('é\u0101', '\u0101é'));
const mixed = ['a', 1, undefined, null, '€', '', 0, NaN, -0, true, 'ab', 1.5, '1'];
show(mixed.map((x) => mixed.map((y) => +(x === y)).join('')).join(' '));
show(mixed.map((x) => mixed.map((y) => +(x == y)).join('')).join(' '));
show(mixed.map((x) => [x === 'a', x === '€', x === '', x === 'ab', x === 1, x === 0, x === undefined, x < '1', x >= 'a'].map(Number).join('')).join(' '), mixed.map((x) => (x ? 1 : 0)).join(''));

// Names of one character or none.
const o = { '': 1, a: 2, '€': 3, b: 4 };
show(o[''], o[wide[0]], o[wide[2]], o[src[100] ?? ''], ''.length, Object.keys(o).map((k) => k.length).join(), '' in o, delete o[''], '' in o, JSON.stringify(o));
const counts = {};
for (const c of 'hello wörld€€') counts[c] = (counts[c] || 0) + 1;
show(counts, 'x'.charAt(0) === 'x', 'x'.charAt(1) === '', 'x'.charAt(5).length, '€'.charAt(0) === '€');
let grown = ''; for (let i = 0; i < 1; i++) grown += 'q'; show(grown === 'q', grown === 'qq', grown.length);
let none = ''; for (let i = 0; i < 3; i++) none += ''; show(none === '', !none, none.length, [none].includes(''), new Set(['', none]).size);

// Searching, with every length up to a few blocks of sixteen.
const by = (s, x, i) => { for (let k = Math.max(0, i); k + x.length <= s.length; k++) if (s.slice(k, k + x.length) === x) return k; return -1; };
let wrong = 0;
for (const pad of ['.', '€']) for (let n = 0; n < 40; n++) for (const x of ['', 'a', 'é', '€', 'ab', 'ba', '..', 'a€']) {
  for (const s of [pad.repeat(n), pad.repeat(n) + 'a', pad.repeat(n) + 'ab', 'a' + pad.repeat(n), pad.repeat(n) + 'ab' + pad.repeat(7) + 'é', pad.repeat(n >> 1) + 'a€' + pad.repeat(n)]) {
    const w = by(s, x, 0);
    if (s.indexOf(x) !== (x === '' ? 0 : w) || s.includes(x) !== (x === '' || w >= 0) || s.startsWith(x) !== (s.slice(0, x.length) === x) || s.endsWith(x) !== (x === '' || s.slice(-x.length) === x && x.length <= s.length)) { wrong++; show('search', [s, x, s.indexOf(x), w]); }
    for (const i of [-1, 1, 15, 16, 17, 100]) if (s.indexOf(x, i) !== (x === '' ? Math.min(Math.max(i, 0), s.length) : by(s, x, i)) || s.includes(x, i) !== (x === '' || by(s, x, i) >= 0)) { wrong++; show('from', [s, x, i, s.indexOf(x, i)]); }
  }
}
show(wrong, 'undefined'.indexOf(src[1000]), 'a undefined'.includes(src[1000]), 'undefined'.startsWith(src[-1]), 'x'.endsWith(src[1000]), ('ab'.repeat(40) + 'c').indexOf('c'), ('ab'.repeat(40) + '€').indexOf('€'));
