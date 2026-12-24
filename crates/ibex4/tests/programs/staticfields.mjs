// Static fields and blocks.
const t = (n, f) => { try { console.log(n, f()); } catch (e) { console.log(n, e.name + ': ' + e.message); } };
class A { static count = 0; static list = []; static MAX = 10; static name2 = 'A' + 1; static undef; static f = (x) => x + 1; static make() { A.count++; const a = new A(); A.list.push(A.count); return a; } }
A.make(); A.make(); console.log(A.count, A.list, A.MAX, A.name2, A.undef, A.f(1), A.f.name, Object.keys(A), A);
A.count += 5; A.extra = 1; console.log(A.count, A.extra, Object.entries(A).length, 'undef' in A, 'nope' in A, Object.hasOwn(A, 'count'), Object.hasOwn(A, 'make'));
// They see the class, and what has been defined so far.
class B { static a = 1; static b = this.a + 1; static c = B.b * 10; static self = this; static d = Object.keys(this).join(); static e = 'g' in B; static g = B.d2; static d2 = 4; static h = [1, 2].map((x) => x + B.c); static { this.i = B.h.length; let local = 7; var v = local * 2; B.j = v; } static k = (() => this.j + B.i)(); }
console.log(B.a, B.b, B.c, B.self === B, B.d, B.e, B.g, B.d2, B.h, B.i, B.j, B.k, Object.keys(B).join());
class Vec { static ZERO = new Vec(0, 0); static ONE = new Vec(1, 1); static made = 0; constructor(x, y) { this.x = x; this.y = y; Vec.made++; } add(o) { return new Vec(this.x + o.x, this.y + o.y); } static of(n) { return new Vec(n, n); } static TWO = Vec.of(2); }
console.log(Vec.ZERO, Vec.ONE.add(Vec.TWO), Vec.made, Object.keys(Vec));
let s = 0; for (let i = 0; i < 1000; i++) s += Vec.ONE.x + Vec.TWO.y + A.MAX; console.log(s);
// Inheritance.
class C1 { static kind = 'c1'; static n = 1; static show() { return this.kind + this.n; } } class C2 extends C1 { static kind = 'c2'; static { this.up = super.show(); } }
console.log(C1.show(), C2.show(), C2.up, C2.n, Object.keys(C2)); C2.n = 5; console.log(C1.n, C2.n, C1.show(), C2.show()); C1.n = 9; console.log(C1.n, C2.n);
// A block's own variables, exceptions, order of evaluation.
const log = []; const say = (x) => { log.push(x); return x; };
class O { static [say('k1')] = say('v1'); static { say('block'); } static [say('k2')] = 0; static [say('k3')] = say('v3'); static { try { throw new Error('in'); } catch (e) { say(e.message); } } static x = say('x'); } console.log(log.join(), Object.keys(O));
t('throws', () => { return E1; }); let E1; try { class E { static x = say('before'); static y = nope(); static z = say('after'); } } catch (e) { console.log(e.name, e.message, log.slice(-1)); } function nope() { throw new RangeError('nope'); }
// The class isn't there yet for others.
t('early', () => Late.x); function useLate() { return Late.y; } 
try { class Unused { static q = useLate(); } } catch (e) { console.log(e.name, e.message); }
class Late { static x = 1; static y = 2; } console.log(useLate(), Late.x);
// Class expressions, with and without a name of their own.
const X = class C { static n = C.name; static me = () => C; make() { return new C(); } static of() { return C.n + X.name; } }; console.log(new X().make() instanceof X, X.of(), X.name, X.me() === X, X.n);
const Y = class { static a = 1; static b = this.a + 1; static name3 = this.name; }; console.log(Y.a, Y.b, Y.name3, Y.name);
class N { static name = 'other'; static length = 5; } console.log(N.name, N.length, Object.keys(N)); class G { static #g = 3; static get g() { return G.#g; } static set g(v) { G.#g = v * 2; } static h = G.g + 1; } G.g = 5; console.log(G.g, G.h); G.g++; console.log(G.g);
class S1 { static cache = {}; static get(k) { return S1.cache[k] ??= k.length; } static #inst = null; static get instance() { return (S1.#inst ??= new S1()); } id = 7; } console.log(S1.get('abc'), S1.get('abc'), S1.cache, S1.instance === S1.instance, S1.instance.id);
class T { static a = 1; static b = 2.5; static c = 'x'; static d = null; static e = { z: 1 }; static { T.a = 'now text'; T.d = 4; } } console.log(T.a, T.b, T.c, T.d, T.e, JSON.stringify(T), { ...T });
class Late2 { static x = 1; static go() { Late2.z = 3; return Late2.z + (Late2.w ?? 0); } } console.log(Late2.go(), Late2.z); delete Late2.x; console.log(Late2.x, Object.keys(Late2));
