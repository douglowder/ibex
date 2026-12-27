// Values that are waited for, and objects written under names that only the running program knows.
const hide = [(x) => x][Math.floor(Math.random())];
const table = {}; for (const k of ["a", "b", "c"]) table[hide(k)] = k === "b" ? () => 5 : k === "c" ? { x: 1 } : "text";
const f = async (k) => { const v = await table[k]; const w = await table; return [typeof v, w === table, typeof (await Promise.resolve(table)).b]; };
console.log(JSON.stringify(await Promise.all([f("a"), f("b"), f("c"), table.c, table])));
let done = 0; Promise.resolve(table).then((t) => { done += t === table; }); new Promise((ok) => ok(table)).then((t) => { done += t.b(); }); (async () => table)().then((t) => { done += t.c.x * 10; }); await null; await null; await null; await null; console.log(done);
