// Eight kernels, each isolating one cost. Every engine must print identical checksums.
const now = typeof __ibex_now_ms === 'function' ? __ibex_now_ms : () => performance.now();
let seed = 12345;
function rnd() { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed; }

// 1. monomorphic reads of fractional and integer fields
function mkPts(n) { const a = []; for (let i = 0; i < n; i++) a.push({ x: rnd() / 1024, y: rnd() / 4096, id: i }); return a; }
const PTS = mkPts(1000);
function fields(reps) { let s = 0; for (let r = 0; r < reps; r++) for (let i = 0; i < PTS.length; i++) { const p = PTS[i]; s += p.x * p.y + p.id; } return s; }

// 2. short-lived records that escape into a ring, so no compiler can remove them
const RING = []; for (let i = 0; i < 1024; i++) RING.push({ x: 0.5, y: 0.5, z: 0 });
function alloc(n) { let s = 0; for (let i = 0; i < n; i++) { const o = RING[i & 1023]; s += o.x + o.z; RING[i & 1023] = { x: i * 0.5 + 0.25, y: i * 0.25, z: i }; } return s; }

// 3. trees: allocation with survivors and old-to-young structure
function mkTree(d) { return d === 0 ? { left: null, right: null, v: 1 } : { left: mkTree(d - 1), right: mkTree(d - 1), v: d }; }
function sumTree(t) { return t === null ? 0 : t.v + sumTree(t.left) + sumTree(t.right); }
const KEEP = mkTree(16);
function trees(n) { let s = 0; for (let i = 0; i < n; i++) s += sumTree(mkTree(10)); return s + KEEP.v; }

// 4. AST walk: many shapes, string-tagged, child arrays
const KINDS = ['Program', 'Block', 'If', 'Call', 'Member', 'Ident', 'Num', 'Str', 'Binary', 'Return', 'Func', 'Array'];
function mkNode(d) {
  const p = rnd() % 1000;
  if (d === 0) { const k = p % 3; return k === 0 ? { type: 'Ident', start: p, end: p + 3, name: 'v' + (p % 50) } : k === 1 ? { type: 'Num', start: p, end: p + 1, value: p / 8 } : { type: 'Str', start: p, end: p + 2, value: 's' + p, raw: 'r' }; }
  switch (p % 8) {
    case 0: return { type: 'Block', start: p, end: p + 9, body: [mkNode(d - 1), mkNode(d - 1), mkNode(d - 1)] };
    case 1: return { type: 'If', start: p, end: p + 9, test: mkNode(d - 1), consequent: mkNode(d - 1), alternate: p % 2 ? mkNode(d - 1) : null };
    case 2: return { type: 'Call', start: p, end: p + 9, callee: mkNode(d - 1), args: [mkNode(d - 1), mkNode(d - 1)] };
    case 3: return { type: 'Member', start: p, end: p + 9, object: mkNode(d - 1), property: mkNode(0), computed: false };
    case 4: return { type: 'Binary', start: p, end: p + 9, op: '+', left: mkNode(d - 1), right: mkNode(d - 1) };
    case 5: return { type: 'Return', start: p, end: p + 9, arg: mkNode(d - 1) };
    case 6: return { type: 'Func', start: p, end: p + 9, name: 'f' + p, params: [mkNode(0)], body: mkNode(d - 1) };
    default: return { type: 'Array', start: p, end: p + 9, elements: [mkNode(d - 1), mkNode(d - 1)] };
  }
}
const AST = { type: 'Program', start: 0, end: 1e6, body: [] }; for (let i = 0; i < 40; i++) AST.body.push(mkNode(8));
function walkList(a) { let s = 0; for (let i = 0; i < a.length; i++) s += walk(a[i]); return s; }
function walk(n) {
  let s = n.end - n.start;
  switch (n.type) {
    case 'Program': case 'Block': return s + walkList(n.body);
    case 'If': return s + walk(n.test) + walk(n.consequent) + (n.alternate !== null ? walk(n.alternate) : 1);
    case 'Call': return s + walk(n.callee) + walkList(n.args);
    case 'Member': return s + walk(n.object) + walk(n.property);
    case 'Ident': return s + n.name.length;
    case 'Num': return s + n.value;
    case 'Str': return s + n.value.length;
    case 'Binary': return s + walk(n.left) + walk(n.right);
    case 'Return': return s + walk(n.arg);
    case 'Func': return s + walkList(n.params) + walk(n.body);
    case 'Array': return s + walkList(n.elements);
  }
  return s;
}
function ast(reps) { let s = 0; for (let i = 0; i < reps; i++) s += walk(AST); return s; }

