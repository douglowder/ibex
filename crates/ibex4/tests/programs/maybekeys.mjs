// Keys that are usually numbers but may be missing, null, a boolean or one of a few names.
const show = (...a) => console.log(...a);
const next = [3, 0, 1, 2], values = ['a', 'b', 'c', 'd'], nums = [1.5, 2.5, 3.5], typed = new Int32Array([10, 20, 30, 40]);
const at = (i) => next[i];
for (const i of [0, 1, 3, 4, 9]) show(i, values[at(i)], nums[at(i)], typed[at(i)], 'wxyz'[at(i)], values[at(at(i))]);
const chain = (l, i, n) => { while (n-- > 0) i = l[i]; return i; };
show(chain(next, 0, 1), chain(next, 0, 4), chain([1, 2], 0, 2), chain([1, 2], 0, 3), chain([], 0, 2));
// Written there.
const put = (l, i, x) => { l[i] = x; return l; };
const a = [1, 2, 3]; put(a, at(3), 'two'); put(a, at(9), 'nowhere'); show(a, a.undefined, a.length, Object.keys(a).join());
a.push(4); show(a.length, a.pop(), a.at(-1), a.indexOf('two'), a.map((x) => x).join(), a.slice(1));
const counts = [0, 0, 0]; for (const i of [0, 1, 2, 2, 5]) { const k = next[i]; if (counts[k] === undefined) counts[k] = 0; counts[k]++; } show(counts, counts.length, counts.reduce((x, y) => x + y, 0));
const t = new Float64Array(3); put(t, at(1), 7); put(t, at(7), 9); show(t.join(), t.undefined, t.length);
// A small machine: what an instruction doesn't have is undefined.
const run = (code) => { const st = []; let pc = 0, steps = 0; while (pc < code.length && steps++ < 1000) { const [op, arg] = code[pc++]; switch (op) { case 'push': st.push(arg); break; case 'load': st.push(st[arg]); break; case 'store': st[arg] = st.pop(); break; case 'add': st.push(st.pop() + st.pop()); break; case 'lt': { const b = st.pop(); st.push(st.pop() < b ? 1 : 0); break; } case 'jz': if (!st.pop()) pc = arg; break; case 'jmp': pc = arg; break; } } return [st, steps]; };
show(...run([['push', 0], ['push', 0], ['load', 1], ['push', 30], ['lt'], ['jz', 15], ['load', 0], ['load', 1], ['add'], ['store', 0], ['load', 1], ['push', 1], ['add'], ['store', 1], ['jmp', 2], ['load', 0]]));
show(...run([['push', 5], ['store'], ['load'], ['push'], ['load', 7]]));
// Other things than numbers.
const pick = (l, k) => l[k]; const list = ['zero', 'one', 'two']; list.null = 'n'; list.true = 't'; list.x = 'ex';
for (const k of [0, 2, null, true, false, undefined, 'x', '1', 'length', 5]) show(k, pick(list, k));
const mark = (l, k, v) => { l[k] = v; }; const m = ['p', 'q']; for (const k of [1, null, true, undefined, 'x', '3']) mark(m, k, String(k)); show(m, m.length, Object.keys(m).join());
const o = {}; const name = (k) => (k > 2 ? undefined : k > 1 ? null : k > 0 ? 'x' : false); for (const k of [0, 1, 2, 3, 3]) o[name(k)] = (o[name(k)] ?? 0) + 1; show(o, o.undefined, o.null, o.false);
// Numbers that aren't positions and the same names written out.
const n = [1]; n[-1] = 'minus'; n['1.5'] = 'half'; show(n['-1'], n[-1], n[1.5], n['1.5'], n[2.5], n.length); const e = [1, 2]; e['-1'] = 'x'; const f = (l, i) => l[i]; show(f(e, -1), f(e, 0), f([5], -1), e);
const throws = (f) => { try { return f(); } catch (e) { return `${e.name}: ${e.message}`; } }; const gone = (x) => (x > 5 ? [1] : undefined);
show(throws(() => gone(1)[at(9)]), throws(() => { gone(1)[at(1)] = 5; }), throws(() => gone(6)[at(1)]), throws(() => gone(6)[at(9)]));
show('abc'[at(9)], 'abc'[at(1)], 'length' in list, throws(() => 'abc'[name(3)]), throws(() => list[name(1)]));
{
  const hide = (x) => (Date.now() > 0 ? x : 0);
  class A { constructor(k) { this.set(k); this.a = 1; } set(k) { this[k] = "text"; } }
  const x = new A(hide("b"));
  x.set(hide("a"));
  console.log(x.a, typeof x.a, x.b);
  // What a constructor adds only sometimes comes before what it always adds.
  class P { constructor(z) { if (z) this.first = 1; this.second = 2; } }
  class Q { constructor(z) { if (z) this.first = "q"; this.second = [z]; this.third = 3; } }
  for (const o of [new P(hide(1)), new P(hide(0)), new Q(hide(1)), new Q(hide(0))]) {
    o.last = 4;
    if (o.first === undefined) o.first = 9;
    console.log(Object.keys(o).join(), JSON.stringify(o));
    for (const k in o) console.log(k);
  }
  const e = new Error("a");
  delete e.message;
  console.log(Object.keys(e).join(), e.message === "", "message" in e, e.hasOwnProperty("message"));
  e.message = "b";
  console.log(Object.keys(e).join(), e.message, e.hasOwnProperty("message"), JSON.stringify(e));
}
