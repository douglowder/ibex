// What's known while compiling is worked out then, and must be what the program would have got.
const show = (...a) => console.log(...a);
const same = (s) => s; // Not known here, as it's called with several strings.
const pairs = [];
const check = (name, known, asked) => { const a = JSON.stringify(known), b = JSON.stringify(asked); if (a !== b || known !== asked && typeof known !== 'object') pairs.push([name, a, b]); };

const word = ' \t Mixed Case, with 12 words? \n', hidden = [word, 'x'][same('0') | 0];
check('lower', word.toLowerCase(), hidden.toLowerCase());
check('upper', word.toUpperCase(), hidden.toUpperCase());
check('trim', word.trim(), hidden.trim());
check('trimStart', word.trimStart(), hidden.trimStart());
check('trimEnd', word.trimEnd(), hidden.trimEnd());
check('blank', ' \v\f\r '.trim() + '|', '|');
check('slice', word.slice(3, -5), hidden.slice(3, -5));
check('slice1', word.slice(-9), hidden.slice(-9));
check('slice2', word.slice(12, 4), hidden.slice(12, 4));
check('slice3', word.slice(undefined, 6), hidden.slice(undefined, 6));
check('slice4', word.slice(1.5, 6), hidden.slice(1.5, 6));
check('slice5', word.slice(-1000, 1000), hidden.slice(-1000, 1000));
check('substring', word.substring(9, 4), hidden.substring(9, 4));
check('substring1', word.substring(-3, 4), hidden.substring(-3, 4));
check('substring2', word.substring(7), hidden.substring(7));
check('charAt', word.charAt(3) + word.charAt(-1) + word.charAt(400) + word.charAt(), hidden.charAt(3) + hidden.charAt(-1) + hidden.charAt(400) + hidden.charAt());
check('code', word.charCodeAt(4), hidden.charCodeAt(4));
check('nocode', word.charCodeAt(400), hidden.charCodeAt(400));
check('point', word.codePointAt(5), hidden.codePointAt(5));
check('nopoint', word.codePointAt(-5), hidden.codePointAt(-5));
check('repeat', 'ab'.repeat(3) + 'ab'.repeat(0) + ''.repeat(1000000), 'ababab');
check('padStart', word.padStart(40, 'abc'), hidden.padStart(40, 'abc'));
check('padEnd', word.padEnd(40), hidden.padEnd(40));
check('pad', 'abc'.padStart(2, 'x') + 'abc'.padEnd(9, '') + 'abc'.padStart(5, 'xyz') + 'abc'.padEnd(-1), 'abcabcxyabcabc');
check('concat', word.concat('a', 'b', word), hidden.concat('a', 'b', hidden));
check('indexOf', [word.indexOf('d'), word.indexOf('zz'), word.indexOf('')], [hidden.indexOf('d'), hidden.indexOf('zz'), hidden.indexOf('')]);
check('includes', [word.includes('Case'), word.includes('case'), word.includes('')], [true, false, true]);
check('starts', [word.startsWith(' \t'), word.startsWith('M'), word.endsWith('\n'), word.endsWith('?')], [true, false, true, false]);
check('length', [word.length, 'äöü€'.length, '😀'.length, ''.length], [hidden.length, 4, 2, 0]);
check('sum', 'a' + 'b' + 1 + -2 + 'ä' + 1e21 + 0.5 + -0, ['a', 'b', '1', '-2', 'ä', '1e+21', '0.5', '0'].join(''));
check('sum1', 1 + 2 + 'x', '3x');
check('wide', 'ÄÖ'.toLowerCase() + 'ß'.toUpperCase() + '\ud83d' + '\ude00', 'äöSS😀');

// Each list is a new one, which the program can change.
const lists = [];
for (let i = 0; i < 3; i++) {
  const a = 'one two three'.split(' '), b = 'a,b,,c,'.split(','), c = 'abc'.split(''), d = ''.split(','), e = ''.split(''), f = 'x1y22z'.split(/\d+/), g = ' lead and  trail '.split(/\s/), h = 'a-b'.split('-', 1), k = 'a1b'.split(/(\d)/), l = 'solo'.split(), m = 'a.b'.split('.b');
  a.push('four'); a[0] += i; b.length = 2; c.reverse(); f[1] = i;
  lists.push([a, b, c, d, e, f, g, h, k, l, m]);
}
show(JSON.stringify(lists));
const names = {};
for (const k of 'red green blue'.split(' ')) names[k] = k.length;
show(names, names.red + names.blue, 'green' in names);
const many = 'The quick brown fox jumps over the lazy dog. '.repeat(20).toLowerCase().split(/\W+/), count = {};
for (const w of many) if (w) count[w] = (count[w] || 0) + 1;
show(many.length, many[many.length - 1] === '', JSON.stringify(count));
show('k'.repeat(5000).length, 'k'.repeat(4096).length, 'ab'.repeat(2048).endsWith('bab'), 'x'.repeat(4000).split('').length);
const never = (n) => { try { return 'ab'.repeat(n); } catch (e) { return e.name; } };
show(never(-1), never(2), (() => { try { return 'ab'.repeat(-1); } catch (e) { return e.name + ': ' + e.message; } })());

// Large constant lists of every kind.
const ints = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8, 9, 7, 9, 3, 2, 3, 8, 4, -6, 2147483647, -2147483648], doubles = [0.5, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, -0, NaN, Infinity, 1e300];
const texts = ['a', 'b', 'c', 'dd', 'ee', 'ff', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', ''], mixed = [1, 'a', null, undefined, true, false, 0.5, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, -1, 'zz'];
const holes = [1, , 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, , 20], odd = [true, false, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, false, null];
const fresh = () => [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8, 9, 7, 9, 3, 2, 3, 8, 4, -6];
show(ints, doubles, texts, mixed, holes, odd);
const p = fresh(), q = fresh();
p.sort((a, b) => a - b); q.push(1.5); q[0]++;
show(p.join(), q.join(), fresh().join(), p === q, fresh() === fresh(), fresh().length);
texts.push({}); texts[2] = 7; ints.pop(); doubles.length = 2; mixed.unshift(0);
show(texts.length, texts[2], ints.length, doubles, mixed[1], 2 in holes, 1 in holes);

// Patterns that only built-in functions see.
const clean = (s) => s.replace(/^"|"$/g, '').replace(/b/, 'B');
const has = (s) => /\d/.test(s) || /^x/i.exec(s) !== null;
const steps = (s) => { const out = []; for (let i = 0; i < 3; i++) out.push(/a/g.test(s), /a/y.test(s)); return out; };
const each = (s) => { const re = /a/g, out = []; let m; while ((m = re.exec(s))) { out.push(m.index); if (m.index === 0) out.push(each(s.slice(1))); } return out; };
const twice = (s) => s.replace(/a/g, (m) => m + (s.length > 1 ? twice(s.slice(1)) : '')) + s.match(/a/g).length + s.search(/a/) + s.split(/a/).length;
const props = () => { const r = /q/gi; return [r.source, r.flags, r.global, r.lastIndex, /q/.lastIndex]; };
const kept = () => /z/;
for (let i = 0; i < 2; i++) show(clean('"abb"'), clean('b"'), has('a1'), has('Xa'), has('a'), steps('aa'), JSON.stringify(each('abaa')), twice('aa'), props(), kept() === kept());
const moved = () => { const r = /a/g; r.lastIndex = 2; return [r.test('aaa'), r.lastIndex, r.test('aaa'), r.lastIndex]; };
show(moved(), moved());
show(pairs);
