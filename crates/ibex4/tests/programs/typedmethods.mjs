// What typed arrays have beyond reading and writing, `this` for callbacks, and functions of built-in classes.
const t = (f) => {
  try {
    console.log(f());
  } catch (e) {
    console.log(e.name + ': ' + e.message);
  }
};
const odd = { valueOf: () => 7 };
function* count(n) {
  for (let i = 1; i <= n; i++) yield i * 100;
}

t(() => Uint8Array.from([1, 2, 300, -1, 2.9, NaN]));
t(() => Uint8Array.from({ length: 4 }, (_, i) => i * 70));
t(() => Float64Array.from({ length: 3 }));
t(() => Float64Array.from({ length: 3, 0: 5, 2: '7' }));
t(() => Int16Array.from({ length: -2 }, (x) => x));
t(() => Int16Array.from({}, (x) => x));
t(() => Uint16Array.from('12a3'));
t(() => Uint16Array.from('12a3', (c) => c.charCodeAt(0)));
t(() => Float32Array.from(new Set([1.5, 2.25, 0.1])));
t(() => Int32Array.from(count(3), (x, i) => x + i));
t(() => Int32Array.from(new Uint8Array([200, 100]), (x) => x * -2));
t(() => Uint8ClampedArray.from([-5, 1.5, 2.5, 300, NaN, '9', odd]));
t(() => Uint8Array.from([1, 2, 3], function (x) { return x * this.k; }, { k: 5 }));
t(() => Uint8Array.from([1], 5));
t(() => Uint8Array.of());
t(() => Uint8Array.of(1, 2, 300));
t(() => Float32Array.of(0.1, odd, '4'));
t(() => Array.of());
t(() => Array.of(7));
t(() => Array.of(1, 'x', null, [2]));
t(() => new Uint8Array(count(4)));
t(() => new Float64Array([odd, '1.5', null, undefined, true, , 4]));
t(() => new Uint8Array(new Float32Array([1.5, -1, 256.5])));
t(() => new Uint8Array(new Map([[1, 2]]).keys()));
t(() => new Uint8Array(2.7));
t(() => new Uint8Array(-1));

const bytes = new Uint8Array([5, 1, 200, 7]);
const reals = new Float64Array([2.5, -1, NaN, -0, 0, 1e300]);
t(() => bytes.map((x) => x * 2));
t(() => bytes.map((x, i, a) => a.length * 10 + i));
t(() => bytes.map(function (x) { return x + this.k; }, { k: 100 }));
t(() => reals.map(Math.abs));
t(() => reals.map((x) => (x > 0 ? 'x' : 1)));
t(() => bytes.filter((x) => x > 4));
t(() => bytes.filter((x) => x > 400));
t(() => bytes.filter(function (x) { return x < this.k; }, { k: 6 }));
t(() => reals.filter((x) => x === x));
t(() => reals.toSorted());
t(() => bytes.toSorted((a, b) => b - a));
t(() => bytes.toReversed());
t(() => bytes.with(1, 99));
t(() => bytes.with(-1, 999));
t(() => bytes.with(4, 0));
t(() => bytes.with(-5, 0));
t(() => bytes.with(0, odd));
t(() => bytes);
t(() => [bytes.length, bytes.byteLength, reals.byteLength, new Int16Array(5).byteLength]);
t(() => [Uint8Array.BYTES_PER_ELEMENT, Float64Array.BYTES_PER_ELEMENT, reals.BYTES_PER_ELEMENT]);
t(() => [typeof bytes.push, typeof bytes.concat, typeof bytes.splice, typeof bytes.flat, typeof bytes.pop]);
t(() => bytes.filter());
t(() => bytes.toSorted(5));

