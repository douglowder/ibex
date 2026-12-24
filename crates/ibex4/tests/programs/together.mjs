// One call for arrays with missing elements and for others, and patterns that take the rest of such arrays.
const show = (x) => `[${Array.from({ length: x.length }, (_, k) => (k in x ? String(x[k]) : 'hole')).join()}]`;
const f = (p) => p.map((x, k) => [k, x]); for (const p of [[,], [NaN], []]) console.log(show(f(p)));
const g = (p) => { const [y = 'none', ...z] = p; return [y, show(z)]; }; for (const p of [[1, , 2], [, 't'], [], ['x', ,], [,,]]) console.log(g(p));
const h = (p) => p.map((x) => x.k); const e = []; delete e[0]; for (const p of [['a', 'b'], [{ k: 1 }, [2]], e]) console.log(show(h(p)));
const sorted = (p) => p.sort((a, b) => (a < b ? -1 : a > b ? 1 : 0)); for (const p of [[3, 1, 2], ['b', undefined, 'a'], [, 5, 4], []]) console.log(show(sorted(p)));