// 5. closures through array combinators
const SMALL = []; for (let i = 0; i < 16; i++) SMALL.push(rnd() % 100);
function pipeline(n) { let s = 0; for (let i = 0; i < n; i++) { const k = i & 7; s += SMALL.map(x => x + k).filter(x => (x & 1) === 0).reduce((a, b) => a + b, 0); } return s; }

// 6. tokenizer: scanning, slicing, keyword tests, counting in a Map
const WORDS = ['let', 'const', 'return', 'foo', 'bar', 'items', 'length', 'value', 'if', 'else', 'x1', 'y22'];
let SRC = ''; for (let i = 0; i < 6000; i++) SRC += WORDS[rnd() % 12] + (rnd() % 5 === 0 ? ' = ' : ' ');
function tokenize(src) {
  const counts = new Map(); let i = 0, kw = 0; const n = src.length;
  while (i < n) {
    let c = src.charCodeAt(i);
    if (c === 32) { i++; continue; }
    if ((c >= 97 && c <= 122) || (c >= 48 && c <= 57)) {
      const st = i; do { c = src.charCodeAt(++i); } while ((c >= 97 && c <= 122) || (c >= 48 && c <= 57));
      const w = src.slice(st, i);
      if (w === 'let' || w === 'const' || w === 'return' || w === 'if' || w === 'else') kw++;
      const e = counts.get(w); counts.set(w, e === undefined ? 1 : e + 1);
    } else i++;
  }
  let s = kw; for (const v of counts.values()) s = (s * 31 + v) % 1000003; return s;
}
function tokens(reps) { let s = 0; for (let i = 0; i < reps; i++) s += tokenize(SRC); return s; }

// 7. polymorphic methods on classes
class Circle { constructor(r) { this.r = r; } area() { return 3.25 * this.r * this.r; } }
class Rect { constructor(w, h) { this.w = w; this.h = h; } area() { return this.w * this.h; } }
class Tri { constructor(b, h) { this.b = b; this.h = h; } area() { return 0.5 * this.b * this.h; } }
const SHAPES = []; for (let i = 0; i < 1000; i++) { const k = rnd() % 3, a = (rnd() % 100) / 4, b = (rnd() % 100) / 8; SHAPES.push(k === 0 ? new Circle(a) : k === 1 ? new Rect(a, b) : new Tri(a, b)); }
function methods(reps) { let s = 0; for (let r = 0; r < reps; r++) for (let i = 0; i < SHAPES.length; i++) s += SHAPES[i].area(); return s; }

// 8. typed-array arithmetic
const N = 96, A = new Float64Array(N * N), B = new Float64Array(N * N), C = new Float64Array(N * N);
for (let i = 0; i < N * N; i++) { A[i] = (rnd() % 1000) / 8; B[i] = (rnd() % 1000) / 16; }
function matmul(reps) { for (let r = 0; r < reps; r++) for (let i = 0; i < N; i++) for (let j = 0; j < N; j++) { let s = 0; for (let k = 0; k < N; k++) s += A[i * N + k] * B[k * N + j]; C[i * N + j] = s; } let t = 0; for (let i = 0; i < N * N; i++) t += C[i]; return t; }

const KERNELS = [['fields', fields, 2000], ['alloc', alloc, 400000], ['trees', trees, 200], ['ast', ast, 12], ['pipeline', pipeline, 10000], ['tokens', tokens, 12], ['methods', methods, 1500], ['matmul', matmul, 6]];
const out = {};
for (const [name, fn, arg] of KERNELS) {
  const t = []; let chk;
  for (let r = 0; r < 12; r++) { const t0 = now(); chk = fn(arg); t.push(now() - t0); }
  const w = t.slice(4).sort((a, b) => a - b); out[name] = [w[w.length >> 1], String(chk)];
}
console.log(JSON.stringify(out));
