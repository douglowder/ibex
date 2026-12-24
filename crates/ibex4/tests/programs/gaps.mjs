// Elements that were never set, in every method that has to tell them from `undefined`.
// With exact types.
{
  const make = () => [3, , 'x', undefined, 5];
  const log = (...a) => console.log(...a);
  const is = (a, i) => (i in a) + ':' + (a[i] === undefined) + ':' + typeof a[i];
  { const b = make().slice(); log(b, is(b, 1), is(b, 3), b.length); }
  { const b = make().slice(1, 3); log(b, is(b, 0), b.length); }
  { const b = make().concat([1, , 2]); log(b, is(b, 1), is(b, 6)); }
  { const b = [...make()]; log(b, is(b, 1)); }
  { const b = Array.from(make()); log(b, is(b, 1)); }
  { const a = make(), b = a.splice(0, 2); log(a, b, is(b, 1)); }
  { const a = make(); a.reverse(); log(a, is(a, 3)); }
  { const a = make(); a.fill(0, 1, 2); log(a); }
  { const a = make(); log(a.shift(), a.shift(), a, a.pop()); }
  { const a = make(); a.unshift(1); log(a, is(a, 2)); }
  { const b = make().map((x) => typeof x); log(b, is(b, 1), b.length); }
  { const b = make().filter((x) => true); log(b, b.length); }
  { let s = ''; make().forEach((x, i) => { s += i + String(x) + ';'; }); log(s); }
  { let s = ''; for (const x of make()) s += String(x) + ';'; log(s); }
  { let s = ''; for (const i in make()) s += i + ';'; log(s); }
  { log(Object.keys(make()), make().keys().next(), [...make().entries()].join('|'), [...make().keys()], [...make().values()]); }
  { log(make().find((x) => x === undefined), make().findIndex((x) => x === undefined), make().findLast((x) => x === undefined), make().findLastIndex((x) => x === undefined)); }
  { log(make().some((x) => x === undefined), make().every((x) => x !== 'q'), make().reduce((a, x) => a + '/' + x), make().reduceRight((a, x) => a + '/' + x)); }
  { log(make().flatMap((x) => [x, 1]), [1, , [2, , 3]].flat(), make().toReversed(), make().with(0, 1), make().toSorted()); }
  { log(make().indexOf(undefined), make().lastIndexOf(undefined), make().includes(undefined), make().join('-'), String(make()), JSON.stringify(make()), make().at(1)); }
  { const a = make(); a.length = 7; log(a, a.length); a.length = 1; log(a); a[4] = 1; log(a, is(a, 2)); delete a[4]; log(a, a.length); }
  { const a = []; a[3] = 1; log(a, a.length, is(a, 0)); const b = [1, 2, 3]; delete b[1]; log(b, is(b, 1), b.map((x) => x * 2)); }
  { const a = new Array(3); log(a, a.length, is(a, 0), a.fill(7), new Array(2).fill().map((_, i) => i), [...new Array(2)], Array(2).join('x')); }
  { const [p, q = 'd', r] = make(); log(p, q, r); const f = (a, b = 'e') => b; log(f(...make())); log(Math.max(...[1, , 2])); }
  { const n = [1, , 3], d = [1.5, , 2.5]; let t = 0; for (let i = 0; i < 3; i++) { t += n[i] === undefined ? 100 : n[i]; t += d[i] ?? 1000; } log(t, n.slice().reverse(), d.concat(n), n.sort(), d.sort((a, b) => b - a)); }
  { const a = make(); a.push(...[1, , 2]); log(a, is(a, 6)); }
  { const o = { a: [1, , 2] }; log(structuredClone(o), JSON.parse(JSON.stringify(o)), Object.values([1, , 2]), Object.entries([1, , 2])); }
}
// The same methods on arrays of which nothing is known, through one function that takes anything.
{
  const make = () => [3, , 'x', undefined, 5];
  const lists = [make(), [1, , 2], ['a', , 'b'], [1.5, , 2.5], [], [{}, , { x: 1 }], [, ,]];
  const run = (name, f) => { for (const l of lists) { let s; try { s = f(l.slice()); } catch (e) { s = e.name + ': ' + e.message; } console.log(name, s); } };
  run('map', (l) => l.map((x) => [x]));
  run('filter', (l) => l.filter((x) => x !== 1));
  run('find', (l) => l.find((x) => x === undefined));
  run('findIndex', (l) => l.findIndex((x) => x === undefined));
  run('findLast', (l) => l.findLast((x) => x !== undefined));
  run('findLastIndex', (l) => l.findLastIndex((x) => x === undefined));
  run('some', (l) => l.some((x) => x === undefined));
  run('every', (l) => l.every((x) => x !== undefined));
  run('reduce', (l) => l.reduce((a, x) => a + String(x)));
  run('reduce2', (l) => l.reduce((a, x) => a + String(x), ''));
  run('reduceRight', (l) => l.reduceRight((a, x) => a + String(x)));
  run('reduceRight2', (l) => l.reduceRight((a, x) => a + String(x), ''));
  run('flatMap', (l) => l.flatMap((x) => [x, , 1]));
  run('flat', (l) => [l, , l].flat());
  run('slice', (l) => l.slice(1));
  run('splice', (l) => { const a = l.splice(1, 1); return [a, l]; });
  run('concat', (l) => l.concat([1, , 2], l));
  run('reverse', (l) => l.reverse());
  run('sort', (l) => l.sort());
  run('sort2', (l) => l.sort((a, b) => String(a) < String(b) ? -1 : 1));
  run('toSorted', (l) => l.toSorted());
  run('toSorted2', (l) => l.toSorted((a, b) => String(a) < String(b) ? -1 : 1));
  run('toReversed', (l) => l.toReversed());
  run('toSpliced', (l) => l.toSpliced(0, 1, 'n', 'm'));
  run('with', (l) => l.with(-1, 'w'));
  run('indexOf', (l) => [l.indexOf(undefined), l.lastIndexOf(undefined), l.indexOf(1), l.lastIndexOf(2, -1), l.includes(undefined)]);
  run('join', (l) => l.join('-'));
  run('at', (l) => [l.at(1), l.at(-1), l.at(9)]);
  run('shift', (l) => [l.shift(), l.shift(), l]);
  run('unshift', (l) => [l.unshift(0), l]);
  run('fill', (l) => [l.slice().fill(0, 1, 2), l.fill()]);
  run('keys', (l) => [[...l.keys()], Object.keys(l), [...l.entries()], [...l]]);
  run('forIn', (l) => { let s = ''; for (const k in l) s += k; for (let i = 0; i < 6; i++) s += i in l ? 'y' : 'n'; return s; });
  run('delete', (l) => { delete l[0]; return [0 in l, l, l.length]; });
  run('json', (l) => JSON.stringify(l));
  console.log([1, 2, 1].lastIndexOf(1, 1), [1, 2, 1].lastIndexOf(1, -2), [1, 2, 1].lastIndexOf(1, -4), [1, 2, 1].lastIndexOf(1, 9), [1, 2, 1].lastIndexOf(1, undefined), [1].lastIndexOf(1, 0));
}
// Sorting.
{
  const by = (a, b) => a - b;
  console.log([3, undefined, 1].sort(by), [3, undefined, 1, undefined, 2].sort(by), [3, , 1].sort(by), [undefined, , 5, , 2].sort(by));
  console.log([3, undefined, 1].sort(), [3, , 1].sort(), [undefined, , 5, , 2, undefined].sort());
  console.log([3, undefined, 1].toSorted(by), [3, , 1].toSorted(by), [3, undefined, , 1].toSorted());
  console.log(['b', undefined, 'a'].sort((x, y) => x < y ? -1 : 1), [null, 3, 1].sort(by));
  const big = []; for (let i = 0; i < 40; i++) big.push(i % 7 === 0 ? undefined : (i * 7919) % 101); console.log(big.sort(by).join());
  console.log([5, 1, 4].sort((a, b) => a > b), [5, 1, 4].sort((a, b) => b > a ? 1 : -1), [2, 1].sort(() => NaN), [2, 1].sort(() => undefined), ['10', '9', '1'].sort((a, b) => a - b));
  console.log([, 1].map((x) => x), [, 1].filter(() => true), [1, , 3].reduce((a, b) => a + b), [, 'a'].findIndex((x) => x === undefined), [, 'a'].some((x) => x === undefined), [, 'a'].every((x) => x === 'a'), [1, , 2].flatMap((x) => [x, x]), [3, , 4].reduceRight((a, b) => a + '-' + b), [1, , 2].indexOf(undefined), [1, , 2].includes(undefined), [1, , 2].join('-'), [1, , 2].findLast((x) => x === undefined));
}
// Arrays with different layouts under one call.
{
  const pick = (n) => n % 3 === 0 ? [3, 1, 2] : n % 3 === 1 ? ['c', 'a', 'b'] : [1.5, null, { x: 1 }];
  for (let n = 0; n < 3; n++) {
    const a = pick(n);
    console.log(a.map((x) => x), a.filter((x) => x), a.find((x) => x === 'a'), a.findIndex((x) => x === 1), a.some((x) => x === 'a'), a.every((x) => x));
    a.forEach((x, i, l) => console.log(x, i, l.length));
    console.log(a.reduce((s, x) => s + String(x), ''), a.reduce((s, x) => s === x ? s : x), a.flatMap((x) => [x, x]), a.reduceRight((s, x) => s + String(x), ''), a.toReversed(), a.findLast((x) => x === 'a'), a.findLastIndex((x) => x === 1));
    console.log(a.slice(1), a.concat([1]), a.includes('a'), a.indexOf(1), a.at(-1), a.toSorted(), a.sort(), [...a].reverse());
  }
}
// Steps that are folded into one loop.
{
  const a = [1, 2, 3, 4, 5, 6];
  console.log(a.filter((x) => x % 2).map((x) => x * 10), a.map((x) => x + 1).filter((x) => x % 2).map((x) => ({ x })), a.filter((x) => x > 9).map((x) => x));
  const b = []; for (let i = 0; i < 9; i++) b[i] = i * 1.5; console.log(b.filter((x) => x % 1 === 0).map((x) => 'n' + x), b.map((x) => x * 2).map(String).join('|'));
  const c = [3, 4]; c.length = 1; console.log(c.filter((x) => x).map((x) => x), a.filter((x) => x > 1).filter((x) => x < 5).map((x, i) => i + ':' + x));
}
// Nested arrays, and searches of arrays that never have an element.
{
  console.log([1, [2, [3, [4]]]].flat(Infinity), [1, [2, [3, [4]]]].flat(2), [1, [2, [3]]].flat(0), [1, [2, [3]]].flat(1), [1, [2, [3]]].flat(undefined), [[1, , 2], , [3]].flat(3));
  const words = [['a', ['b']], [['c'], 'd']].flat(Infinity);
  let s = ''; for (const w of words) s += w.toUpperCase(); console.log(s);
  const nums = [[1, 2], [[3], 4]].flat(Infinity); let t = 0; for (const n of nums) t += n * 2; console.log(t);
  for (const d of [0, 1, 2, 1.5, NaN, -1]) console.log(d, [1, [2, [3]]].flat(d));
  console.log([].find((x) => x.y), [].some((x) => x.y), [].every((x) => x.y), [].findIndex((x) => x.y), [].findLast((x) => x.y), [1, 2].filter((x) => x > 1).findIndex((x) => x === 2), [5, 6, 7].filter((x) => x > 5).findIndex((x) => x === 7));
}
// Copies keep what's missing, and what's surely missing is expected from then on.
{
  const h = [1, , 3], f = (x) => x * 2;
  console.log(h.slice().map(f), h.slice(1).map(f), h.concat([4]).map(f), [0].concat(h).map(f), h.splice(0, 2).map(f), h, [, 5].slice().map(f), [6, , ].concat().map((x, k) => k));
}
// Callbacks that make their array shorter, and chains.
{
const l = [];
console.log([1, , 3].filter((x) => { l.push(x); return true; }).find((x) => { l.push('f', x); return x === 3; }), l.splice(0));
console.log([1, , 3].filter((x) => { l.push(x); return true; }).findIndex((x) => { l.push('f', x); return x === 3; }), l.splice(0));
console.log([1, , 3].map((x) => { l.push(x); return x * 2; }).find((x) => { l.push('f', x); return x === undefined; }), l.splice(0));
console.log([1, , 3].map((x) => { l.push(x); return x * 2; }).findIndex((x) => { l.push('f', x); return x === undefined; }), l.splice(0));
console.log([1, 2, 3].filter((x) => x > 1).findIndex((x) => x === 3));
{ const q = [3, 1, 2, 5]; console.log(q.findIndex((x) => { q.pop(); return x === undefined; }), q); }
{ const q = [3, 1, 2, 5]; console.log(q.find((x, i) => { q.pop(); l.push(x, i); return x === undefined && i > 2; }), q, l.splice(0)); }
{ const q = ['a', 'b', 'c']; console.log(q.findIndex((x, i) => { q.shift(); l.push(x, i); return x === undefined; }), q, l.splice(0)); }
{ const q = [{ a: 1 }, { a: 2 }, { a: 3 }]; console.log(q.findIndex((x, i) => { q.splice(1, 1); l.push(x?.a, i); return x === undefined; }), q, l.splice(0)); }
{ const q = [1.5, 2.5, 3.5]; console.log(q.find((x, i) => { q.length = 0; l.push(x, i); return i === 2; }), q, l.splice(0)); }
{ const q = [3, 1, 2, 5]; console.log(q.filter((x) => { q.pop(); return true; }).findIndex((x) => x === undefined), q); }
{ const q = [3, 1, 2, 5]; q.push(1); const f = (x) => { if (x === 1) q.pop(); return x > 4; }; console.log(q.findIndex(f), q.find(f), q); }
{ const q = [3, 1, 2, 5]; console.log(q.findLast((x, i) => { q.pop(); l.push(x, i); return false; }), q, l.splice(0)); }
{ const q = [3, 1, 2, 5]; console.log(q.findLastIndex((x, i) => { q.length = 0; l.push(x, i); return i === 0; }), q, l.splice(0)); }
}
{
  const mk = () => [3, 1, 2, 5];
  { const q = mk(); console.log(q.reduceRight((a, x) => { q.length = 1; return a + x; })); }
  { const q = mk(); console.log(q.findLast((x) => { q.length = 1; return false; })); }
  { const q = mk(); console.log(q.flatMap((x) => { q.length = 1; return [x]; })); }
  { const q = mk(); console.log(q.filter((x) => { q.length = 1; return true; })); }
  { const q = mk(); q.forEach((x) => { q.length = 1; console.log(x); }); }
  { const q = mk(); console.log(q.some((x) => { q.length = 1; return x === undefined; })); }
  { const q = mk(); console.log(q.sort((a, b) => { q.length = 1; return a - b; }), q); }
  { const q = mk(); console.log(q.find((x) => { q.length = 1; return x === undefined; }), q); }
  { const q = mk(); console.log(q.findIndex((x) => { q.length = 1; return x === undefined; }), q); }
  { const q = mk(); console.log(q.findLastIndex((x) => { q.length = 1; return x === undefined; }), q); }
  { const q = mk(); console.log(q.reduce((a, x) => { q.length = 1; return a + x; }), q); }
  { const q = mk(); console.log(Array.from(q, (x) => { q.length = 1; return x; }), q); }
  { const q = mk(); console.log(q.toSorted((a, b) => { q.length = 1; return a - b; }), q); }
}
// Setting a length, seen by code that was compiled for other arrays.
{
  function read(a) { let s = 0; for (let i = 0; i < 4; i++) { const x = a[i]; s += x === undefined ? 100 : x; } return s; }
  const a = [1, 2, 3, 4]; const f = (l) => l.map((x) => x + 1), g = (l) => { let t = ''; for (const x of l) t += x; return t; };
  console.log(read(a), f(a), g(a)); const cut = (l, n) => { l.length = n; }; cut(a, 2); console.log(read(a), g(a)); cut(a, 4); console.log(read(a), g(a), a[3], a.indexOf(undefined), a.includes(undefined));
}
