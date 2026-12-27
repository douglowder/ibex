#!/usr/bin/env node
// Programs with names of their own that a class written in JavaScript uses too.
const TypeError = 1, RangeError = 2, Uint8Array = 3, Math = 4, ArrayBuffer = globalThis.ArrayBuffer;
const t = (f) => { try { console.log(f()) } catch (e) { console.log(e.name + ': ' + e.message) } };
const v = new DataView(new ArrayBuffer(8), 1);
v.setInt16(1.5, 300); t(() => v.getInt16(1)); t(() => v.getInt8(9)); t(() => new DataView(3)); t(() => v.getInt8('x')); console.log(TypeError + RangeError + Uint8Array + Math);
t(() => DataView()); t(() => { const D = DataView; return D(1) });
// Symbols of the language, and what a subclass says.
console.log(v[Symbol.toStringTag], Symbol.toStringTag in v, String(v), `${v}`, v + '', Object.prototype.toString.call(v), v.toString());
class Named extends DataView { get [Symbol.toStringTag]() { return 'Mine' } #own = 5; get own() { return this.#own } }
class Plain extends DataView { extra = 1; sum() { return this.byteLength + this.extra } getInt8(n) { return super.getInt8(n) + 100 } }
const n = new Named(new ArrayBuffer(4)), p = new Plain(new ArrayBuffer(4), 2);
console.log(String(n), n, n.own, n[Symbol.toStringTag], String(p), p, p.sum(), p.getInt8(0), p instanceof DataView, p.constructor === Plain, [p, { p: [p] }]);
t(() => { p[Symbol.toStringTag] = 'x'; return 'set' });
t(() => new Plain()); t(() => Plain.prototype.getInt8.call(3, 1)); t(() => DataView.prototype.getInt8.call(n, 1));
{ class DataView { constructor(x) { this.x = x } } console.log(new DataView(1), new globalThis.DataView(new ArrayBuffer(2)).byteLength) }
function shadow(DataView) { return DataView + 1 } console.log(shadow(1));
console.log(Object.create(v)[Symbol.toStringTag], new Set([v, v]).size, structuredClone === undefined, JSON.stringify([v, n, p]));
// The same with dates.
{
  const RangeError = 1, Date2 = Date; class Object { }
  t(() => new Date(NaN).toISOString()); t(() => new Date2(5).toJSON()); console.log(RangeError, new Object());
  function local(Date) { return typeof Date } console.log(local(3), typeof Date.now(), Date.now === Date.now);
}
