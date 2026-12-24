// Getters and setters in object literals that use variables around them, or each other.
const log = (...a) => console.log(...a);
const counter = () => { let c = 0; return { get count() { return c; }, inc() { c++; return this; } }; }; const c1 = counter(), c2 = counter(); c1.inc().inc(); c2.inc(); log(c1.count, c2.count, c1);
const list = (items) => ({ items, get length() { return this.items.length; }, get first() { return this.items[0]; }, get name() { return 'list of ' + this.length; } }); const l = list([4, 5, 6]); log(l.length, l.first, l.name, list(['q']).first, list([]).first);
const nested = { inner: { get deep() { return { get er() { return 'down'; } }; } } }; log(nested.inner.deep.er, nested?.inner?.deep?.er, nested);
const config = { env: 'dev', get isDev() { return this.env === 'dev'; }, get url() { return this.isDev ? 'http://localhost' : 'https://example.com'; } }; log(config.url); config.env = 'prod'; log(config.url, `${config.isDev}`);
const store = { _v: 1, listeners: [], get v() { return this._v; }, set v(n) { const old = this._v; this._v = n; for (const f of this.listeners) f(n, old); } }; store.listeners.push((n, o) => log('now', n, 'was', o)); store.v = 5; store.v *= 2; store.v++; log(store.v); log(store.v--, --store.v);
const grid = Array.from({ length: 5 }, (_, i) => ({ i, get even() { return i % 2 === 0; }, get label() { return this.even ? 'e' + this.i : null; } })); log(grid.filter((g) => g.even).map((g) => g.label), grid.map((g) => g.label ?? '-').join(''));
