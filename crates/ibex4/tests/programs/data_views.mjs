const t = (f) => { try { console.log(f()) } catch (e) { console.log(e.name + ': ' + e.message) } };
const b = new ArrayBuffer(16);
t(() => new DataView(b)); t(() => new DataView(b, 4, 2)); t(() => ({ a: { b: { c: new DataView(b) } } })); t(() => { const d = new DataView(b); d.x = 1; return d });
t(() => DataView(b)); t(() => new DataView()); t(() => new DataView({})); t(() => new DataView(new Uint8Array(3))); t(() => new DataView(b, -1)); t(() => new DataView(b, 17)); t(() => new DataView(b, 16)); t(() => new DataView(b, 4, 13)); t(() => new DataView(b, 4, -1)); t(() => new DataView(b, '3', '2').byteLength); t(() => new DataView(b, 1.9, 2.9)); t(() => new DataView(b, 20, 1)); t(() => new DataView(b, Infinity)); t(() => new DataView(b, 4, Infinity)); t(() => new DataView(b, undefined, undefined).byteLength); t(() => new DataView(b, null, null).byteLength);
const d = new DataView(b, 2, 10);
t(() => d.getInt8()); t(() => d.getInt8(-1)); t(() => d.getInt8(10)); t(() => d.getInt32(7)); t(() => d.getInt32(NaN)); t(() => d.getInt32('2')); t(() => d.getInt32(2 ** 53)); t(() => d.getInt32(1.9)); t(() => d.getInt32(Infinity)); t(() => d.getInt32({ valueOf() { return 3 } })); t(() => d.setInt8()); t(() => d.setInt8(3)); t(() => d.setInt8(100, 1)); t(() => d.setInt8(-1, 1));t(() => d.setInt32(1, 'x'));
t(() => [d.byteLength, d.byteOffset, d.buffer === b, typeof d, String(d), Object.prototype.toString.call(d), JSON.stringify(d), Object.keys(d), d.constructor.name, d instanceof DataView, ArrayBuffer.isView(d)]);
t(() => { d.byteLength = 2 }); t(() => { d.buffer = 2 }); t(() => 'byteLength' in d); t(() => Object.hasOwn(d, 'byteLength')); t(() => DataView.length + DataView.name); t(() => ['getInt8', 'getInt16', 'setInt8', 'setInt16', 'getFloat64', 'setFloat64', 'setBigInt64'].map((n) => n + DataView.prototype[n].length + DataView.prototype[n].name).join());
t(() => DataView.prototype.getInt8.call({}, 1)); t(() => DataView.prototype.getInt8.call(undefined, 1)); t(() => DataView.prototype.byteLength);
t(() => { d.setFloat32(0, 1.1); return [d.getUint32(0), d.getFloat32(0), d.getFloat32(0, true), d.getUint8(1)] }); t(() => { d.setFloat64(1, -0.1, true); return [d.getFloat64(1, true), d.getFloat64(1), d.getInt32(3, 1), d.getInt16(4, 0), d.getUint16(4, 'x')] });
t(() => { d.setFloat64(0, NaN); return [d.getUint32(0).toString(16), d.getUint32(4), d.getFloat64(0)] }); t(() => { d.setUint8(0, 257); d.setInt16(1, -2); d.setUint16(3, 65537.9); d.setUint32(5, -1); return [...new Uint8Array(b)].join() });
t(() => d.getFloat16 && d.getFloat16(0));
t(() => d.getInt8.call(new DataView(new ArrayBuffer(1)))); t(() => d.foo()); t(() => d.getInt8.name);
t(() => new (class X extends DataView { constructor() { super(b, 3) } sum() { return this.byteLength + this.byteOffset } })().sum());
t(() => new (class X extends DataView { constructor() { super(b, 3) } })());

const any = [d, new Uint8Array(b), 3, null, 'x', { byteLength: 1 }, new DataView(b, 1)];
for (const x of any) t(() => [x?.byteLength, x?.byteOffset, x?.buffer === b, ArrayBuffer.isView(x), x instanceof DataView, typeof x?.getInt8]);
for (const x of any) t(() => new DataView(x));
for (const x of any) t(() => DataView.prototype.getUint8.call(x, 0));
console.log(DataView, class Y extends DataView { }, DataView.prototype, typeof DataView, typeof globalThis.DataView, globalThis.DataView === DataView, new globalThis.DataView(b).byteLength);
const v = new DataView(new ArrayBuffer(64));
const kinds = ['Int8', 'Uint8', 'Int16', 'Uint16', 'Int32', 'Uint32', 'Float16', 'Float32', 'Float64'];
const values = [0, -0, 1, -1, 127, 128, 255, 256, 32767, 32768, 65535, 65536, 2147483647, 2147483648, 4294967295, 4294967296, -2147483648, -2147483649, 1.5, -1.5, 0.1, 1e-8, 5.960464477539063e-8, 2.98e-8, 2.9802322387695312e-8, 6.1e-5, 65504, 65519, 65520, 1e300, 1e-300, 3.4e38, 3.5e38, NaN, Infinity, -Infinity, '12', true, null, undefined, 1e21, 2 ** 53 + 2];
let out = [];
for (const x of values) {
  let line = String(x);
  v.setInt8(1, x); line += ' ' + v.getInt8(1) + ' ' + v.getUint8(1); v.setUint8(2, x); line += ' ' + v.getUint8(2);
  for (const le of [false, true]) {
    v.setInt16(3, x, le); line += ' ' + v.getInt16(3, le) + ' ' + v.getUint16(3, !le) + ' ' + v.getUint16(3, le);
    v.setUint16(5, x, le); line += ' ' + v.getUint16(5, le);
    v.setInt32(7, x, le); line += ' ' + v.getInt32(7, le) + ' ' + v.getUint32(7, le) + ' ' + v.getInt32(7, !le);
    v.setUint32(11, x, le); line += ' ' + v.getUint32(11, le) + ' ' + v.getUint32(11, !le);
    v.setFloat16(15, x, le); line += ' ' + v.getFloat16(15, le) + ' ' + v.getUint16(15, le);
    v.setFloat32(17, x, le); line += ' ' + v.getFloat32(17, le) + ' ' + v.getUint32(17, le);
    v.setFloat64(21, x, le); line += ' ' + v.getFloat64(21, le) + ' ' + v.getInt32(21, le) + ' ' + v.getInt32(25, le);
  }
  out.push(line);
}
console.log(out.join('\n'));
console.log([...Array(65536).keys()].filter((n) => { v.setUint16(0, n); const x = v.getFloat16(0); v.setFloat16(2, x); return x === x && v.getUint16(2) !== n }).length);
// The same bytes as elements and through views.
const words = new Uint32Array(v.buffer), all = new Uint8Array(v.buffer); let sum = 0;
for (let i = 0; i < 3000; i++) { v.setUint32((i * 7) % 61, i * 2654435761, i % 2 === 0); sum = (sum + words[i & 15] + v.getUint16((i * 3) % 63, true) + all[i & 63]) % 4294967291; words[i % 16] ^= i; sum += v.getInt32(i % 61) & 255 }
console.log(sum, all.join());
const get = DataView.prototype.getInt16, name = ['getInt8', 'getUint8'][out.length % 2]; console.log(get.call(v, 0), get.apply(v, [1, true]), v[name](4), Object.keys(v), { ...v }, JSON.stringify({ v }));
for (const k of kinds.slice(0, 3)) console.log(v[`get${k}`](8), v['set' + k](8, 77), v[`get${k}`](8));
