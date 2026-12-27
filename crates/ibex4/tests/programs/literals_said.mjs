// How messages write what is called, constructed or gone over when the program writes it as a literal.
{
  const show = f => { try { f(); } catch (e) { console.log(e.name + ": " + e.message); } };
  show(() => ({}).x()); show(() => ({ a: 1 }).x()); show(() => [].x()); show(() => [1].x()); show(() => ({})["x"]()); show(() => ({ a: 1, b: 2 })[Symbol.iterator]()); show(() => ({}).x.y()); show(() => ({})()); show(() => ({ a: 1 })()); show(() => [1, 2]()); show(() => new ({})()); show(() => new ({ a: 1 }).x()); show(() => (() => 1).x()); show(() => (function f() {}).x()); show(() => (class {}).x()); show(() => `a`.x()); show(() => /a/.x()); show(() => ({ a() {} }).x()); show(() => ({ ...{} }).x()); show(() => ({ a: { b: 1 } }).x()); show(() => ({ a: "s", b: null, c: [1] }).x());
}
{
  const show = f => { try { f(); } catch (e) { console.log(e.name + ": " + e.message); } };
  const x = 5, g = () => 1, o = { p: 1 };
  show(() => [...[1]].x()); show(() => [[]].x()); show(() => [{}].x()); show(() => [,].x()); show(() => [,1].x());
  show(() => `a${x}b`.x()); show(() => `${x}`.x()); show(() => /a/gi.x()); show(() => ({}).a.b.c()); show(() => ({ a: { b: 1 } }).a.b.c()); show(() => ({ a: 1 }).a()); show(() => [1, 2][0]()); show(() => ("a" + x)()); show(() => (x ? 1 : 2)()); show(() => (-x)()); show(() => (typeof x)()); show(() => (x, 2)());
  show(() => (class A {}).x()); show(() => (function () {}).x()); show(() => new (class A {})().x()); show(() => new Map().x()); show(() => (void 0)()); show(() => ({ get a() { return 1; }, ...o }).x());
  show(() => { const [a] = {}; }); show(() => { const [a] = { b: 1 }; }); show(() => { for (const y of { a: 1 }) ; }); show(() => { for (const y of {}) ; }); show(() => [...{}]); show(() => [...{ a: 1 }]); show(() => g(...{ a: 1 })); show(() => new Set({ a: 1 })); show(() => { const [a] = 5; });
  show(() => (x ?? 1)()); show(() => (x && { a: 1 })()); show(() => (x || [1])()); show(() => ({ a: 1 } + [2])()); show(() => ("s")()); show(() => (await_)()); function await_() { return 1(); }
  show(() => { ({})(); }); show(() => { [](); }); show(() => o.q({ a: 1 })); show(() => o.q[{ a: 1 }]()); show(() => o[[1, 2]]()); show(() => o[{}]()); show(() => o[`t`]()); show(() => o[/r/]()); show(() => o[-1]());
}
{
  const show = f => { try { f(); } catch (e) { console.log(e.name + ": " + e.message); } };
  const x = 5, g = () => 1, o = { p: 1 };
  show(() => { const [a] = void 0; }); show(() => { const [a] = -x; }); show(() => { const [a] = !x; }); show(() => { const [a] = +x; }); show(() => { const { a } = void 0; }); show(() => { const { a: { b } } = { a: null }; }); show(() => { const [a] = x ? 1 : 2; }); show(() => { const [a] = delete o.zz; }); show(() => { const [a] = { a: 1, b: 2 }; }); show(() => { const [a] = -1; }); show(() => { for (const q of -1); }); show(() => { for (const q of void 0); }); show(() => { for (const q of [1][0]); }); show(() => { let a; [a] = { a: 1 }; }); show(() => { let a; [a] = -x; }); show(() => { const [[a]] = [{ c: 1 }]; }); show(() => { const { a } = null; }); show(() => new (-x)()); show(() => new [1, 2]()); show(() => new { a: 1 }.b()); show(() => new `q`()); show(() => { const [a] = /a/g; }); show(() => { const [a = 1] = `${x}` && 5; }); show(() => { const [a] = x == 5; });
  show(() => { const {} = null; }); show(() => { const [] = undefined; }); show(() => { const [] = { z: 1 }; });
}
