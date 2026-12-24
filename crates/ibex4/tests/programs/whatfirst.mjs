// Destructuring: what runs in which order, and what happens when there's nothing to take apart.
let out = []; const log = (x, v) => { out.push(x); return v; };
const t = (n, f) => { out = []; let r; try { r = JSON.stringify(f()); } catch (e) { r = e.name + ': ' + e.message; } console.log(n, out.join(), r); };
const src = () => ({ get p() { log('get p'); return 1; }, get q() { log('get q'); }, get r() { log('get r'); return { z: 5 }; } });
const key = (k) => ({ toString() { log('key ' + k); return k; } });
function* gen() { log('start'); try { yield log('one', 1); yield log('two', undefined); yield log('three', 3); } finally { log('end'); } }
for (const v of [src, () => null, () => undefined, () => 5, () => 'text']) {
  t(1, () => { const o = {}; ({ p: log('t', o).x, q: o[log('k', 'y')] = log('d', 2) } = v()); return o; });
  t(2, () => { const o = {}; ({ [log('n', 'p')]: log('t', o).x, [key('q')]: o[key('y')] = log('d', 2) } = v()); return o; });
  t(3, () => { const { [log('n', 'p')]: x, [key('q')]: y = log('d', 2) } = v(); return [x, y]; });
  t(4, () => { const { p: x = log('d', 1), ...rest } = v(); return [x, rest]; });
  t(5, () => { const o = {}; ({ ...log('t', o).x } = v()); return o; });
  t(6, () => { const o = {}; ({ p: o.a, ...o[log('k', 'b')] } = v()); return o; });
  t(7, () => { const {} = v(); return 1; });
  t(8, () => { ({} = v()); return 1; });
  t(9, () => { const { ...x } = v(); return x; });
  t(10, () => { const o = {}; ({ r: { z: log('t', o).x } } = v()); return o; });
  t(11, () => { let p, q; ({ p, q = log('d', 3) } = v()); return [p, q]; });
  t(12, () => { const k = key('p'), { [k]: x, ...rest } = v(); return [x, rest]; });
}
for (const v of [gen, () => [1, undefined, 3], () => 'ab', () => null, () => 5]) {
  t(20, () => { const o = {}; [log('t', o).x, o[log('k', 'y')] = log('d', 2)] = v(); return o; });
  t(21, () => { const o = {}; [log('t', o).x, , ...log('u', o).z] = v(); return o; });
  t(22, () => { const o = {}; [...log('u', o)[log('k', 'z')]] = v(); return o; });
  t(23, () => { const o = null; [log('a', {}).x, log('t', o).x] = v(); return o; });
  t(24, () => { [log('a', {}).x, (() => { throw new RangeError('in the target'); })().x] = v(); });
  t(25, () => { [log('a', {}).x, ...(() => { throw new RangeError('in the rest'); })().x] = v(); });
  t(26, () => { let a, b; [a, [b] = [log('d', 4)]] = v(); return [a, b]; });
  t(27, () => { const a = [1, 2]; [a[1], a[0]] = a; return a; });
  t(28, () => { let i = 0; const a = []; [a[i++], a[i++], a[i++] = i] = v(); return [i, a]; });
}
t(30, () => { let o = { x: 1 }; const first = o; ({ get p() { o = { y: 2 }; return 7; } }); ({ p: o.z } = { get p() { o = { y: 2 }; return 7; } }); return [first, o]; });
t(31, () => { const o = { set x(v) { log('set ' + v); } }; ({ p: o.x, q: o.x } = src()); [o.x, o.x] = [1, 2]; return 0; });
t(32, () => { const r = []; for ([log('t', r)[r.length]] of [[1], [2]]) log('turn'); return r; });
t(33, () => { const r = {}; for ({ p: r[log('k', 'x')] = 4 } of [{ p: 1 }, {}]) log('turn ' + r.x); return r; });
t(34, () => ({ [log('a', 'x')]: log('b', 1), [key('y')]: log('c', 2), [log('d', 3)]: log('e', 3), [key('z')]() {} }));
t(35, () => ({ [key('y')]: (() => { throw new RangeError('value'); })() }));
t(36, () => ({ [{ toString() { throw new RangeError('key'); } }]: log('value', 1) }));
