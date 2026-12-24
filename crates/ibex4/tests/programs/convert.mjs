// Built-ins that turn an object into text or a number call the methods that the program gives it.
const calls = [];
class T { constructor(t) { this.t = t; } toString() { calls.push('s' + this.t); return this.t; } }
class N { constructor(n) { this.n = n; } valueOf() { calls.push('n' + this.n); return this.n; } }
const show = (n, f) => { let r; try { r = f(); } catch (e) { r = e.name + ': ' + e.message; } console.log(n, r, calls.splice(0).join()); };
show('test', () => /b/.test(new T('abc')));
show('exec', () => /b(.)/.exec(new T('abc'))[1]);
show('fromEntries', () => Object.fromEntries([[new T('k'), 1], ['z', 2]]));
show('slice', () => [1, 2, 3, 4].slice(new N(1), new N(3)));
show('splice', () => [1, 2, 3, 4].splice(new N(1), new N(2), 'x'));
show('at', () => [1, 2, 3].at(new N(-1)));
show('fill', () => [1, 2, 3].fill(0, new N(1), new N(2)));
show('indexOf', () => [1, 2, 1].indexOf(1, new N(1)));
show('includes', () => [1, 2, 3].includes(1, new N(1)));
show('join', () => [1, 2].join(new T('-')));
show('join2', () => [new T('a'), [new T('b')]].join());
show('hasOwn', () => Object.hasOwn({ a: 1 }, new T('a')));
show('hasOwnProperty', () => ({ a: 1 }).hasOwnProperty(new T('a')));
show('parse', () => JSON.parse(new T('[1]')));
show('parseInt', () => parseInt(new T('12px')));
show('Number', () => Number(new N(4)) + Number(new T('5')));
show('String', () => String(new T('a')) + String(new N(1)));
show('padStart', () => 'a'.padStart(new N(3), new T('xy')));
show('split', () => 'a-b'.split(new T('-')));
show('indexOf text', () => 'abc'.indexOf(new T('c')));
show('replace', () => 'abc'.replace(new T('b'), new T('[$&]')));
show('repeat', () => 'ab'.repeat(new N(2)));
show('concat', () => 'ab'.concat(new T('c'), new N(2)));
show('toFixed', () => (1.25).toFixed(new N(1)));
show('toString', () => (255).toString(new N(16)));
show('max', () => Math.max(new N(3), new N(7)));
show('floor', () => Math.floor(new N(3.5)));
show('fromCharCode', () => String.fromCharCode(new N(65), new N(66)));
show('typed', () => new Uint8Array([new N(3), new N(4)]));
show('typed set', () => { const a = new Uint8Array(3); a.set([new N(5)], new N(1)); a[0] = new N(9); return a; });
show('error', () => new Error(new T('m')).message);
show('template', () => `${new T('a')}${new N(1)}` + new T('b') + new N(2));
show('compare', () => [new N(1) < new N(2), new T('a') < new T('b'), new N(1) == 1, new T('a') == 'a']);
show('key', () => { const o = { a: 1 }; o[new T('b')] = 2; return [o[new T('a')], o, new T('a') in o, delete o[new T('a')], o]; });
show('flat', () => [[1, [2]]].flat(new N(1)));
show('isNaN', () => [isNaN(new N(NaN)), isFinite(new N(1)), Number.isInteger(new N(1))]);
show('with', () => [1, 2].with(new N(0), 5));
show('toSpliced', () => [1, 2].toSpliced(new N(0), new N(1)));
show('lastIndexOf', () => [1, 2, 1].lastIndexOf(1, new N(1)));
show('localeCompare', () => 'a'.localeCompare(new T('b')));
show('search', () => 'abc'.search(new T('c')));
show('match', () => 'abc'.match(new T('c'))[0]);
show('regexp', () => new RegExp(new T('a+'), new T('g')).source);
show('array', () => Array.from({ length: new N(2) }, (_, i) => i));
show('unary', () => [+new N(1), -new N(2), ~new N(3), new N(5) | 0, new N(5) * new N(2), new N(2) ** new N(3), !new N(0)]);
show('inc', () => { let x = new N(1); x++; const o = { y: new N(3) }; o.y -= 1; return [x, o.y]; });
show('date', () => 'abcdef'.substring(new N(1), new N(3)) + 'abcdef'.at(new N(-1)) + 'abc'.charAt(new N(1)) + 'abc'.charCodeAt(new N(1)) + 'abc'.slice(new N(1)));
show('startsWith', () => ['abc'.startsWith(new T('a')), 'abc'.endsWith(new T('c')), 'abc'.includes(new T('b')), 'abc'.lastIndexOf(new T('c'))]);
// Sorting by text, and with a function that may be missing.
class Named { constructor(k) { this.k = k; } toString() { return this.k; } }
console.log([new Named('b'), new Named('a'), new Named('c')].sort().map((x) => x.k), [{ toString() { return 'z'; } }, { toString() { return 'y'; } }].sort().map((x) => x.toString()));
console.log([new Named('b'), new Named('a')].toSorted().map((x) => x.k), [[2, 1], [1, 5], [10]].sort());
const pick = (n) => n > 1 ? (a, b) => b - a : undefined;
console.log([3, 10, 2].sort(pick(1)), [3, 10, 2].sort(pick(2)), [3, 10, 2].toSorted(pick(1)), [3, 10, 2].toSorted(pick(2)));
// Typed arrays are sorted by value.
console.log(new Int8Array([3, -1, 200, 0]).sort(), new Uint8Array([3, -1, 200, 0]).sort(), new Uint8ClampedArray([3, -1, 300, 0]).sort(), new Int16Array([3, -1, 40000, 0]).sort(), new Uint16Array([3, -1, 40000, 0]).sort());
console.log(new Int32Array([10, 9, 1, -5]).sort(), new Uint32Array([10, 9, 1, -5]).sort(), new Float32Array([1.5, NaN, -0, 0, -Infinity, 10, 9]).sort(), new Float64Array([1.5, -NaN, 0, -0, -Infinity, 10, 9]).sort());
const f = new Float64Array(1000); for (let i = 0; i < 1000; i++) f[i] = Math.sin(i) * 100; const g = f.slice(); f.sort(); g.sort((a, b) => a - b); let ok = true; for (let i = 0; i < 1000; i++) if (f[i] !== g[i]) ok = false; console.log(ok, f.sort() === f, new Float64Array(0).sort(), f.subarray(3, 6).sort()[0] === f[3]);
console.log([10, 9, 1].sort(), [10, 9, 1].sort(undefined), ['b', undefined, 'a'].sort(), [3, null, undefined, 'x', true].sort());
class Pair { constructor(x) { this.x = x; } valueOf() { return this.x; } } console.log(String(new Pair(3)), `${new Pair(4)}`, new Pair(5) + '', new Pair(6) + 1, [new Pair(7)].join(), 'a'.concat(new Pair(8)), { [new Pair(1)]: 1 }, new Pair(3) > new Pair(2), +new Pair(9));
class Never { toString() { return {}; } valueOf() { return []; } } try { console.log(String(new Never())); } catch (e) { console.log(e.name, e.message); } try { console.log(+new Never()); } catch (e) { console.log(e.name, e.message); } try { console.log(new Never() + 'x'); } catch (e) { console.log(e.name, e.message); }
console.log(Array.from({ length: 2.9 }, (_, i) => i), Array.from({ length: '3' }, (_, i) => i), Array.from({ length: undefined }), Array.from({ length: -1 }), Array.from({}), Array.from({ length: 2, 0: 'a', 1: 'b' }));
