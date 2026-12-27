// Names put together from a few others.
function capitalize(str) { return str[0].toUpperCase() + str.slice(1) }
const o = { rawBefore() { return 'before' }, rawAfter() { return 'after' }, none() { return 'none' }, toString() { return 'O' } };
for (const d of ['before', 'after', 'between']) {
  const method = 'raw' + capitalize(d);
  console.log(method, o[method] ? o[method]() : 'nothing', method in o, d[0], d.charAt(1), d.slice(-2), d[20]);
}
const events = {};
for (const e of ['click', 'focus', undefined, null]) { const k = `on${e && e[0].toUpperCase()}${e && e.slice(1)}`; events[k] = e; console.log(k, Object.keys(events).length) }
// Sources that change later, and methods that aren't the built-in ones.
function first(s, x) { let r = s[0] + s.slice(1); if (x) r = x.toUpperCase() + r; return r }
console.log(first('ab'), first('cd'), first('ad'), first('cb'), first('ab', 'q'));
const odd = { toUpperCase() { return 'Z' }, slice() { return 'z' } };
function up(s) { return s.toUpperCase() + s.slice(1) }
console.log(up('one'), up('two'), up(odd));
let g = 'x'; function set(v) { g = v } set('y1'); set('z2');
const h = () => g[0] + g.slice(1); console.log(h()); set('w3'); console.log(h(), ('p' + g).toUpperCase());
for (const s of ['é1', 'ab']) console.log(s[0] + s.slice(1), ('' + s).toUpperCase());
for (const s of ['', 'k']) { try { console.log(capitalize(s)) } catch (e) { console.log(e.name) } }
console.log([1, 2].map((n) => 'n' + n).join(), ['a', 'b'].map((n) => n + 1 + 2).join(), ['a', 'b'].map((n) => 1 + 2 + n).join());
