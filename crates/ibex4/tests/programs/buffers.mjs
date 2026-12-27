// Buffers, and typed arrays that look at the same one.
const t = (f) => { try { console.log(f()) } catch (e) { console.log(e.name + ': ' + e.message) } };
t(() => new ArrayBuffer(8)); t(() => new ArrayBuffer(0)); t(() => new ArrayBuffer(200)); t(() => new ArrayBuffer(300).slice(0, 101));
t(() => new Uint8Array([1, 2, 255]).buffer);
t(() => new ArrayBuffer(-1)); t(() => new ArrayBuffer(NaN)); t(() => new ArrayBuffer('7').byteLength); t(() => new ArrayBuffer(1.9).byteLength); t(() => new ArrayBuffer().byteLength); t(() => new ArrayBuffer(2 ** 53));
const b = new ArrayBuffer(16);
t(() => new Uint32Array(b, 1)); t(() => new Uint32Array(b, 20)); t(() => new Uint32Array(b, 4, 4)); t(() => new Uint32Array(b, 4, -1)); t(() => new Uint32Array(b, -4)); t(() => new Uint32Array(new ArrayBuffer(7))); t(() => new Uint32Array(new ArrayBuffer(7), 4));
t(() => new Uint32Array(b, 16).length); t(() => new Uint32Array(b, 4, 2).byteOffset); t(() => new Uint32Array(b, '4', '2').length); t(() => new Uint32Array(b, undefined, undefined).length); t(() => new Uint32Array(b, 4.9, 1.9).length); t(() => new Uint8Array(b, NaN).length); t(() => new Uint32Array(b, 1, -1)); t(() => new Uint32Array(b, 4, Infinity)); t(() => new Uint32Array(b, Infinity)); t(() => new Uint8Array(b, 17)); t(() => new Uint8Array(b, 17, 0));
t(() => [b.detached, b.resizable, b.maxByteLength, b.byteLength]);
t(() => [Object.prototype.toString.call(b), String(b), typeof b, b.constructor === ArrayBuffer, b instanceof ArrayBuffer, b instanceof Object, JSON.stringify(b), JSON.stringify({ b }), Object.keys(b)]);
t(() => [ArrayBuffer.isView(b), ArrayBuffer.isView(new Uint8Array(b)), ArrayBuffer.isView(), ArrayBuffer.isView([])]);
t(() => ArrayBuffer.name + ArrayBuffer.length + ArrayBuffer.isView.length + ArrayBuffer.prototype.slice.length + ArrayBuffer.prototype.slice.name);
t(() => ArrayBuffer.prototype.slice.call({}, 1)); t(() => b.slice(4, 8).byteLength); t(() => b.slice(-4).byteLength); t(() => b.slice(8, 4).byteLength);
t(() => { b.foo = 1; return b }); t(() => Object.keys(b));
t(() => { b.byteLength = 3 }); t(() => { new Uint8Array(4).buffer = 3 }); t(() => { new Uint8Array(4).byteOffset = 3 }); t(() => { new Uint8Array(4).BYTES_PER_ELEMENT = 3 });
t(() => b + ''); t(() => `${new Uint8Array(3)}`); t(() => new Set([b]).has(b)); t(() => b.x.y); t(() => b.foo());
t(() => 'byteLength' in b); t(() => 'buffer' in new Uint8Array(1)); t(() => Object.hasOwn(b, 'byteLength'));
t(() => ({ a: { b: new ArrayBuffer(3), c: [new ArrayBuffer(1)] } }));
t(() => structuredClone({ b: b.slice(), c: new Uint8Array(b, 4, 2) }));
t(() => { const x = structuredClone({ b, c: new Uint8Array(b, 4, 2) }); return [x.c.buffer === x.b, x.b === b, x.c.byteOffset, x.c.length] });
t(() => Object.assign({}, new ArrayBuffer(2)));
t(() => new Uint8Array(8).subarray(8).byteOffset); t(() => new Uint8Array(8).subarray(3, 3).byteOffset); t(() => new Float64Array(b).subarray(1).byteOffset);
// The same memory through different types.
const bytes = new Uint8Array(b), words = new Uint32Array(b, 4, 2), floats = new Float64Array(b), halves = new Int16Array(b, 2);
function mix(n) {
  let s = 0;
  for (let i = 0; i < n; i++) {
    bytes[i & 15] = i * 7; s += words[i & 1]; floats[1] = s / 3; s = (s + bytes[(i * 5) & 15] + halves[i % 7]) % 1e9; words[1] = i * 65537;
  }
  return s;
}
console.log(mix(1000), bytes.join(), words.join(), halves.join(), floats[0], floats[1]);
floats[0] = 1.5; console.log(bytes.slice(0, 8), floats[0]); bytes[7] = 0x40; console.log(floats[0]); bytes[6] = 9; console.log(floats[0], words[0]);
const one = new Uint8Array(5), same = one.subarray(1, 3); same[0] = 9;
console.log(one.buffer === same.buffer, one.buffer === one.buffer, one.buffer.byteLength, same.byteOffset, same.byteLength, new Uint8Array(same.buffer)[1], one.buffer === new Uint8Array(5).buffer);
const none = new Uint8Array(0); console.log(none.buffer === none.buffer, none.buffer.byteLength, none.byteOffset, none.buffer === new Uint8Array(0).buffer);
const many = []; for (let i = 0; i < 300; i++) { const x = new Uint16Array(i % 20); many.push(i % 3 ? x.buffer : x); if (i % 7 === 0) new Uint8Array(x.buffer).fill(i) }
let sum = 0; for (const m of many) sum = (sum * 31 + (m instanceof ArrayBuffer ? new Uint8Array(m).reduce((a, b) => a + b, 0) + m.byteLength : m.reduce((a, b) => a + b, 0) + m.byteLength)) % 1000003;
console.log(sum);
const any = [new Uint8Array(3), new Float32Array(3), new ArrayBuffer(5), new Int8Array(b, 3)];
for (const x of any) console.log(x.byteLength, x.byteOffset, x.buffer?.byteLength, x.BYTES_PER_ELEMENT, x.constructor.name);
function make(n) { return new Uint8Array(n) } console.log(make(3).length, make(b).length, make([1, 2]).length, make(b).buffer === b, make(3).buffer.byteLength, make([7]).buffer);
console.log(typeof ArrayBuffer, ArrayBuffer.prototype.slice.call(b, 0, 2).byteLength, Object.prototype.hasOwnProperty.call(b, 'foo'));
