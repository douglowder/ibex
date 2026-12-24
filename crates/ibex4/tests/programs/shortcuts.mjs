// Calls with a short way through: text that begins or ends with a few known characters, objects made from entries with the
// same names as before, and patterns replaced by text.
const show = (...a) => console.log(...a);
const texts = ['', 'a', 'ab', 'abc', 'abcdefg', 'abcdefgh', 'abcdefghi', 'xabcdefgh', 'hgfedcba', '--a', '-', ';', 'x;', '€', 'a€', '€a', 'é', 'éa', 'aé', 'ab€defgh', '\0', 'a\0', '\0a', '\0\0', 'abcdefgh\0'];
const all = [...texts, ...texts.map((t) => t + 'abcdefgh'), ...texts.map((t) => ('abcdefgh' + t).slice(0)), ...texts.map((t) => 'ab' + t + 'ab'.repeat(20))];
const list = (f) => all.map((t) => (f(t) ? 1 : 0)).join('');
show(list((t) => t.startsWith('a')), list((t) => t.endsWith('a')), list((t) => t.startsWith('ab')), list((t) => t.endsWith('gh')));
show(list((t) => t.startsWith('abcdefg')), list((t) => t.endsWith('bcdefgh')), list((t) => t.startsWith('abcdefgh')), list((t) => t.endsWith('abcdefgh')));
show(list((t) => t.startsWith('abcdefghi')), list((t) => t.endsWith('xabcdefgh')), list((t) => t.startsWith('')), list((t) => t.endsWith('')));
show(list((t) => t.startsWith('\0')), list((t) => t.endsWith('\0')), list((t) => t.startsWith('\0\0')), list((t) => t.endsWith('\0\0')), list((t) => t.endsWith(';')));
show(list((t) => t.startsWith('é')), list((t) => t.endsWith('é')), list((t) => t.startsWith('€')), list((t) => t.endsWith('€')), list((t) => t.startsWith('--')));

// Objects from entries, again and again, with everything that can differ from the last ones.
const names = ['id', 'name', 'price'], out = [];
const from = (keys, values) => Object.fromEntries(keys.map((k, i) => [k, values[i]]));
for (let i = 0; i < 6; i++) {
  out.push(from(names, [i, 'n' + i, i / 2]), from(names, ['a', null, undefined]), from(names, [{ i }, [i], true]), from(['name', 'id', 'price'], [1, 2, 3]));
  out.push(from(['id', 'id', 'price'], [i, i + 1, 2]), from(['id', 'name'], [i, i]), from(names.map((n) => n + ''), [1.5, -0, NaN]), from([('i' + 'xd').replace('x', ''), 'na' + 'me', `pric${'e'}`], [i, i, i]));
  out.push(from([1, 2, 3], [i, i, i]), from([], []), from([null, undefined, true], [1, 2, 3]), Object.fromEntries([['id', i], ['name'], ['price', 3, 4]]), Object.fromEntries([['id', i], [, 5], ['price', 3]]));
  out.push(Object.fromEntries(new Map([['id', i], ['name', i], ['price', i]])), Object.fromEntries(Object.entries({ id: i, name: 'x', price: [] })));
  const o = from(names, [i, i, i]); o.name = 'changed'; delete o.id; o.id = 7; out.push(o);
}
show(out.length, JSON.stringify(out));
show(out[3], out[6], out[11], Object.is(out[6].name, -0), out[0] === out[16]);
for (const bad of [[1], [['id', 1], 2], [['id', 1], null], ['ab', 'cd'], 'xy']) {
  try { show(Object.fromEntries(bad)); } catch (e) { show(e.name); }
}
const grown = []; // Kept across many collections.
for (let i = 0; i < 3000; i++) { const o = from(names, ['id' + i, [i], { i }]); if (i % 500 === 0) grown.push(o); }
show(JSON.stringify(grown));

// Patterns replaced by text.
const words = ['', 'a', 'aa', 'banana', 'x"y"', '"q"', '"', '""', 'a€a', '€', 'tab\ttab', '$&', 'Aa'];
const put = (f) => words.map((w) => f(w)).join('|');
show(put((s) => s.replace(/^"|"$/g, '')), put((s) => s.replace(/a/, 'b')), put((s) => s.replace(/a/g, '[$&]')), put((s) => s.replace(/(a)(n)?/g, '$2$1$$')));
show(put((s) => s.replace(/a/gi, '')), put((s) => s.replace(/x*/g, '-')), put((s) => s.replace(/$/, '!')), put((s) => s.replace(/\s/g, '€')), put((s) => s.replaceAll(/a/g, 'aa')));
show(put((s) => s.replace(/a/y, '_')), put((s) => s.replace(/a/gy, '_')), put((s) => s.replace(/(?<l>an)/g, '<$<l>>')), put((s) => s.replace(/€/gu, 'EUR')), put((s) => (s + 'x' + s).replace(/a+$/, '#')));
try { show('aa'.replaceAll(/a/, 'b')); } catch (e) { show(e.name + ': ' + e.message); }
const moving = /a/g; moving.lastIndex = 3; show('aaaa'.replace(moving, 'b'), moving.lastIndex);
const sticky = /a/y; sticky.lastIndex = 1; show('baa'.replace(sticky, '_'), sticky.lastIndex, 'baa'.replace(sticky, '_'), sticky.lastIndex, 'baa'.replace(sticky, '_'), sticky.lastIndex);
