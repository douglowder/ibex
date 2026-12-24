// Lengths and flags that turn out to vary more than it seemed at first.
function f0(n) { const a = Array(n + 1).fill(1); return a[6]; }
f0(16); try { console.log(f0(3)); } catch (e) {}
function f1(n, i, x) { const a = Array(n).fill(1); a[i] = x; return a; }
f1(9, 8, 2); try { console.log(f1(3, 8, 2), f1(3, 8, 2).length, f1(2, 8, 2)[5]); } catch (e) {}
function f2(n, i) { const a = Array(n).fill(1); return i in a; }
f2(9, 5); try { console.log(f2(3, 5), f2(6, 5)); } catch (e) {}
function f3(n) { const a = Array(n).fill('x'); return a[4].length; }
f3(9); try { console.log(f3(3)); } catch (e) { console.log(e.message); }
function f4(a) { a.length = 2; return a[3]; } const long = [1, 2, 3, 4, 5]; console.log(long[3]); try { console.log(f4(long), long[3]); } catch (e) {}
const o = {}, key = (i) => 'k' + i; o.a = 1; o[key(1)] = 'text'; const p = { ...o }; p.fresh = 1; try { p[key(2)] = 'more'; o.a = 'changed'; console.log(p.fresh, p.a, p.k1, p.k2, { ...o, z: 1 }); } catch (e) {}
class E extends Error { constructor(m) { super(m); this.code = 5; if (m === 'q') this.extra = 1; this.last = 2; } } const e1 = new E('q'), e2 = new E('r'); console.log(Object.keys(e1), Object.keys(e2), { ...e1 }, { ...e2 });
