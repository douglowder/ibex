// Methods of arrays that compiled code calls directly.
let seed = 7;
const random = (n) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n;
const show = (...a) => console.log(a.map((x) => (Object.is(x, -0) ? '-0' : typeof x === 'string' ? JSON.stringify(x) : Array.isArray(x) ? '[' + x.map((y) => (Object.is(y, -0) ? '-0' : typeof y === 'object' ? JSON.stringify(y) : String(y))).join() + ']' : String(x))).join(' '));
let h = 0;
const mix = (x) => { h = (h * 31 + x) | 0; };
const words = 'the quick brown fox jumps over the lazy dog while seven wizards jinx quirky vampires a b c'.split(' ');
const objects = words.map((name, id) => ({ id, name }));
const make = {
  ints: (n) => Array.from({ length: n }, () => random(50) - 5),
  halves: (n) => Array.from({ length: n }, () => random(50) / 2 - 5),
  texts: (n) => Array.from({ length: n }, () => words[random(words.length)] + (random(3) ? '' : random(4))),
  things: (n) => Array.from({ length: n }, () => objects[random(objects.length)]),
  mixed: (n) => Array.from({ length: n }, () => [1, 2.5, 'x', 'long text', null, undefined, true, NaN, -0, objects[2]][random(10)]),
  maybe: (n) => Array.from({ length: n }, () => (random(4) ? words[random(5)] : undefined)),
};
const sizes = [0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 33, 63, 64, 65, 70, 100, 129, 200, 300];
// Searching.
for (const n of sizes) {
  const a = make.ints(n), b = make.halves(n), c = make.texts(n), d = make.things(n), e = make.mixed(n), f = make.maybe(n);
  for (let k = 0; k < 12; k++) {
    const x = random(60) - 8, y = x / 2, z = words[random(words.length)] + (k & 1 ? '' : k), o = objects[random(objects.length)], from = random(n + 4) - 2;
    mix(a.indexOf(x)); mix(a.indexOf(x, from)); mix(a.lastIndexOf(x)); mix(+a.includes(x)); mix(+a.includes(x, from)); mix(a.indexOf(y)); mix(+a.includes(y));
    mix(b.indexOf(x)); mix(b.indexOf(y, from)); mix(b.lastIndexOf(y)); mix(+b.includes(y)); mix(+b.includes(y, from));
    mix(c.indexOf(z)); mix(c.indexOf(z, from)); mix(c.lastIndexOf(z)); mix(+c.includes(z)); mix(+c.includes(z, from));
    mix(d.indexOf(o)); mix(d.indexOf(o, from)); mix(d.lastIndexOf(o)); mix(+d.includes(o));
    for (const q of [x, y, z, o, NaN, -0, undefined, null, true, 'x', 'long' + ' text']) {
      mix(e.indexOf(q)); mix(e.indexOf(q, from)); mix(e.lastIndexOf(q)); mix(+e.includes(q)); mix(+e.includes(q, from));
      mix(f.indexOf(q)); mix(+f.includes(q)); mix(f.lastIndexOf(q)); mix(a.indexOf(q)); mix(+a.includes(q)); mix(+b.includes(q)); mix(b.indexOf(q)); mix(c.indexOf(q)); mix(+d.includes(q));
    }
  }
  if (n) mix(a.at(-1)); mix(b.at(-n) ?? 7); mix((c.at(random(n + 3)) ?? 'none').length); mix(d.at(-random(n + 2))?.id ?? 9); mix(a.at(1.7) ?? 3); mix(a.at(-1.2) ?? 3);
}
show('searching', h);
show([NaN].includes(NaN), [NaN].indexOf(NaN), [1.5, NaN].includes(0 / 0), [0].includes(-0), [-0, 1.5].indexOf(0), [-0].indexOf(0), [1, 2, 3].includes(2.0), [1, 2, 3].includes('2'), [, 1].includes(undefined), [, 1].indexOf(undefined), [undefined, 1].indexOf(undefined));
// Known lists.
const methods = ['GET', 'HEAD', 'OPTIONS', 'x', ''], numbers = [3, 5, 9, 60], far = [1, 100000, -7], halves = [0.5, 2, NaN];
for (const m of [...methods, 'GE' + 'T'.repeat(1), 'POST', 'g', undefined, 3, 'HEA' + 'D']) show(m, methods.includes(m), methods.indexOf(m), ['a', 'b'].includes(m), [1, 3].includes(m), numbers.includes(m), numbers.indexOf(m));
for (const m of [3, 4, 5, 9, 60, 61, -1, 67, 2 ** 31, 3.5, -0, 1, 100000, -7, 0.5, 2, NaN]) show(m, numbers.includes(m), numbers.indexOf(m), far.includes(m), far.indexOf(m), halves.includes(m), halves.indexOf(m));
for (let m = -3; m < 70; m += 7) show(m, numbers.includes(m), numbers.indexOf(m), far.includes(m));
// Taking out and putting in.
for (const [name, f] of Object.entries(make)) for (const n of sizes) {
  const a = f(n), b = a.slice(), out = [];
  for (let k = 0; k < 40; k++) {
    const way = random(11), at = random(n + 6) - 3, cut = random(4), x = f(1)[0], y = f(1)[0];
    if (way === 0) out.push(a.shift()), b.length ? b.splice(0, 1) : 0;
    else if (way === 1) mix(a.unshift(x)), b.reverse(), b.push(x), b.reverse();
    else if (way === 2) out.push(...a.splice(at, cut)), b.splice(at, cut);
    else if (way === 3) a.splice(at, cut, x), b.splice(at, cut, x);
    else if (way === 4) a.splice(at, cut, x, y), b.splice(at, cut, ...[x, y]);
    else if (way === 5) a.splice(at, 0, x), b.splice(at, 0, x);
    else if (way === 6 && k > 30) out.push(...a.splice(at)), b.splice(at);
    else if (way === 7) mix(a.unshift(x, y)), b.unshift(...[x, y]);
    else if (way === 8) mix(a.push(x)), b.push(x);
    else if (way === 9) a.reverse(), b.reverse();
    else a.shift(), b.shift();
    if (a.length !== b.length) show('lengths', name, n, k);
  }
  if (a.length !== b.length || !a.every((x, i) => Object.is(x, b[i]))) show('different', name, n);
  mix(a.length); mix(out.length);
  for (const x of [...a, ...out]) mix(typeof x === 'number' ? (x * 2) | 0 : typeof x === 'string' ? x.length : x ? x.id | 0 : 5);
}
show('taking out', h);
// Long queues.
for (const f of Object.values(make)) {
  const q = f(500), model = q.slice(); let first = 0;
  for (let i = 0; i < 3000; i++) {
    const x = q.shift();
    if (!Object.is(x, model[first++])) show('queue', i);
    if (i % 3) { const y = f(1)[0]; q.push(y); model.push(y); }
    if (i % 100 === 0) { q.unshift(x); model[--first] = x; }
    if (q.length !== model.length - first) show('queue length', i);
    if (q.length === 0) break;
  }
  mix(first); mix(q.length);
}
show('queues', h);
// Joining arrays, spreading, turning around, filtering.
for (const f of Object.values(make)) for (const n of sizes) {
  const a = f(n), b = f(random(20)), x = f(1)[0];
  for (const r of [a.concat(b), a.concat(), a.concat(b, a), a.concat(x), a.concat(b, x, a, x), [].concat(a), [...a, x], [x, ...a], [...a, ...b], [x, ...a, x, ...b, x], a.slice().reverse(), a.filter((y) => y === x), a.filter(Boolean), a.filter((y, i) => i % 3 === 0), a.filter(() => true), a.filter(() => false)]) {
    mix(r.length);
    for (const y of r) mix(typeof y === 'number' ? (y * 2) | 0 : typeof y === 'string' ? y.length : y ? y.id | 0 : 5);
  }
  const c = []; mix(c.push(...a)); mix(c.push(x, ...b)); mix(c.push(...c)); mix(c.length);
}
show('joining', h);
show([1, 2].concat([3, 4.5]), [1, 2].concat(['x']), [1.5].concat([1, 2], 3), ['a'].concat([[1], [2]]), [].concat(1, [2], [[3]]), [1, , 3].concat([, 4]).length, 1 in [1, , 3].concat([, 4]), [...[1, , 3]].length, 1 in [...[1, , 3]]);
// All of them, and in order.
for (const n of sizes) {
  const a = make.ints(n), b = make.halves(n);
  show(n, Math.max(...a), Math.min(...a), Math.max(...b), Math.min(...b), Math.max(3, ...a), Math.min(0, 1, ...b), Math.max(...a, 1000), a.join().length, b.join('-').length);
  const up = (x, y) => x - y, down = (x, y) => y - x;
  for (const l of [a, b]) {
    const s = l.slice().sort(up), t = l.slice().sort(down), u = l.toSorted(up);
    for (let i = 1; i < n; i++) if (s[i - 1] > s[i] || t[i - 1] < t[i] || u[i] !== s[i]) show('order', n, i);
    s.forEach((x) => mix(x * 2)); t.forEach((x) => mix(x * 2));
  }
}
show(Math.max(...[1, NaN, 3]), Math.max(...[-0, 0]), Math.min(...[0, -0]), Math.max(...[]), Math.min(...[]), Math.max(...[0.5, NaN]), Math.max(...['3', 7]), Math.max(...[undefined]));
show([0, -0, 1, -1, 0, -0].sort((a, b) => a - b), [0, -0, 1, -1, 0, -0].sort((a, b) => b - a), [3, 1, 2].sort((a, b) => a - b), [2.5, 1, -3].sort((a, b) => b - a), [5, 1].toSorted((a, b) => b - a));
show(['1', 'b', '', '3.5'].map(Number), [0, 1, 2.5, NaN].map(Boolean), [0, 1, 2.5].map(String), ['', 'a'].map(Boolean), [1, 0, 2, null, 3, undefined, '', 'x', NaN].filter(Boolean), [[], {}].filter(Boolean).length);
const u = new Uint8Array(20), w = new Float64Array(6);
u.set(new Uint8Array([1, 2, 3]), 4); u.set([300, 5.7, -1], 10); w.set([1, 2.5]); w.set(u.subarray(4, 7), 3); u.set(u.subarray(4, 7), 5);
show([...u], [...w]);
for (const at of [-1, 18, 21, 2 ** 40]) { try { u.set([1, 2, 3], at); show('no error'); } catch (e) { show(e.name, e.message); } }
show(h);
// What a literal adds after `...x` may be made only then, while the room for it is there already.
{ let r = [], t = 0; for (let i = 0; i < 300; i++) { r = [...r.slice(-(i % 13)), { i, r: r.length }, 'n' + i, [i]]; t += r.length + r[r.length - 1][0]; } show(t, r.length, JSON.stringify(r.slice(-4))); }
{ let r = []; for (let i = 0; i < 300; i++) r = r.slice(-(i % 7) - 1).concat({ i }, ['x' + i], 'y' + i); show(r.length, JSON.stringify(r.slice(-4))); }
