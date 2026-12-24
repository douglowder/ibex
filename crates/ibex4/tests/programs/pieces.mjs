// Parts of long texts that become parts of others: the front, the middle and the end, narrow and wide, with nothing or
// a lot around them, looked at in every way afterwards.
let n = 0, h = 7;
const add = t => { n++; h = Math.imul(h, 31) + t.length | 0; for (let i = 0; i < t.length; i++) h = Math.imul(h, 31) + t.charCodeAt(i) | 0; };
const base = Array.from({ length: 700 }, (_, i) => String.fromCharCode(97 + i * 7 % 26)).join('');
const wide = Array.from({ length: 700 }, (_, i) => i % 50 === 49 ? '€' : String.fromCharCode(97 + i * 5 % 26)).join('');
const late = 'x'.repeat(400) + '€' + 'y'.repeat(300);
const places = [0, 1, 5, 100, 127, 128, 129, 350, 400, 401, 572, 573, 699, 700, 900, -1, -128, -300, NaN];
const looks = [t => t, t => t.indexOf('zz') + '', t => t.slice(3), t => t.split('a').length + '', t => /q(.)/.exec(t)?.[1] ?? '-', t => t.toUpperCase(), t => t.at(-1) + t.at(-2), t => t + t.length, t => t.replace(/[aeiou]/g, ''), t => t.endsWith('b') + '', t => new Map([[t, t]]).get(t), t => ({ [t]: 'k' })[t], t => (t === base) + '', t => (t < base) + '', t => [...t].length + '', t => t.lastIndexOf('b') + '', t => JSON.stringify(t), t => (t === t.split('').join('')) + '', t => [t].concat(t.split('')).slice(1).join('') === t ? 'y' : 'n', t => `${/[a-z]+$/.exec(t)?.[0].length}`];
let k = 0;
for (const s of [base, wide, late, base.slice(100), wide.slice(80)]) for (const i of places) for (const j of places) {
  const look = looks[k++ % looks.length], empty = i === 5 ? '' : k % 3 ? '-' : '';
  add(look(s.slice(0, i) + empty + s.slice(j)));
  add(look(s.slice(i, j) + empty));
  add(look(empty + s.slice(i, j)));
  add(look(`${empty}${s.slice(i, j)}${empty}`));
  add(look(`${s.slice(0, i)}${empty}${s.slice(i, j)}${empty}${s.slice(j)}`));
  add(look(s.slice(i, j) + s.slice(j, i)));
  add(look(s.substring(i, j) + empty + k));
}
console.log(n, h);
// A part of a text that is also needed on its own.
const parts = [];
for (const s of [base, wide, late]) for (let i = 0; i < 400; i += 57) {
  const x = s.slice(i, i + 250), y = s.slice(3, 300 + i) + '!';
  parts.push(x + '-' + i, x.match(/[a-c]+$/)?.[0] ?? '-', /x{1,300}$/.test(x) + '', y, s.slice(i, 420) + '-' + base.slice(i, 420) === s.slice(i, 420).split('').join('') + '-' + base.slice(i, 420) ? 'y' : 'n');
}
add(parts.join('|'));
console.log(n, h, new Set(parts).size);
// Again and again.
let text = '';
for (let i = 0; i < 3000; i++) {
  const at = i * 7919 % (text.length + 1);
  text = i % 4 === 3 ? text.slice(0, at) + text.slice(at + 5) : text.slice(0, at) + (i % 100 === 99 ? '€' : 'word' + i) + text.slice(at);
  if (i % 500 === 0) add(text);
}
add(text);
console.log(n, h, text.length);
// What is left alone afterwards.
const kept = [], none = ['', '-'][kept.length];
// The original goes on like the part, or is only wide elsewhere.
const runs = 'x'.repeat(300) + '1'.repeat(300) + 'x'.repeat(300), narrow = 'abc'.repeat(200), mixed = '€' + narrow, before = narrow + '€';
for (let i = 0; i < 9; i++) {
  const a = runs.slice(i, 200 + i) + none, b = none + runs.slice(310, 480 + i), c = `${none}${runs.slice(i, 250)}${none}`, d = runs.slice(700 + i) + none;
  console.log(a.match(/x+/)[0].length, b.match(/\d+/)[0].length, c.match(/x*/)[0].length, /x+$/.exec(d)[0].length, b.slice(-3) * 2, a.length + b.length + c.length + d.length);
  const e = mixed.slice(1 + 3 * i) + none, f = none + mixed.slice(1, 601 - 3 * i), g = before.slice(3 * i, 600) + none, h = narrow.slice(3 * i), all = [e, f, g];
  console.log(all.map(t => [t === h, new Map([[h, i]]).get(t), new Map([[t, i]]).get(h), new Set([h, t]).size, ({ [h]: i })[t], t < h, h < t, t.localeCompare(h), /^[abc]+$/.exec(t)?.[0].length, (t + '-') === `${h}-`, [t].indexOf(h), t.startsWith(h), h.endsWith(t)].join()).join(' '));
}
// It's both a part of another text and needed on its own, while the original goes on like it.
for (let i = 0; i < 9; i++) {
  const x = runs.slice(i, 200 + i), y = x + '-' + i, z = runs.slice(500 + i, 700 + i), w = `${i}${z}!`;
  console.log(y.length, /x+$/.exec(x)?.[0].length, x.match(/x+/)?.[0].length, w.length, /x+$/.exec(z)?.[0].length, z.match(/x+/)?.[0].length);
}
for (let i = 0; i < 200; i++) kept.push(base.slice(i, i + 200) + none, none + wide.slice(i, i + 200), `${none}${base.slice(0, 300 + i)}${none}`);
console.log(kept.map(t => t.length).reduce((a, b) => a + b), kept.every(t => t === t.split('').join('')), new Set(kept).size, kept.map(t => t.match(/[a-c]+$/)?.[0] ?? '').join('.'));
