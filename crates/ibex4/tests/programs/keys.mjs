// Properties read under names that are only known at run time, on every kind of value.
const show = (f) => { try { return f(); } catch (e) { return e.name; } };
class A { x = 1; get y() { return 2; } z() { return 3; } }
// Strings.
{
  const s = 'abc';
  for (const k of [undefined]) console.log(show(() => s[k]));
  for (const k of [null]) console.log(show(() => s[k]));
  for (const k of [true]) console.log(show(() => s[k]));
  for (const k of ['0', '2', '3']) console.log(show(() => s[k]));
  for (const k of ['0', 'length', 'x']) console.log(show(() => s[k]));
  for (const k of [undefined, null, true, false, 1.5, 0, '1', 'length', 'x', -1, NaN]) console.log(show(() => s[k]));
  console.log(s['1'], s['length'], s['x'], s['01'], s[-0], s['-0']);
}
// Arrays.
{
  const a = ['p', 'q', 'r'];
  for (const k of [undefined]) console.log(show(() => a[k]));
  for (const k of [null]) console.log(show(() => a[k]));
  for (const k of [true]) console.log(show(() => a[k]));
  for (const k of ['0', '2', '3']) console.log(show(() => a[k]));
  for (const k of ['0', 'length', 'x']) console.log(show(() => a[k]));
  for (const k of [undefined, null, true, false, 1.5, 0, '1', 'length', 'x', -1, NaN]) console.log(show(() => a[k]));
  console.log(a['1'], a['length'], a['x'], a['01'], a[-0], a['-0']);
  const b = [1, 2]; for (const k of ['0', '1', '2']) b[k] = k + '!'; console.log(b);
}
// Numbers, collections, functions and errors.
{
  const n = 5, m = new Map([[1, 2]]), t = new Set([1]), f = function foo(a, b) {}, y = true;
  for (const k of [undefined]) console.log(show(() => n[k]), show(() => m[k]), show(() => t[k]), show(() => f[k]), show(() => y[k]));
  for (const k of ['size', 'name', 'x']) console.log(show(() => n[k]), show(() => m[k]), show(() => t[k]), show(() => f[k]), show(() => y[k]));
  for (const k of [undefined, 1, 'size', 'name', 'length', 'x', null]) console.log(show(() => n[k]), show(() => m[k]), show(() => t[k]), show(() => f[k]), show(() => y[k]));
}
// Regular expressions and what they find.
{
  const r = /a(b)/gi;
  for (const k of ['source', 'flags', 'global', 'lastIndex', 'x']) console.log(show(() => r[k]));
  for (const k of [undefined, 1, 'source', 'flags', 'global', 'lastIndex', 'x', null]) console.log(show(() => r[k]));
  const x = r.exec('ab');
  for (const k of ['index', 'input', '0', '1', 'groups', 'length']) console.log(show(() => x[k]));
  for (const k of [undefined, 1, 'index', 'input', '0', '1', 'groups', 'length', null]) console.log(show(() => x[k]));
}
// Instances.
{
  const e = new TypeError('no', { cause: 3 });
  for (const k of ['message', 'name', 'cause', 'x']) console.log(e[k]);
  for (const k of [undefined, 1, 'message', 'name', 'cause', 'x', null]) console.log(e[k]);
  const o = new A();
  for (const k of ['x', 'y', 'v']) console.log(o[k]);
  for (const k of [undefined, 1, 'x', 'y', 'v', null]) console.log(o[k]);
  for (const k of ['z']) console.log(o[k]());
  for (const k of [undefined, 'z', 'y', 3]) console.log(typeof o[k]);
}
// Names that every object has.
{
  const o = { a: 1 };
  for (const k of ['toString', 'a']) console.log(typeof o[k]);
  for (const k of ['toString', 'a', 1, undefined]) console.log(typeof o[k]);
  for (const k of ['a', 'b', 'toString']) console.log(k in o, Object.hasOwn(o, k));
  for (const k of ['a', 'b', 'toString', 1]) console.log(k in o, Object.hasOwn(o, k));
}