// Copies within, into one another, and parts.
t(() => new Uint8Array([1, 2, 3, 4, 5]).copyWithin(0, 3));
t(() => new Uint8Array([1, 2, 3, 4, 5]).copyWithin(1, 0));
t(() => new Uint8Array([1, 2, 3, 4, 5]).copyWithin(-2, 0, 3));
t(() => new Float32Array([1, 2, 3, 4, 5]).copyWithin(1, -3, -1));
t(() => [1, 2, 3, 4, 5].copyWithin(2, 0));
t(() => [1, , 3, 4, 5].copyWithin(2, 0, 2));
t(() => ['a', 'b', 'c'].copyWithin(9, 0));
t(() => ['a', 'b', 'c'].copyWithin(NaN, 1.9));
const into = new Int32Array(8);
t(() => into.set([1, 2.9, -3]));
t(() => into.set(bytes, 4));
t(() => into.set(['7', odd], 3));
t(() => into);
t(() => into.set(into.subarray(0, 4), 2));
t(() => into.set([1, 2], 7));
t(() => into.set([1], -1));
t(() => into);
t(() => into.slice(2, -2));
t(() => into.slice(5, 2));
t(() => { const a = new Uint8Array(4); a.set(new Float64Array([1.5, -1, 300, NaN])); return a; });
t(() => { const a = new Float32Array(3); a.set([0.1, 2], 1); return a; });
t(() => { const a = new Uint8ClampedArray(4); a.set([0.5, 1.5, 999, -4]); return a; });

// Two kinds at one place.
for (const a of [new Uint8Array([1, 250]), new Float64Array([1.5, 250]), [1.5, 250]]) {
  t(() => a.map((x) => x + 10.25));
  t(() => a.filter((x) => x > 2));
  t(() => a.toSorted((x, y) => y - x));
  t(() => a.with(0, 300));
  t(() => typeof a.push);
}

// `this` for callbacks, and what callbacks change.
const own = { k: 10, list: [] };
t(() => [1, 2].map(function (x) { return this.k * x; }, own));
t(() => [1, , 2].map(function (x) { return this.k * x; }, own));
t(() => [1, 20].filter(function (x) { return x > this.k; }, own));
t(() => [1, 20].some(function (x) { return x > this.k; }, own));
t(() => [1, 20].every(function (x) { return x > this.k; }, own));
t(() => [1, 20].find(function (x) { return x > this.k; }, own));
t(() => [1, 20].findIndex(function (x) { return x > this.k; }, own));
t(() => [1, 20].findLast(function (x) { return x < this.k; }, own));
t(() => [1, 20].findLastIndex(function (x) { return x < this.k; }, own));
t(() => [1, 2].flatMap(function (x) { return [x, this.k]; }, own));
t(() => Array.from([1, 2], function (x) { return x * this.k; }, own));
t(() => Array.from({ length: 2 }, function (_, i) { return i * this.k; }, own));
[3, 4].forEach(function (x, i) { this.list.push(x * i); }, own);
new Map([['a', 1], ['b', 2]]).forEach(function (x, k, m) { this.list.push(k + x + m.size); }, own);
new Set([5, 6]).forEach(function (x, k, s) { this.list.push(x + k + s.size); }, own);
t(() => own.list);
t(() => [1].map(function () { return typeof this; }));
t(() => [1].map(function () { return typeof this; }, 5));
t(() => { const m = new Map([[1, 1]]); m.forEach((x, k) => { if (k < 5) m.set(k + 1, x * 2); }); return m; });
t(() => { const s = new Set([1, 2, 3]); s.forEach((x) => { s.delete(x + 1); }); return s; });
t(() => new Map().forEach(5));
t(() => new Set([1]).forEach());

// Functions of classes that are in variables.
const A = Array, N = Number, P = Promise, X = String, U = Uint8Array;
t(() => A.from([1, 2]));
t(() => A.of(1, 2));
t(() => A.isArray([1, 2]));
t(() => [N.EPSILON, N.isInteger(5), N.parseFloat('1.5'), N.MAX_SAFE_INTEGER, N.MIN_VALUE]);
t(() => X.fromCharCode(65, 66));
t(() => typeof P.resolve(5));
t(() => [U.from([1, 2]), U.of(3), U.BYTES_PER_ELEMENT, U.name]);
const pick = (i) => [Array, Number, String, Int16Array][i];
t(() => [typeof pick(1).isInteger, typeof pick(1).isArray, typeof pick(0).isArray, typeof pick(3).from, pick(3).BYTES_PER_ELEMENT, pick(1).EPSILON]);
t(() => pick(0).nothing);
const names = ['byteLength', 'BYTES_PER_ELEMENT', 'length', 'push', 'nothing'];
t(() => names.map((n) => typeof reals[n] + ' ' + (typeof reals[n] === 'number' ? reals[n] : '')));
