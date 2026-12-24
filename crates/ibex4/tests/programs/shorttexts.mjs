// Short texts of every kind, around every length at which something changes.
const nums = [0, 7, 9, 10, 99, 100, 999, 1000, 5040, 10000, 65535, 100000, 999999, 1000000, 2147483647, -1, -10, -1000, -2147483648];
const texts = ['', 'a', 'bc', 'δ', 'é', 'seven77', 'eight888', 'nine99999', 'fifteen fifteen', 'sixteen sixteen!', '😀', 'x'.repeat(40)];
let h = 7, n = 0; const seen = new Set(), bad = [];
const note = (s, t) => { n++; if (s !== t || s.length !== t.length) bad.push([s, t]); for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; h = (h * 7 + s.length) | 0; seen.add(s); if (!seen.has([...t].join(''))) bad.push(['key', s]); };
const say = (x) => [x].join('');
function ints(a, b) {
  note(`${a}`, say(a)); note(String(b), say(b)); note(`${a},${b}`, [a, b].join(',')); note('u:' + a, ['u:', a].join('')); note(a + '' + b, [a, b].join('')); note(`${a}${b}${a}`, [a, b, a].join(''));
  note(`(${a}|${b})`, ['(', a, '|', b, ')'].join('')); note(`user name: ${a}`, ['user name: ', a].join('')); note(`${a & 7}${b & 7}`, [a & 7, b & 7].join('')); note(`${a & 15}:${b & 63}`, [a & 15, b & 63].join(':'));
  note(`${a >>> 28}-${a & 1023}-${b & 255}`, [a >>> 28, a & 1023, b & 255].join('-')); note(`k${a & 3}`, ['k', a & 3].join('')); note(`${(a & 1023) + 1000}`, say((a & 1023) + 1000));
  note(`${a % 5000},${b % 500}`, [a % 5000, b % 500].join(',')); note(`${a % 5000}`, say(a % 5000)); note('' + b % 500, say(b % 500)); note(`${b % 9}`, say(b % 9));
}
function strings(a, b, i) {
  note(`${a}${b}`, [a, b].join('')); note(`${a} ${b}`, [a, b].join(' ')); note(`${i}${a}`, [i, a].join('')); note(a + i, [a, i].join('')); note(`<${a}${i & 9}>`, ['<', a, i & 9, '>'].join(''));
  note(`${a[0] ?? ''}${b.at(-1) ?? ''}`, [a[0] ?? '', b.at(-1) ?? ''].join('')); note(`${i & 1 ? 'yes' : 'no'}${i & 2 ? '' : a}`, [i & 1 ? 'yes' : 'no', i & 2 ? '' : a].join('')); note(`${i > 5}${a}`, [i > 5, a].join(''));
  note(String.fromCharCode(97 + (i & 15)) + i, [String.fromCharCode(97 + (i & 15)), i].join('')); note(String.fromCharCode(200 + (i & 127)) + (i & 3), [String.fromCharCode(200 + (i & 127)), i & 3].join(''));
}
const pad = (s, k, c, front) => { let m = ''; while (m.length + s.length < k) m += c; return front ? m + s : s + m; };
function pads(a, t) {
  note(String(a).padStart(2, '0'), pad(say(a), 2, '0', true)); note(String(a).padStart(8, ' '), pad(say(a), 8, ' ', true)); note(String(a).padEnd(5), pad(say(a), 5, ' ', false)); note(String(a).padEnd(8, '.'), pad(say(a), 8, '.', false));
  note(t.padStart(7, '*'), pad(t, 7, '*', true)); note(t.padStart(8, '*'), pad(t, 8, '*', true)); note(t.padEnd(7, '_'), pad(t, 7, '_', false)); note(t.padEnd(8, '_'), pad(t, 8, '_', false)); note(t.padEnd(1, '_'), pad(t, 1, '_', false));
  note(`${a & 31}:${String(a & 63).padStart(2, '0')}:${`${a & 7}`.padStart(2, '0')}`, [a & 31, pad(say(a & 63), 2, '0', true), pad(say(a & 7), 2, '0', true)].join(':'));
  note(`[${t.padStart(3)}|${String(a & 255).padEnd(4)}]`, ['[', pad(t, 3, ' ', true), '|', pad(say(a & 255), 4, ' ', false), ']'].join('')); note('7'.padStart(a & 7, '0'), pad('7', a & 7, '0', true));
}
for (const a of nums) { for (const b of nums) ints(a, b); for (const t of texts) { for (const u of texts) strings(t, u, a); pads(a, t); } }
console.log(n, h, seen.size, bad.length, JSON.stringify(bad.slice(0, 5)));
const count = {}, grid = new Map();
for (let i = 0; i < 3000; i++) { const x = i * 7 % 40, y = i * 11 % 30, k = `${x},${y}`; grid.set(k, (grid.get(k) ?? 0) + 1); count[`c${i % 90}`] = (count[`c${i % 90}`] ?? 0) + x; if (grid.has(`${x + 1},${y - 1}`)) grid.delete(k); }
console.log(grid.size, [...grid].slice(0, 5).join(' '), Object.keys(count).length, count.c17, Object.entries(count).slice(-2).join(' '));
