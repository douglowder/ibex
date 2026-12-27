// Async generators: the order in which things run, requests that wait, and every way to stop.
const out = [];
const log = (...a) => { out.push(a.join(" ")); };
const flush = (title) => { console.log(title + ": " + out.join(", ")); out.length = 0; };
const ticks = async (name, n) => { for (let i = 0; i < n; i++) { log(name + i); await null; } };
const show = (r) => JSON.stringify(r);

async function* plain(n) { for (let i = 0; i < n; i++) { log("make" + i); yield i; } }
{
  const t = ticks("t", 14);
  for await (const x of plain(3)) log("got" + x);
  log("over"); await t; flush("ticks of a loop");
}
{
  const t = ticks("t", 14), g = plain(2);
  g.next().then((r) => log(show(r))); g.next().then((r) => log(show(r))); g.next().then((r) => log(show(r))); g.next().then((r) => log(show(r)));
  await t; flush("four at once");
}
async function* promises() { log("a"); yield Promise.resolve("p1"); log("b"); yield new Promise((r) => setTimeout(r, 1, "p2")); log("c"); return Promise.resolve("p3"); }
{
  const t = ticks("t", 12), g = promises();
  for (let i = 0; i < 4; i++) log(show(await g.next()));
  await t; flush("promises");
}
async function* careful(...what) {
  try { for (const w of what) { log("give " + w); const got = yield w; log("sent " + got); } } catch (e) { log("caught " + e); yield "after"; } finally { log("cleaning"); await null; log("clean"); }
  return "end";
}
{
  const g = careful(1, 2, 3);
  log(show(await g.next("ignored"))); log(show(await g.next("x"))); log(show(await g.throw("oops"))); log(show(await g.next())); log(show(await g.next())); flush("throw");
}
{
  const g = careful(1, 2);
  log(show(await g.next())); log(show(await g.return("early"))); log(show(await g.next())); log(show(await g.return("late"))); flush("return");
}
{
  const g = careful(1, 2), t = ticks("t", 12);
  const all = [g.next("a"), g.next("b"), g.return(Promise.resolve("r")), g.next("c"), g.throw("t").catch((e) => "failed " + e), g.return("z")];
  for (const p of all) p.then?.((r) => log(show(r))); await Promise.all(all); await t; flush("a queue");
}
{
  const g = careful(1); log(show(await g.return("before"))); log(show(await g.next())); const h = careful(1);
  try { await h.throw(new Error("before")); } catch (e) { log(e.message); } log(show(await h.next())); flush("before the start");
}
{
  const g = careful(1), bad = Promise.reject(new Error("bad")); try { await g.return(bad); } catch (e) { log(e.message); } log(show(await g.next())); flush("a failed promise to return");
  const h = careful(1, 2); await h.next(); log(show(await h.return(Promise.reject("rejected")))); log(show(await h.next())); log(show(await h.next())); flush("the same inside");
}
const stops = {
  break: async () => { for await (const x of careful(1, 2, 3)) { log("x" + x); if (x === 2) break; } log("after"); },
  return: async () => { for await (const x of careful(1, 2, 3)) { log("x" + x); if (x === 2) return "gone"; } },
  throw: async () => { try { for await (const x of careful(1, 2, 3)) { log("x" + x); if (x === 2) throw "mine"; } } catch (e) { log("e " + e); } },
  continue: async () => { outer: for (const y of [1, 2]) { for await (const x of careful(1, 2, 3)) { if (x === 2) continue outer; log("xy" + x + y); } } },
  finally: async () => { try { for await (const x of careful(1, 2)) { try { return x; } finally { log("inner"); } } } finally { log("outer"); } },
};
for (const k in stops) { const t = ticks("t", 6); log(String(await stops[k]())); await t; flush(k); }
async function* bad() { yield 1; throw new Error("from inside"); }
{ const t = ticks("t", 8); try { for await (const x of bad()) log(x); } catch (e) { log(e.message); } await t; flush("an error"); }
{ const g = bad(); log(show(await g.next())); try { await g.next(); } catch (e) { log(e.message); } log(show(await g.next())); flush("an error once"); }
async function* chain(from, f) { for await (const x of from) { const y = await f(x); if (y !== undefined) yield y; } }
{
  const t = ticks("t", 30); let sum = 0;
  for await (const x of chain(chain(plain(5), async (x) => x * 2), (x) => (x % 4 ? undefined : x + 0.5))) { sum += x; log("sum" + sum); } await t; flush("a chain");
}
{
  const g = plain(6), take = async (n) => { for await (const x of g) log(n + x); log(n + "done"); };
  await Promise.all([take("A"), take("B"), take("C")]); flush("three loops over one");
}
class Source { #n; constructor(n) { this.#n = n; } async *items() { for (let i = 0; i < this.#n; i++) yield { i, of: this.#n }; } static async *none() {} }
{ let s = ""; for await (const { i, of } of new Source(3).items()) s += i + "/" + of + " "; for await (const x of Source.none()) s += x; log(s); flush("methods"); }
