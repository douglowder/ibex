// Collections made from the program's own iterators take each entry apart when it comes.
let out = []; const log = (x, v) => { out.push(x); return v; };
const t = (n, f) => { out = []; let r; try { r = f(); r = r instanceof Map ? 'Map ' + JSON.stringify([...r]) : r instanceof Set ? 'Set ' + JSON.stringify([...r]) : JSON.stringify(r); } catch (e) { r = e.name + ': ' + e.message; } console.log(n, out.join(), r); };
function* again() { const e = ['a', 1]; try { yield e; log('b'); e[0] = 'b'; e[1] = 2; yield e; log('c'); e[0] = 'c'; e[1] = 3; yield e; } finally { log('end'); } }
function* bad(x) { try { yield ['a', 1]; log('second'); yield x; log('third'); yield ['c', 3]; } finally { log('end'); } }
function* worse() { try { yield ['a', 1]; yield 5; } finally { throw new RangeError('from finally'); } }
function* throws() { try { yield ['a', 1]; throw new RangeError('inside'); } finally { log('end'); } }
function* getters() { try { yield { get 0() { return log('k', 'x'); }, get 1() { return log('v', 1); } }; yield { get 0() { throw new RangeError('key'); } }; } finally { log('end'); } }
function* named() { try { yield [{ toString() { return log('name', 'x'); } }, 1]; yield [{ toString() { throw new RangeError('name'); } }, 2]; yield ['y', 3]; } finally { log('end'); } }
const own = (gen) => ({ [Symbol.iterator]: gen });
for (const make of [(x) => new Map(x), (x) => Object.fromEntries(x)]) {
  t(1, () => make(again())); t(2, () => make(own(again)));
  for (const x of [5, 'text', null, undefined, {}, [], ['only'], () => 1]) { t(3, () => make(bad(x))); t(4, () => make(own(() => bad(x)))); }
  t(5, () => make(worse())); t(6, () => make(throws())); t(7, () => make(getters())); t(8, () => make(named()));
  t(9, () => make([['a', 1], 5, ['c', 3]])); t(10, () => make(new Map([['a', 1], ['b', 2]]))); t(11, () => make(new Map([['a', 1]]).entries())); t(12, () => make(new Set([['a', 1], ['b', 2]])));
  t(13, () => make(new Set(['ab']))); t(14, () => make('ab')); t(15, () => make([['a', 1], ['a', 2]].values())); t(16, () => make({})); t(17, () => make(5)); t(18, () => make([, ['a', 1]]));
  t(19, () => { let i = 0; const it = { next: () => ({ done: i > 2, value: i > 1 ? log('bad', i++) : ['k' + i, i++] }), return() { log('return'); return {}; } }; return make({ [Symbol.iterator]: () => it }); });
  t(20, () => { let i = 0; const it = { next: () => ({ done: i > 2, value: i > 1 ? log('bad', i++) : ['k' + i, i++] }), return() { throw new RangeError('from return'); } }; return make({ [Symbol.iterator]: () => it }); });
  t(21, () => { const a = [['a', 1], { get 0() { a.push(['c', 3]); a[2][1] = 9; return 'b'; }, 1: 2 }]; return make(a); });
  t(22, () => { const a = [{ get 0() { a.length = 1; return 'b'; }, 1: 2 }, ['c', 3]]; return make(a); });
}
t(30, () => new Set(again()).size); t(31, () => new Set(throws())); t(32, () => new Set(own(again)).size);
t(33, () => { const m = new Map([['a', 1], ['b', 2]]); return new Map((function* () { for (const [k, v] of m) { if (k === 'a') m.set('c', 3); yield [k, v]; } })()); });
