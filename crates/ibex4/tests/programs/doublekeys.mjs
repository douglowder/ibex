// Numbers that aren't known to be small or whole, in short texts and as keys.
const hash = t => { let h = 7; for (let i = 0; i < t.length; i++) h = Math.imul(h, 31) + t.charCodeAt(i) | 0; return h; };
const some = [0, -0, 1, 9, 10, 99, 100, 999, 1000, 999999, 1000000, 1000001, -1, -10, 0.5, 9.5, 1e21, 1e-7, 123456789, 2 ** 31, 2 ** 32, 2 ** 53, 2 ** 63, 2 ** 64, NaN, Infinity, -Infinity, 1 / 3, 999999.5, 4294967295.5];
let n = 0, h = 7;
const add = t => { n++; h = Math.imul(h, 31) + hash(t) | 0; };
const seen = new Map(), set = new Set(), d = {};
for (const x of some) {
  add('' + x); add(`${x}`); add('n' + x); add(x + '!'); add(`<${x}>`); add(String(x).padStart(3, '0')); add(String(x).padEnd(4)); add(String(x));
  for (const y of some) {
    const k = `${x},${y}`;
    add(k); seen.set(k, (seen.get(k) ?? 0) + 1); set.add(`${x}${y}`); d[x + ':' + y] = n;
    if (!seen.has(`${x},${y}`) || !set.has('' + x + y)) console.log('missing', x, y);
  }
}
console.log(n, h, seen.size, set.size, Object.keys(d).length, hash([...seen.keys()].join()), hash([...set].join()), hash(Object.keys(d).join()));
// Running sums: whole, but not known to be small.
const walk = (steps, by) => { let p = { x: 0, y: 0 }; const been = new Set(['0,0']); for (let i = 0; i < steps; i++) { p = { x: p.x + by[i % 4].x, y: p.y + by[i % 4].y }; been.add(`${p.x},${p.y}`); } return been; };
for (const by of [[{ x: 1, y: 0 }, { x: 0, y: 1 }, { x: 1, y: 0 }, { x: 0, y: 1 }], [{ x: 1, y: 0 }, { x: 0, y: 1 }, { x: -1, y: 0 }, { x: 0, y: -1 }], [{ x: 0.5, y: 100 }, { x: 1, y: 333 }, { x: 2, y: 1 }, { x: 0.25, y: 0 }]]) {
  const been = walk(3000, by);
  console.log(been.size, hash([...been].join(' ')), been.has('3,3'), been.has('1,0'), been.has('0.5,100'));
}
