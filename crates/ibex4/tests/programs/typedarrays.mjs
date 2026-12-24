// Every operation on every kind of typed array.
const t = (f) => { try { console.log(f()); } catch (e) { console.log(e.name + ': ' + e.message); } };
const makeInt8Array = (i) => { const a = i > 1 ? new Int8Array(4) : new Int8Array([1, -1, 300, 2.7, NaN, 70000]); if (i === 1) a[0] = 1000; return a; };
const makeUint8Array = (i) => { const a = i > 1 ? new Uint8Array(4) : new Uint8Array([1, -1, 300, 2.7, NaN, 70000]); if (i === 1) a[0] = 1000; return a; };
const makeUint8ClampedArray = (i) => { const a = i > 1 ? new Uint8ClampedArray(4) : new Uint8ClampedArray([1, -1, 300, 2.7, NaN, 70000]); if (i === 1) a[0] = 1000; return a; };
const makeInt16Array = (i) => { const a = i > 1 ? new Int16Array(4) : new Int16Array([1, -1, 300, 2.7, NaN, 70000]); if (i === 1) a[0] = 1000; return a; };
const makeUint16Array = (i) => { const a = i > 1 ? new Uint16Array(4) : new Uint16Array([1, -1, 300, 2.7, NaN, 70000]); if (i === 1) a[0] = 1000; return a; };
const makeInt32Array = (i) => { const a = i > 1 ? new Int32Array(4) : new Int32Array([1, -1, 300, 2.7, NaN, 70000]); if (i === 1) a[0] = 1000; return a; };
const makeUint32Array = (i) => { const a = i > 1 ? new Uint32Array(4) : new Uint32Array([1, -1, 300, 2.7, NaN, 70000]); if (i === 1) a[0] = 1000; return a; };
const makeFloat32Array = (i) => { const a = i > 1 ? new Float32Array(4) : new Float32Array([1, -1, 300, 2.7, NaN, 70000]); if (i === 1) a[0] = 1000; return a; };
const makeFloat64Array = (i) => { const a = i > 1 ? new Float64Array(4) : new Float64Array([1, -1, 300, 2.7, NaN, 70000]); if (i === 1) a[0] = 1000; return a; };
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => a); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => a.length); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => a.length); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => [a[0], a[1], a[2], a[3], a[4], a[9], a[-1]]); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => [a[0], a[1], a[2], a[3], a[4], a[9], a[-1]]); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => [a.at(0), a.at(-1), a.at(9), a.at(-9), a.at(NaN)]); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => [a.at(0), a.at(-1), a.at(9), a.at(-9), a.at(NaN)]); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => a.slice(1)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => a.slice(1)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a.slice(-2, -1)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => a.slice(-2, -1)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => a.slice(9)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => a.slice(9)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => a.subarray(1, 3)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => a.subarray(1, 3)); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => a.subarray(-2)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => a.subarray(-2)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => (a.subarray(1).fill(9), a)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => (a.subarray(1).fill(9), a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => a.fill(7)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => a.fill(7)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => a.fill(-1, 1, 3)); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => a.fill(-1, 1, 3)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => a.fill(300.5)); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => a.fill(300.5)); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => (a.set([5, 6], 1), a)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => (a.set([5, 6], 1), a)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => (a.set([5, 6], 4), a)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => (a.set([5, 6], 4), a)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => (a.set(new Float64Array([1.5, 2.5])), a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => (a.set(new Float64Array([1.5, 2.5])), a)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => (a.set(a.subarray(0, 2), 1), a)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => (a.set(a.subarray(0, 2), 1), a)); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => a.indexOf(1)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => a.indexOf(1)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => a.indexOf(-1)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a.indexOf(-1)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => a.includes(NaN)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => a.includes(NaN)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => a.includes(1)); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => a.includes(1)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => a.lastIndexOf(1)); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => a.lastIndexOf(1)); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => a.join()); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => a.join()); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a.join('|')); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => a.join('|')); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => [...a]); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => [...a]); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => [0, ...a, 1]); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => [0, ...a, 1]); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => a.reduce((x, y) => x + y)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => a.reduce((x, y) => x + y)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => a.reduce((x, y) => x + y, '')); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a.reduce((x, y) => x + y, '')); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => a.find((x) => x > 1)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => a.find((x) => x > 1)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => a.findIndex((x) => x > 1)); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => a.findIndex((x) => x > 1)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => a.findLast((x) => x > 0)); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => a.findLast((x) => x > 0)); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => a.some((x) => x > 100)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => a.some((x) => x > 100)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a.every((x) => x > 100)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => a.every((x) => x > 100)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => (() => { let s = ''; a.forEach((x, k) => { s += k + ':' + x + ' '; }); return s; })()); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => (() => { let s = ''; a.forEach((x, k) => { s += k + ':' + x + ' '; }); return s; })()); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => a.sort()); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => a.sort()); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => a.sort((x, y) => y - x)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => a.sort((x, y) => y - x)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => a.reverse()); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a.reverse()); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => [...a.keys()]); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => [...a.keys()]); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => [...a.entries()]); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => [...a.entries()]); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => [...a.values()]); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => [...a.values()]); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => Array.from(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => Array.from(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => Array.from(a, (x) => x * 2)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => Array.from(a, (x) => x * 2)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => Object.keys(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => Object.keys(a)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => Object.values(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => Object.values(a)); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => Object.entries(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => Object.entries(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => JSON.stringify(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => JSON.stringify(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => JSON.stringify({ a })); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => JSON.stringify({ a })); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => String(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => String(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => `${a}`); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => `${a}`); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => (a[1] = 'x', a)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => (a[1] = 'x', a)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => (a[1] = '12', a)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => (a[1] = '12', a)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => (a[1] = null, a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => (a[1] = null, a)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => (a[1] = undefined, a)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => (a[1] = undefined, a)); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => (a[1] = true, a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => (a[1] = true, a)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => (a[1] = [7], a)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => (a[1] = [7], a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => (a[1] = 1e10, a)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => (a[1] = 1e10, a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => (a[1] = -1.5, a)); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => (a[1] = -1.5, a)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => (a[99] = 1, a[99])); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => (a[99] = 1, a[99])); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => (a[0] += 5, a)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => (a[0] += 5, a)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a[0]++ + a[0]); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => a[0]++ + a[0]); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => [a[0] / 2, a[0] % 7, a[0] | 0, a[0] >>> 0, -a[0], ~a[0]]); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => [a[0] / 2, a[0] % 7, a[0] | 0, a[0] >>> 0, -a[0], ~a[0]]); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => (a[1] = a[0] * 1000, a)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => (a[1] = a[0] * 1000, a)); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => 0 in a); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => 0 in a); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => 9 in a); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => 9 in a); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => Math.max(...a)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => Math.max(...a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => Math.min(...a.subarray(0, 2))); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => Math.min(...a.subarray(0, 2))); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => typeof a); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => typeof a); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => Array.isArray(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => Array.isArray(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => (() => { let n = 0; for (const x of a) n += x; return n; })()); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => (() => { let n = 0; for (const x of a) n += x; return n; })()); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => (() => { let n = ''; for (const x in a) n += x; return n; })()); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => (() => { let n = ''; for (const x in a) n += x; return n; })()); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => (() => { let n = 0; for (let i = 0; i < a.length; i++) n += a[i]; return n; })()); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => (() => { let n = 0; for (let i = 0; i < a.length; i++) n += a[i]; return n; })()); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => (([x, y = 5, ...z]) => [x, y, z])(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => (([x, y = 5, ...z]) => [x, y, z])(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => (() => { const { length, 0: z, 9: q = 'none' } = a; return [length, z, q]; })()); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => (() => { const { length, 0: z, 9: q = 'none' } = a; return [length, z, q]; })()); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => structuredClone(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => structuredClone(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => a.toString()); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => a.toString()); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => a[0] === a[1]); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => a[0] === a[1]); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => a[0] < a[1]); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => a[0] < a[1]); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a[1.5]); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => a[1.5]); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => a['0']); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => a['0']); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => a['x']); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => a['x']); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => [a, a].length); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => [a, a].length); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => [a].concat(a).length); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => [a].concat(a).length); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => new Set(a).size); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => new Set(a).size); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => new Map([[a, 1]]).get(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => new Map([[a, 1]]).get(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => [a[0], 'x', a[1]].join()); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => [a[0], 'x', a[1]].join()); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => Number(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => Number(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a == a.subarray(0)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => a == a.subarray(0)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => (a.foo = 5, a.foo)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => (a.foo = 5, a.foo)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => new Uint8Array(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => new Uint8Array(a)); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => new Float64Array(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => new Float64Array(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => new Int16Array(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => new Int16Array(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => new Uint8ClampedArray(a)); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => new Uint8ClampedArray(a)); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => new Array(a).length); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => new Array(a).length); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => isNaN(a[4])); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => isNaN(a[4])); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => Number.isInteger(a[3])); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => Number.isInteger(a[3])); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a[3].toFixed(2)); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => a[3].toFixed(2)); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => ((x) => x)(a[2])); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => ((x) => x)(a[2])); }
for (let i = 0; i < 3; i++) { const a = makeFloat32Array(i); t(() => (() => { const o = { v: a[0] }; o.v = a[1]; return o; })()); }
for (let i = 0; i < 3; i++) { const a = makeUint32Array(i); t(() => (() => { const o = { v: a[0] }; o.v = a[1]; return o; })()); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => (() => { const f = () => a[2]; return f() + f(); })()); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => (() => { const f = () => a[2]; return f() + f(); })()); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => a.length > 2 && a[2]); }
for (let i = 0; i < 3; i++) { const a = makeInt32Array(i); t(() => a.length > 2 && a[2]); }
for (let i = 0; i < 3; i++) { const a = makeUint8Array(i); t(() => a.length = 5); }
for (let i = 0; i < 3; i++) { const a = makeInt8Array(i); t(() => a.length = 5); }
for (let i = 0; i < 3; i++) { const a = makeUint8ClampedArray(i); t(() => a.hasOwnProperty(0)); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => a.hasOwnProperty(0)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => a.findLastIndex((x) => x === a[0])); }
for (let i = 0; i < 3; i++) { const a = makeFloat64Array(i); t(() => a.findLastIndex((x) => x === a[0])); }
for (let i = 0; i < 3; i++) { const a = makeUint16Array(i); t(() => a.reduceRight((x, y) => x + '/' + y)); }
for (let i = 0; i < 3; i++) { const a = makeInt16Array(i); t(() => a.reduceRight((x, y) => x + '/' + y)); }
const a = new Uint8Array([5, 6]), f = new Float32Array([1.5]), z = [7, 8];
console.log(Object.values(a), Object.entries(f));
{ const { 0: x, 1: y, 5: w = 'none', length } = a; console.log(x, y, w, length); }
{ const { 0: x, 1: y, 5: w = 'none', length } = z; console.log(x, y, w, length); }
{ const { 0: x, 1: y, 5: w = 'none', length } = 'hi'; console.log(x, y, w, length); }
for (const v of [a, f, z, 'hi']) { const { 0: x, 5: w = 'none' } = v; console.log(x, w); }
for (const v of [a, f, z, 'hi']) { const k = '0'; console.log(v[k], v['1'], Object.values(v), { ...(typeof v === 'string' ? {} : { v }) }.v?.[0]); }
console.log(a['0'], a?.['1'], f['0'], Object.entries(z), Object.values('hi'));
try { a.length = 5; } catch (e) { console.log(e.message); } try { z.length = -1; } catch (e) { console.log(e.message); }
