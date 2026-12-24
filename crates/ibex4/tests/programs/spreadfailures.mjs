// What the errors say when spread arguments are no list, or the callee is no function.
const f = (...a) => a.length; class C { constructor(...a) { this.n = a.length; } } const o = { m: f }; let u, n = null, five = 5; const p = { q: undefined };
const all = [() => f(...u), () => f(1, ...u, 2), () => f(...u, ...n), () => f(...[1], ...n), () => f(1, ...five), () => f(...five, 1), () => f(...p.q), () => f(...p.q, 1), () => o.m(...u), () => o.m(...u, 1), () => Math.max(...u), () => Math.max(1, ...u, 2),
  () => new C(...u), () => new C(1, ...u), () => new C(...u, 1), () => new C(...five), () => new C(...five, 1), () => new C(...undefined), () => new C(...null, 1), () => f(...{}), () => f(...{}, 1), () => f(...(() => 1)), () => f(...(() => 1), 1), () => [...five], () => [...p.q], () => f(...true, 1), () => f(...p, 1), () => f(...p)];
for (const g of all) try { g(); } catch (e) { console.log(e.name, e.message); }
