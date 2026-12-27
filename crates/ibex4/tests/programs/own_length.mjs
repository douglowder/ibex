const any = (x) => [x][Math.random() < 2 ? 0 : 1];
const own = Object.prototype.hasOwnProperty;
const v = [[], [1, 2], () => 1, class {}, /x/g, new Error("m"), new Map(), "text", Math.max, new Uint8Array(3), Array, Uint8Array];
for (const x of v) console.log(typeof x, own.call(x, "length"), own.call(any(x), any("length")), own.call(any(x), any("name")), x.hasOwnProperty("length"), Object.hasOwn(x, "length"));
console.log(Object.hasOwn(Array, "from"), Object.hasOwn(any(Array), any("from")), Object.hasOwn(any(Array), any("nope")), Object.hasOwn(any(Uint8Array), any("BYTES_PER_ELEMENT")), "from" in Array, any("length") in Array, any("call") in Array);
