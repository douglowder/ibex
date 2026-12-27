class DataView {
  #bytes;
  constructor(buffer, byteOffset = undefined, byteLength = undefined) {
    const b = $$buffer(buffer);
    if (b === undefined) throw new $$TypeError("First argument to DataView constructor must be an ArrayBuffer");
    const from = DataView.#whole(byteOffset), size = b.byteLength;
    if (from < 0 || from > size) throw new $$RangeError(`Start offset ${byteOffset} is outside the bounds of the buffer`);
    let length = size - from;
    if (byteLength !== undefined) {
      length = DataView.#whole(byteLength);
      if (length < 0 || length > size - from) throw new $$RangeError(`Invalid DataView length ${byteLength}`);
    }
    this.#bytes = new $$Uint8Array(b, from, length);
  }
  // The whole number that an argument means. It's negative if that can't be a position.
  static #whole(x) {
    if (typeof x !== "number") x = +x;
    const n = x | 0;
    if (n === x) return n;
    x = $$Math.trunc(x);
    if (x > -1) return x < 2147483648 ? x | 0 : x <= 9007199254740991 ? 2147483647 : -1;
    return x < 0 ? -1 : 0;
  }
  static #outside() {
    throw new $$RangeError("Offset is outside the bounds of the DataView");
  }
  static #start(x) {
    const at = DataView.#whole(x);
    if (at < 0) DataView.#outside();
    return at;
  }
  static #room(at, bytes, size) {
    if (at > bytes.length - size) DataView.#outside();
    return at;
  }
  static #at(x, bytes, size) {
    return DataView.#room(DataView.#start(x), bytes, size);
  }
  static #fromHalf(n) {
    const e = n >> 10 & 31, m = n & 1023;
    const x = e === 0 ? m / 16777216 : e === 31 ? (m === 0 ? 1 / 0 : 0 / 0) : (1 + m / 1024) * 2 ** (e - 15);
    return n > 32767 ? -x : x;
  }
  // Half of what lies between two numbers goes to the even one.
  static #toHalf(x) {
    if (x !== x) return 32256;
    const sign = x < 0 || 1 / x < 0 ? 32768 : 0;
    if (x < 0) x = -x;
    if (x >= 65520) return sign | 31744;
    if (x < 1 / 16384) return sign | x * 16777216 + 4503599627370496 - 4503599627370496;
    let e = 15;
    while (x >= 2) (x /= 2, e++);
    while (x < 1) (x *= 2, e--);
    return sign | (e << 10) + ((x - 1) * 1024 + 4503599627370496 - 4503599627370496);
  }
  get buffer() { return this.#bytes.buffer; }
  get byteLength() { return this.#bytes.length; }
  get byteOffset() { return this.#bytes.byteOffset; }
  getInt8(byteOffset) { const b = this.#bytes; return $$load(b, DataView.#at(byteOffset, b, 1), 0, true); }
  getUint8(byteOffset) { const b = this.#bytes; return $$load(b, DataView.#at(byteOffset, b, 1), 1, true); }
  getInt16(byteOffset, littleEndian = false) { const b = this.#bytes; return $$load(b, DataView.#at(byteOffset, b, 2), 3, littleEndian); }
  getUint16(byteOffset, littleEndian = false) { const b = this.#bytes; return $$load(b, DataView.#at(byteOffset, b, 2), 4, littleEndian); }
  getInt32(byteOffset, littleEndian = false) { const b = this.#bytes; return $$load(b, DataView.#at(byteOffset, b, 4), 5, littleEndian); }
  getUint32(byteOffset, littleEndian = false) { const b = this.#bytes; return $$load(b, DataView.#at(byteOffset, b, 4), 6, littleEndian); }
  getFloat16(byteOffset, littleEndian = false) { const b = this.#bytes; return DataView.#fromHalf($$load(b, DataView.#at(byteOffset, b, 2), 4, littleEndian)); }
  getFloat32(byteOffset, littleEndian = false) { const b = this.#bytes; return $$load(b, DataView.#at(byteOffset, b, 4), 7, littleEndian); }
  getFloat64(byteOffset, littleEndian = false) { const b = this.#bytes; return $$load(b, DataView.#at(byteOffset, b, 8), 8, littleEndian); }
  getBigInt64(byteOffset, littleEndian = false) { $$unsupported("`DataView#getBigInt64`"); }
  getBigUint64(byteOffset, littleEndian = false) { $$unsupported("`DataView#getBigUint64`"); }
  setInt8(byteOffset, value) { const b = this.#bytes, at = DataView.#start(byteOffset), x = +value; $$store(b, DataView.#room(at, b, 1), 0, true, x); }
  setUint8(byteOffset, value) { const b = this.#bytes, at = DataView.#start(byteOffset), x = +value; $$store(b, DataView.#room(at, b, 1), 1, true, x); }
  setInt16(byteOffset, value, littleEndian = false) { const b = this.#bytes, at = DataView.#start(byteOffset), x = +value; $$store(b, DataView.#room(at, b, 2), 3, littleEndian, x); }
  setUint16(byteOffset, value, littleEndian = false) { const b = this.#bytes, at = DataView.#start(byteOffset), x = +value; $$store(b, DataView.#room(at, b, 2), 4, littleEndian, x); }
  setInt32(byteOffset, value, littleEndian = false) { const b = this.#bytes, at = DataView.#start(byteOffset), x = +value; $$store(b, DataView.#room(at, b, 4), 5, littleEndian, x); }
  setUint32(byteOffset, value, littleEndian = false) { const b = this.#bytes, at = DataView.#start(byteOffset), x = +value; $$store(b, DataView.#room(at, b, 4), 6, littleEndian, x); }
  setFloat16(byteOffset, value, littleEndian = false) { const b = this.#bytes, at = DataView.#start(byteOffset), x = +value; $$store(b, DataView.#room(at, b, 2), 4, littleEndian, DataView.#toHalf(x)); }
  setFloat32(byteOffset, value, littleEndian = false) { const b = this.#bytes, at = DataView.#start(byteOffset), x = +value; $$store(b, DataView.#room(at, b, 4), 7, littleEndian, x); }
  setFloat64(byteOffset, value, littleEndian = false) { const b = this.#bytes, at = DataView.#start(byteOffset), x = +value; $$store(b, DataView.#room(at, b, 8), 8, littleEndian, x); }
  setBigInt64(byteOffset, value, littleEndian = false) { $$unsupported("`DataView#setBigInt64`"); }
  setBigUint64(byteOffset, value, littleEndian = false) { $$unsupported("`DataView#setBigUint64`"); }
}
