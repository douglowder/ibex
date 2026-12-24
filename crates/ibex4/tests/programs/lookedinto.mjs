// Loops that look into something only on some turns, while it may be a number whose lower half looks like an address.
class A { constructor(n) { this.n = n; } m() { return this.n; } } class B extends A { m() { return -this.n; } } class C { constructor() { this.z = 1; this.n = 5; } m() { return this.n + this.z; } }
const words = Array.from({ length: 3000 }, (_, i) => 'text ' + i * 7919), some = new Int32Array([0, 1, 0, 2, 3, 0, 1, 1]), none = new Int32Array(8);
const mixed = [new A(3), new B(4), new C()];
// Numbers of ordinary size whose lower half is any address in the first part of the heap.
for (let low = 64 << 20; low < (64 << 20) + (1 << 18); low += 24) mixed.push(1 + low * 2 ** -52);
mixed.push(new C(), new B(7), new A(1));
function calls(x, on) { let s = 0; for (let i = 0; i < 8; i++) { if (on[i] > 1 && typeof x !== 'number') s = (s + x.m()) | 0; for (let k = 0; k < on[i]; k++) s = (s * 3 + k) | 0; } return s; }
function reads(x, on) { let s = 0; for (let i = 0; i < 8; i++) { if (on[i] > 1 && typeof x === 'object') s = (s + x.n) | 0; for (let k = 0; k < on[i]; k++) s = (s * 3 + k) | 0; } return s; }
function kinds(x, on) { let s = 0; for (let i = 0; i < 8; i++) { if (on[i] > 1 && typeof x === 'object') s = (s + (x instanceof A ? 1 : 2)) | 0; for (let k = 0; k < on[i]; k++) s = (s * 3 + k) | 0; } return s; }
let sum = 0; for (const x of mixed) for (const on of [none, some]) sum = (sum * 7 + calls(x, on) + reads(x, on) * 3 + kinds(x, on) * 5) % 1000003;
console.log(sum, mixed.length, words.length); for (const x of mixed.slice(0, 4)) console.log(calls(x, some), reads(x, some), kinds(x, some));
