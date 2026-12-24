// `from` with lists, with what only has a `length`, and with neither.
const t = (f) => { try { console.log(f()); } catch (e) { console.log(e.name + ': ' + e.message); } };
class A { a = 1; b() { return 1; } *[Symbol.iterator]() { yield 5; } } class C { a = 2; }
for (const x of [new A(), new C()]) { t(() => Array.from(x).length); t(() => Array.from(x)); t(() => Array.from(x, (y) => y + 1)); t(() => [...x]); }
t(() => Array.from({})); t(() => Array.from({ a: 1 })); t(() => Array.from({ length: 2 })); t(() => Array.from({ length: '2', 0: 'a' })); t(() => Array.from(5)); t(() => Array.from(true)); t(() => Array.from(() => 1)); t(() => Array.from(null)); t(() => Array.from(undefined));
for (const x of [{ length: 2, 1: 5 }, { q: 1 }, 'abc', [1, 2], new Set([4]), 7, null, new A()]) t(() => Array.from(x));
for (const x of [{ q: 1 }, 'abc', new A()]) t(() => Array.from(x, (y, i) => [y, i]));
class E { a = 1; get length() { return 2; } } class F { *[Symbol.iterator]() { yield 5; } } class G extends F { } class H { get [Symbol.iterator]() { console.log('got'); return () => [7, 8].values(); } }
for (const x of [new E(), new G(), new H(), { length: 3 }]) { t(() => Uint8Array.from(x).length); t(() => Uint8Array.from(x, () => 3)); t(() => Array.from(x)); }
t(() => Uint8Array.from({ length: 2, 0: 9 })); t(() => Uint8Array.from('123')); t(() => Uint8Array.from(new Set([1, 2]), (x) => x * 2)); t(() => Float64Array.from({ length: 2 }, (_, i) => i / 2));
for (const x of ['12', [3, 4], { length: 1, 0: 5 }]) t(() => Float32Array.from(x));
t(() => Array.from((a, b) => 1)); t(() => Array.from(new Error('x'))); t(() => Array.from(/a/)); t(() => Array.from(Promise.resolve(1))); t(() => Array.from(JSON.parse('{"length":2,"1":5}'))); t(() => Array.from(JSON.parse('[1,2]'))); t(() => Array.from(Object.create(null))); t(() => Array.from(Math.max));
