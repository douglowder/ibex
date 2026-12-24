// Methods that nothing calls or names, but that are asked for under names put together while the program runs.
class A { start() { return 1; } stop() { return 2; } } class B extends A { halt() { return 3; } get full() { return 4; } }
const a = new A(), b = new B(), parts = [['st', 'art'], ['st', 'op'], ['ha', 'lt'], ['fu', 'll'], ['no', 'ne']];
for (const [x, y] of parts) console.log(x + y, (x + y) in a, (x + y) in b, Object.hasOwn(b, x + y));
for (const o of [a, b]) for (const [x, y] of parts) console.log(typeof o[x + y], o[y.replace(/^/, x)] === undefined);
for (const o of [a, b, { start: 5 }]) console.log(parts.filter(([x, y]) => `${x}${y}` in o).length, parts.map((p) => typeof o[p.join('')]).join());
