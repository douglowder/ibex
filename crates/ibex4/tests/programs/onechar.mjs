// One character looked for in short and long texts, at any position.
const show = (...a) => console.log(...a);
const texts = ['', 'a', ';}', 'abc', 'abcdefgh', 'abcdefghi', 'héllo', 'ÿ', '\u4e16\u754c', 'a\0b', '\0', 'aa', '\x80\x7f\x01', ' \n\t\r', 'zzzzzzza'];
const chars = [...'ab;}hizé ', 'ÿ', '\0', '\u4e16', '', 'ab', 'undefined', '\n', '\x80', '\x7f', '\x01', '\x00\x00', 'Ā'];
for (const t of texts) show(JSON.stringify(t), chars.map((c) => Number(t.includes(c))).join(''), chars.map((c) => t.indexOf(c)).join(), chars.map((c) => t.lastIndexOf(c)).join());
const at = 'undefined;}'; let n = 0; for (let i = -2; i < 14; i++) for (const t of ['undefined', ';}', 'nd', '']) n = n * 3 + Number(t.includes(at[i])) | 0; show(n);
const rope = (a, b) => a + b; show(rope('ab', 'cd').includes(rope('', 'c')), rope('a'.repeat(60), 'b').includes('b'[0]), rope('x', texts.length).includes(String(5)));
const src = 'let x = 10; /* note */ y + "a;b" // end';
const until = (i, stops) => { const from = i; while (i < src.length && !stops.includes(src[i])) i++; return src.slice(from, i); }; show(until(0, ';'), until(4, '=*'), until(12, '"'), until(0, '~'), until(0, ''));
let p = 0; const at2 = () => src.startsWith('/*', p), end = () => src.indexOf('*/', p), sp = () => { p += 1; }; while (p < src.length) { if (at2()) show('comment', p, end()); sp(); } show(p, end(), src.includes('end', p), src.includes('end', p - 5));
for (const i of [0, 5, -1, 1.5, NaN, Infinity, -Infinity, 2 ** 31, 2 ** 40, -(2 ** 40), undefined]) show(i, src.startsWith('x', i), src.startsWith('let', i), src.indexOf('e', i), src.includes('e', i), src.indexOf('', i), src.startsWith('', i));
