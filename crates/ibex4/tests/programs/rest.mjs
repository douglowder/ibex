// Patterns that take properties by keys known only at run time, and the rest of an object without them.
const omit = (o, k) => { const { [k]: _, ...rest } = o; return rest; };
console.log(omit({ a: 1, b: 2, c: 3 }, 'b'), omit({ a: 1 }, 'zz'), omit({ x: 'y', 1: 'one' }, 1), omit({ x: 'y', 1: 'one' }, '1'), omit({ null: 1, undefined: 2 }, null));
let n = 0; const key = () => 'k' + n++; for (let i = 0; i < 3; i++) { const { [key()]: a, [key()]: b = 'none', c, ...r } = { k0: 1, k1: 2, k2: 3, c: 4, k5: 5, d: 6 }; console.log(a, b, c, r, Object.keys(r).length); }
{ let a, r; const k = 'q'; ({ [k]: a, x: a, ...r } = { q: 1, x: 2, y: 3 }); console.log(a, r); }
class P { constructor() { this.a = 1; this.b = 2; } get g() { return 5; } } console.log(omit(new P(), 'a'));
const { [Object.keys({ z: 1 })[0]]: z, ...others } = { z: 9, y: 8 }; console.log(z, others, others.y, others.z);
const o = Object.freeze({ a: 1, b: -0 }); const def = (k, d) => { try { return Object.defineProperty(o, k, d) === o; } catch (e) { return e.message; } };
console.log(def('a', { value: 1 }), def('a', { value: 2 }), def('a', { value: 1, writable: false }), def('a', { value: 1, writable: true }), def('a', { enumerable: false }), def('a', { enumerable: true }), def('a', {}), def('b', { value: 0 }), def('b', { value: -0 }), def('c', { value: 0 }));
const p = {}; Object.defineProperty(p, 'x', { value: 1, writable: true }); try { Object.defineProperty(p, 'x', { value: 2 }); p.x = 3; Object.defineProperty(p, 'x', { writable: false }); console.log(p.x); p.x = 4; } catch (e) { console.log(e.message, p.x, p); }
