// What `typeof` proves, and how many arguments built-in functions say they expect.
const show = (x) => typeof x === 'string' ? x : x === null || typeof x !== 'object' ? (typeof x === 'function' ? 'fn ' + x.length + x.name : String(x)) : typeof x.length === 'number' ? 'arr' + x.length : 'obj';
class K { constructor(a, b) {} } for (const x of ['a', 1, null, undefined, String, [1], {}, [].map, new Map(), K, new K(), (a) => a, JSON.parse('{"length":5}'), JSON.parse('[1]'), true]) console.log(show(x));
const size = (x) => { if (typeof x === 'object') return x === null ? 'null' : Object.keys(x).length; if (typeof x !== 'object' && typeof x !== 'function') return typeof x; return x.length; };
for (const x of ['a', 1, null, String, [1], {}, [].reduce, JSON.stringify, Math.max, Array, Object.keys]) console.log(size(x));
const curry = (f) => (a) => f.length > 1 ? (b) => f(a, b) : f(a); console.log(curry(Math.max)(3)(5), curry(Math.abs)(-2), [].concat.length, ''.split.length, Map.length, 'x'.at.length, parseInt.length);
const all = [Math.min, 'text', [1, 2]]; console.log(all.map((x) => x.length)); let o = {}; if (typeof o === 'object' && o) o.f = 1; console.log(o);
