// The ends of long texts, which share the characters of the whole. Everything that reads text must find them.
const rnd = ((s) => () => { s = Math.imul(s, 1103515245) + 12345 | 0; return (s >>> 8) / 16777216; })(3);
const words = ['alpha', 'Beta', 'x', '42', '-7.5e3', '"q"', 'tab\t', 'end.', 'zeta', 'ß', '\\', '0x1F'], wides = [...words, 'λόγος', '😀', '→'];
const make = (n, list) => { let s = ''; while (s.length < n) s += list[rnd() * list.length | 0] + ' '; return s; };
const sum = (s) => { let h = 7; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; return h; };
const out = [];
function look(s, whole, at) {
  const same = whole.substring(0, at) + s === whole, copy = [...s].join('');
  const m = new Map([[s, 1]]), o = { [s]: 2 }, t = new Set([copy]);
  let points = 0; for (const c of s) points += c.codePointAt(0);
  const first = /^\S*/.exec(s), last = /\S+\s*$/.exec(s), all = s.match(/\b[a-z]+\b/gi), sticky = /\w+/y;
  out.push([s.length, sum(s), same, s === copy, m.get(copy), o[copy], t.has(s), points, first[0], first.index, last[0], last.index, all && all.length, sticky.test(s), sticky.lastIndex,
    s.indexOf('end'), s.lastIndexOf('x'), s.includes('42'), s.startsWith(whole.slice(at, at + 5)), s.endsWith(whole.slice(-9)), s.startsWith('Beta'), s.endsWith('zeta '),
    sum(s.toUpperCase()), sum(s.toLowerCase()), s.split(' ').length, sum(s.replaceAll('x', 'yy')), sum(s.replace(/[aeiou]/g, (c) => c.toUpperCase())), s.trim().length,
    JSON.stringify(s).length, JSON.parse(JSON.stringify({ s })).s === s, s < copy, s > whole, s.localeCompare(copy), parseInt(s), parseFloat(s), sum(s.padEnd(s.length + 3, 'ab')), sum(s + '!' + s),
    s.at(-1).charCodeAt(0), s[0], s.charAt(s.length >> 1), s.codePointAt(1), s.slice(0, 5), s.slice(-5), sum(s.repeat(2)), [s, copy, 'm'].sort().indexOf('m'), Object.keys(o)[0].length].join('|'));
}
for (const list of [words, wides]) for (const n of [100, 127, 128, 129, 136, 200, 700]) {
  const whole = make(n, list);
  for (const at of [1, 2, 7, 8, 9, n - 130, n - 129, n - 128, n - 127, n - 100, whole.length - 128, whole.length - 127, whole.length - 129]) {
    if (at <= 0 || at >= whole.length) continue;
    look(whole.slice(at), whole, at); look(whole.substring(at).slice(1), whole, at + 1); look(whole.substr(at), whole, at);
  }
}
console.log(out.length, sum(out.join('\n')));
console.log(out.filter((_, i) => i % 97 === 5).join('\n'));
// Texts that are taken apart from the front, while nothing else keeps the whole.
const parts = []; for (let k = 0; k < 6; k++) { let rest = make(3000, k % 2 ? wides : words), n = 0; while (rest) { const m = /^\S+/.exec(rest); if (m) { parts[n++ % 50] = m[0]; rest = rest.slice(m[0].length); } else { const i = rest.search(/\S|$/); rest = rest.slice(i); } if (n % 40 === 0) parts[n % 50] = rest; } parts.push(n); }
console.log(parts.length, sum(parts.join('/')));
// A lexer that keeps what is left in a field, and one that looks at the last characters of a text that grows.
class Lexer { constructor(src) { this.src = src; } next() { const s = this.src; if (!s) return null; const m = /^(?:\s+|\d+|[a-z]+|.)/i.exec(s) ?? [s[0]]; this.src = s.slice(m[0].length); return m[0]; } }
const lexer = new Lexer(make(2500, words)); let t, count = 0, text = ''; while ((t = lexer.next()) !== null) { count++; if (!text.endsWith(t)) text += t; if (text.at(-1) === ' ' && text[text.length - 2] === '.') count += 2; } console.log(count, text.length, sum(text));
const names = {}; let left = make(1200, words); while (left.length > 130) { left = left.slice(3); names[left] = left.length; } console.log(Object.keys(names).length, sum(Object.keys(names).join('')), names[left.slice(0)], left in names);
// The end of a wide text can be narrow, and then it's the same as any other narrow text.
for (const n of [127, 128, 200, 700]) { const plain = make(n, words.filter((w) => w !== 'ß')), whole = '→λ' + plain, end = whole.slice(2); look(end, whole, 2); console.log(end === plain, new Map([[plain, n]]).get(end), new Set([end, plain]).size, ({ [plain]: 1 })[end], [plain].indexOf(end), whole.slice(1) === plain); }
console.log(sum(out.slice(-4).join('\n')));
// Long ends that are added to a text that grows.
const base = make(500, words), ends = []; for (let i = 0; i < 25; i++) ends.push(base.slice(i * 15)); let grown = ''; for (const e of ends) { grown += e; grown += '\n'; } console.log(grown.length, sum(grown));
let mix = ''; for (const [i, e] of ends.entries()) { mix += i; mix += e; if (i % 3 === 0) mix += ends[(i * 7) % 25]; } console.log(mix.length, sum(mix), mix === ends.map((e, i) => i + e + (i % 3 ? '' : ends[(i * 7) % 25])).join(''));
