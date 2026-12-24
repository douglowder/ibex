// Programs that use something Ibex4 doesn't have. Each has to be refused, while it's compiled or when it runs, with the
// message that its first line gives. None may go on with a wrong value.
// ---- a BigInt isn't supported yet
console.log(12n);
// ---- the global `Date` isn't supported yet
console.log(new Date(0).getTime());
// ---- a tagged template isn't supported yet
const tag = (s, ...v) => s.join('|') + v; console.log(tag`a${1}b`);
// ---- a class that isn't at the top level of the program isn't supported yet
function make(n) { class B { x = n; } return new B(); } console.log(make(1).x);
// ---- `Function.prototype.bind` isn't supported yet
const add = (x) => x + 1; try { console.log(add.bind(null, 1)()); } catch (e) { console.log(e.name); }
// ---- waiting for an object with a method called `then` isn't supported yet
const t = { then(f) { f(1); } }; try { console.log(await t); } catch (e) { console.log(e.name); }
// ---- the global `Proxy` isn't supported yet
console.log(new Proxy({}, {}));
// ---- `localeCompare` with a language or options isn't supported yet
console.log('a'.localeCompare('b', 'de'));
// ---- an array method called on something that isn't an array isn't supported yet
for (const x of ['abc', { length: 1, 0: 'a' }]) try { console.log([].map.call(x, (y) => y)); } catch (e) { console.log(e.name); }
// ---- turning a function into text isn't supported yet
const f = (x) => x; try { console.log(`${[f, 1][0]}`); } catch (e) { console.log(e.name); }
// ---- cloning an object of a class isn't supported yet
class P { x = 1; } try { console.log(structuredClone([new P(), 1][0])); } catch (e) { console.log(e.name); }
// ---- reading a built-in method under a name computed at run time isn't supported yet
const o = [1]; let k = 'con'; for (const c of 'cat') k += c; try { console.log(o[k]); } catch (e) { console.log(e.name); }
// ---- `map` over elements that were never set, as in `new Array(3).map(f)`, isn't supported yet
function g(a) { return a.map((x) => x + 1); } const l = [1, 2, 3]; console.log(g(l)); l.length = 5; try { console.log(g(l)); } catch (e) { console.log(e.name); }
// ---- a callback that changes the length of the array it's called for isn't supported yet
const q = [3, 1, 2, 5]; try { console.log(q.findLast((x) => { q.pop(); q.pop(); return x > 9; })); } catch (e) { console.log(e.name); }
// ---- an object around a primitive value isn't supported yet
for (const x of ['ab', { a: 1 }]) try { console.log(Object.assign(x, { b: 1 })); } catch (e) { console.log(e.name); }
// ---- freezing a regular expression that remembers a position isn't supported yet
const freeze = (x) => Object.freeze(x); try { console.log(freeze(/a/g), freeze([1])); } catch (e) { console.log(e.name); }
// ---- Uncaught TypeError: Cannot read properties of null (reading 'x')
null.x;
// ---- Uncaught 5
await null; throw 5;
// ---- Uncaught Error: later
setTimeout(() => console.log('never'), 50); Promise.reject(new Error('later'));
