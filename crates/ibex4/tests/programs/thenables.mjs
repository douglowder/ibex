// Objects with a method called `then` stand for promises of their own, wherever one is waited for or resolved.
const hide = [(x) => x][Math.floor(Math.random())];
const out = [], say = (...a) => out.push(a.map((x) => typeof x === "string" ? x : JSON.stringify(x) ?? String(x)).join(" "));
class Lazy {
  constructor(value, how = 0) { this.value = value; this.how = how; this.asked = 0; }
  run() { this.asked++; return this.value * 2; }
  then(ok, no) {
    if (this.how === 1) return ok(this.run());
    if (this.how === 2) return no(new Error("refused " + this.value));
    if (this.how === 3) throw new RangeError("thrown " + this.value);
    if (this.how === 4) { ok(1); ok(2); no(3); throw 4; }
    if (this.how === 5) { ok(new Lazy(this.value + 1, 1)); return; }
    return Promise.resolve(this.run()).then(ok, no);
  }
  catch(no) { return Promise.resolve(this).then(undefined, no); }
}
// ---- waiting for one
say(await new Lazy(1), await new Lazy(2, 1), await new Lazy(3, 4), await new Lazy(4, 5));
for (const how of [2, 3]) try { await new Lazy(how, how); say("none"); } catch (e) { say(e.name, e.message); }
const lazy = new Lazy(7); say(await lazy, await lazy, lazy.asked);
const either = async (x) => { const r = await x; return [typeof r, r]; };
for (const x of hide([5, "text", null, new Lazy(6), Promise.resolve(8), Promise.resolve(new Lazy(9)), { then: 5 }, { then: (ok) => ok("literal") }, undefined])) say(await either(x));
// ---- giving one back
const give = async (k) => { if (k > 5) return k; if (k > 3) throw new Lazy(k); return new Lazy(k, k); };
for (const k of [0, 1, 2, 3, 4, 6]) try { say(k, await give(k)); } catch (e) { say(k, e instanceof Lazy ? "thrown as it is" : e.message); }
say(await (async () => { try { return await new Lazy(1, 2); } catch (e) { return "caught " + e.message; } finally { say("finally"); } })());
// ---- what else takes promises
say(await Promise.resolve(new Lazy(10)), await Promise.all([new Lazy(1), 2, new Lazy(3, 1), Promise.resolve(4)]), await Promise.race([new Lazy(5, 1), new Lazy(6, 2)]), (await Promise.allSettled([new Lazy(1), new Lazy(2, 2)])).map((r) => r.status + (r.value ?? r.reason.message)));
say(await new Promise((ok) => ok(new Lazy(11))), await new Promise((ok, no) => { ok(new Lazy(12)); no(new Error("too late")); ok(13); }), await Promise.reject(new Lazy(14)).catch((e) => e instanceof Lazy));
say(await Promise.resolve(1).then((x) => new Lazy(x + 1)), await Promise.reject(new Error("x")).catch((e) => new Lazy(20)), await Promise.resolve(1).then(() => new Lazy(3, 2)).catch((e) => e.message), await Promise.resolve(2).then((x) => new Lazy(x), () => 0).then((x) => x + 1), await Promise.resolve(5).finally(() => new Lazy(6)), await Promise.resolve(5).finally(() => new Lazy(6, 2)).catch((e) => e.message));
const { promise, resolve } = Promise.withResolvers(); resolve(new Lazy(15)); say(await promise);
say(await new Lazy(3, 2).catch((e) => "own catch " + e.message), await new Lazy(4).then((x) => x + 1), await new Lazy(4).then((x) => new Lazy(x)));
for await (const x of [new Lazy(1), 2, new Lazy(3, 1)]) say("item", x);
async function* numbers() { yield new Lazy(1); const got = yield 2; say("got", got); return new Lazy(3); }
{ const it = numbers(); say(await it.next(), await it.next(), await it.next("sent"), await it.next()); }
// ---- a `then` that isn't one, changes, or is worked out
const changing = { get then() { this.n = (this.n ?? 0) + 1; return this.n > 1 ? (ok) => ok("at last " + this.n) : undefined; } };
say((await changing) === changing, await changing, await changing); const failing = { get then() { throw new Error("no then"); } }; try { await failing; } catch (e) { say(e.message); }
const plain = { a: 1 }; say((await plain) === plain); plain.then = function (ok) { ok(this.a); }; say(await plain); delete plain.then; say((await plain) === plain);
class Child extends Lazy { then(ok, no) { return super.then((x) => ok("child " + x), no); } } say(await new Child(2), await Promise.all([new Child(3, 1)]));
// ---- in which order things happen
const log = []; const step = (name, n) => (async () => { for (let i = 0; i < n; i++) { await null; log.push(name + i); } })();
const waits = [
  async () => { await new Lazy(1, 1); log.push("lazy"); }, async () => { await new Lazy(1); log.push("lazy promise"); }, async () => { await (async () => new Lazy(1, 1))(); log.push("returned"); },
  async () => { await Promise.resolve(new Lazy(1, 1)); log.push("resolved"); }, () => Promise.resolve(1).then(() => new Lazy(1, 1)).then(() => { log.push("then"); }), () => Promise.reject(1).catch(() => new Lazy(1, 1)).then(() => { log.push("catch"); }),
  () => new Promise((ok) => ok(new Lazy(1, 5))).then(() => { log.push("twice"); }), async () => { await 1; log.push("number"); }, async () => { await Promise.resolve(1); log.push("promise"); }, () => Promise.all([new Lazy(1, 1), 1]).then(() => { log.push("all"); }),
];
for (const w of waits) { await Promise.all([step("t", 9), w()]); say(log.splice(0).join(" ")); }
await Promise.all([step("t", 9), ...waits.map((w) => w())]); say(log.splice(0).join(" "));
console.log(out.join("\n"));
{
  const later = (ms, f) => setTimeout(f, ms);
  // Only the first answer counts, also while it's still waiting for something else.
  const slow = { then(f) { later(2, () => f("slow")); } };
  console.log(await { then(f, g) { f(slow); f("fast"); g(new Error("no")); } });
  console.log(await { then(f, g) { f("first"); throw new Error("too late"); } });
  try { await { then(f, g) { g("refused"); f("fine"); } }; } catch (e) { console.log("caught", e); }
  // A function can have one too.
  const fn = () => 1;
  fn.then = (f) => f("from a function");
  console.log(await fn, await Promise.resolve(fn));
  // An error on the way to `then` belongs to the promise.
  const bad = { get then() { throw new RangeError("no then"); } };
  let give;
  const p = new Promise((f) => { give = f; });
  console.log(give(bad));
  for (const q of [p, Promise.resolve(bad), Promise.resolve(1).then(() => bad)]) try { await q; } catch (e) { console.log(e.name, e.message); }
}
