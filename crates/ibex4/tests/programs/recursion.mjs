// Functions that call themselves: by their own name, at the end, from inside others.
const show = (...a) => console.log(...a);
const gcd = (a, b) => (b === 0 ? a : gcd(b, a % b));
function count(n, acc = 0) { if (n === 0) return acc; return count(n - 1, acc + n); }
show(gcd(1071, 462), count(10), count(5000), count(3, 'x'));
const swap = (a, b, n) => (n <= 0 ? [a, b] : swap(b, a, n - 1));
show(swap(1, 'b', 3), swap(1, 'b', 4));
const fewer = (a, b) => (a > 3 ? [a, b] : fewer(a + 1)); show(fewer(0, 9), fewer(5, 9));
const more = (a) => (a > 3 ? a : more(a + 1, show('extra', a))); show(more(1));
const log = []; const kept = (n) => { const f = () => n; log.push(f); return n === 0 ? 'done' : kept(n - 1); }; show(kept(3), log.map((f) => f()));
const cells = []; const cell = (n) => { let x = n; cells.push(() => x++, () => x); x += 10; return n < 1 || cell(n - 1); }; show(cell(2), cells.map((f) => f()), cells.map((f) => f()));
const and = (n) => n > 0 && and(n - 1), or = (n) => n === 0 || or(n - 1), nul = (o) => o.next ?? nul({ next: o.x - 1 || null, x: o.x - 1 }); show(and(5), or(5), nul({ x: 3 }), nul({ next: 0 }));
const comma = (n) => (show('c', n), n ? comma(n - 1) : 'end'); show(comma(2));
const dflt = (n, step = n > 5 ? 2 : 1, seen = []) => (n <= 0 ? seen : dflt(n - step, undefined, [...seen, n])); show(dflt(9));
const des = ({ n, s }, [h, ...t]) => (n === 0 || !t.length ? s + h : des({ n: n - 1, s: s + h }, t)); show(des({ n: 9, s: '' }, 'abcdef'), des({ n: 2, s: '>' }, [1, 2, 3, 4]));
const rest = (n, ...xs) => (n === 0 ? xs : rest(n - 1, ...xs, n)), rest2 = (n, ...xs) => (n === 0 ? xs : rest2(n - 1, n, xs.length)); show(rest(3), rest2(3));
const caught = (n) => { try { if (n === 0) throw new Error('at zero'); return caught(n - 1); } catch (e) { return n > 1 ? caught(0) + n : e.message + n; } finally { log.push(n); } }; show(caught(3), log.length);
const tried = (n) => { try { if (n % 2) throw n; } catch { n += 100; } return n > 300 ? n : tried(n + 1); }; show(tried(1));
const loops = (n) => { for (let i = 0; i < 3; i++) if (i === n) return i; return loops(n - 1); }; show(loops(10));
const sw = (s, i = 0) => { switch (s[i]) { case 'a': return sw(s, i + 1); case 'b': { const j = i + 2; return sw(s, j); } default: return i; } }; show(sw('aabaabx!'));
// Not at the end.
const fact = (n) => (n < 2 ? 1 : n * fact(n - 1)), fib = (n) => (n < 2 ? n : fib(n - 1) + fib(n - 2)), ack = (m, n) => (m === 0 ? n + 1 : n === 0 ? ack(m - 1, 1) : ack(m - 1, ack(m, n - 1)));
show(fact(20), fib(20), ack(2, 9));
// Made more than once, with and without something of their own.
const make = (k) => { const go = (n) => (n > 100 ? n : go(n * k)); const up = (n) => (n > 100 ? [n] : [n, ...up(n + k * 10)]); return [go, up]; };
const [g2, u2] = make(2), [g3, u3] = make(3); show(g2(1), g3(1), u2(5), u3(50));
const self = () => { const me = (n) => (n ? me(n - 1) : me); return me; }; const m1 = self(), m2 = self(); show(m1(3) === m1, m1(3) === m2, m2(0) === m2, typeof m1(1));
const tag = () => { const f = (n) => { f.calls = (f.calls ?? 0) + 1; return n ? f(n - 1) : f.calls; }; return f; }; const t1 = tag(), t2 = tag(); show(t1(3), t2(1), t1(0), t1.calls, t2.calls);
const walkers = []; for (const k of [1, 2]) { const w = (n) => (n > 6 ? [k, n] : w(n + k)); walkers.push(w); } show(walkers.map((w) => w(0)));
const vars = []; for (var i = 0; i < 2; i++) { var v = (n) => (n ? v(n - 1) : i); vars.push(v); } show(vars.map((f) => f(2)));
let changes = (n) => (n ? changes(n - 1) : 'first'); const first = changes; changes = (n) => 'second' + n; show(first(2), changes(2));
function twice(n) { return n ? twice(n - 1) : 'one'; } show(twice(3));
function outer(f) { function f2(n) { return n ? f2(n - 1) : f; } return f2(3); } show(outer(7));
const tree = { v: 1, k: [{ v: 2, k: [{ v: 3, k: [] }] }, { v: 4, k: [] }] };
const sum = (t) => t.v + t.k.reduce((s, x) => s + sum(x), 0); const paths = (t, p = '') => t.k.length ? t.k.flatMap((x) => paths(x, `${p}/${t.v}`)) : [`${p}/${t.v}`]; const each = (t, f) => { f(t); t.k.forEach((x) => each(x, f)); };
const list = []; each(tree, (t) => list.push(t.v)); show(sum(tree), paths(tree), list);
function* walk(t) { yield t.v; for (const x of t.k) yield* walk(x); } show([...walk(tree)]);
const later = async (n) => (n ? later(n - 1) : 'async done'); later(5).then(show);
async function slow(t) { await null; let s = t.v; for (const x of t.k) s += await slow(x); return s; } slow(tree).then((x) => show('slow', x));
const named = function inner(n) { return n ? inner(n - 1) : typeof inner; }; show(named(3));
const o = { f(n) { return n ? o.f(n - 1) : this === o; } }; show(o.f(2));
const th = function (n) { return n ? th(n - 1) : this; }; show(th.call('x', 0) + '', th.call('x', 1));
class A { static down(n) { return n ? A.down(n - 1) : 'A'; } go(n) { const f = (k) => (k ? f(k - 1) : this.x); return f(n); } x = 5; } show(A.down(3), new A().go(3));
const even = (n) => (n === 0 ? true : odd(n - 1)), odd = (n) => (n === 0 ? false : even(n - 1)); show(even(10), odd(7), even(7));
const search = (a, x, lo = 0, hi = a.length - 1) => { if (lo > hi) return -1; const m = (lo + hi) >> 1; return a[m] === x ? m : a[m] < x ? search(a, x, m + 1, hi) : search(a, x, lo, m - 1); };
const sorted = Array.from({ length: 50 }, (_, i) => i * 3); show(search(sorted, 42), search(sorted, 43), search(sorted, 0), search(sorted, 147), search([], 1));
const early = () => { try { return use(1); } catch (e) { return e.message; } const use = (n) => use(n - 1); }; show(early());
const bad = (n) => (n > 2 ? undefined.x : bad(n + 1)); try { bad(0); } catch (e) { show(e.message); }
const deep = (n) => (n === 0 ? 0 : 1 + deep(n - 1)); show(deep(5000)); try { const inf = (n) => 1 + inf(n + 1); inf(0); } catch (e) { show(e instanceof RangeError); } try { const stop = (n) => { stop(n + 1); }; stop(0); } catch (e) { show(e instanceof RangeError); }
