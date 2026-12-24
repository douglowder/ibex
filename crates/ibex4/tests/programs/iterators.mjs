// Iterators and functions as text and as numbers, and how iterators are printed.
const m = new Map([[1, 'a'], [{ x: 1 }, [2]]]), s = new Set(['q', 2]); function* g() { yield 1; }
console.log([1, 2].keys());
console.log([1, 2].values(), [1].entries());
console.log(m.keys());
console.log(m.values());
console.log(m.entries());
console.log(s.values());
console.log(s.keys());
console.log(s.entries());
console.log(g());
console.log('abc'.matchAll(/b/g));
console.log([m.keys()], { it: [1].keys() }, [[[m.keys()]]]);
console.log('' + [1].keys(), `${m.keys()}`, String(s.entries()), String(g()), `${'a'.matchAll(/a/g)}`);
console.log(new Map().keys(), new Set().values());
{ const k = m.keys(); k.next(); console.log(k); }
console.log(Object.keys([1].keys()), typeof m.keys(), JSON.stringify([1].keys()), JSON.stringify({ a: m.entries() }), JSON.stringify(g()));
console.log(+[1].keys(), [1].keys() + 1);
console.log(new Set(Array.from({ length: 120 }, (_, i) => i)).values());
console.log(Promise.resolve(1), [Promise.reject(1).catch(() => 2)], { p: new Promise(() => {}) });
console.log(+((x) => x), +Math.max, -String, isNaN(class {}), Number(() => 1), (() => 1) * 2, (() => 1) | 0);
console.log(Math.max(() => 1, 2), [() => 1, 2].indexOf(2), new Float64Array([() => 1])[0], (() => 1) > 1, (() => 1) == 1);
console.log(s.entries(), [[[s.entries()]]], [[[[1].keys()]]], [[s.values()]], new Map([[1, m.keys()]]));
console.log([m.entries(), m.entries().next()], Array.from({ length: 200 }, (_, i) => i).values());
console.log(new Map(Array.from({ length: 105 }, (_, i) => [i, i])).entries());
console.log(new Map([['a long key number one', 'a long value number one'], ['a long key number two', 'a long value number two']]).entries());
console.log(new Map([['a long key number one', 'a long value number one'], ['a long key number two', 'a long value number two'], ['c'.repeat(20), 1]]).keys());
