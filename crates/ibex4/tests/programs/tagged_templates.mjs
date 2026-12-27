// Tagged templates: the list of texts, its `raw`, and the values between them.
const hide = (x) => [x, "?"].at(0);
const parts = (strings, ...values) => [strings, values];
const name = hide("Ann");

// ----- what a tag gets -----
{
  const [strings, values] = parts`Hello, ${name}!\n${1 + 1}${[3]}`;
  console.log(strings, strings.raw, values, strings.length, values.length);
  console.log(Object.keys(strings), "raw" in strings, JSON.stringify(strings), Array.isArray(strings.raw), Array.isArray(strings));
  console.log(Object.isFrozen(strings), Object.isFrozen(strings.raw), strings.propertyIsEnumerable("raw"));
  for (const change of [() => { strings[0] = "x"; }, () => { strings.push("x"); }, () => { strings.raw[1] = "x"; }, () => { strings.raw = []; }]) {
    try { change(); console.log("changed"); } catch (e) { console.log(e.name, e.message); }
  }
  console.log(parts`only`, parts``, parts`${1}`[0].length, parts`${1}${2}`[0]);
  const odd = parts`a\u{41}\x41\q\\${0}\unicode and \xerxes${1}\
end \`tick\` \${x}`;
  console.log(odd[0], odd[0].raw, odd[0][1] === undefined);
}

// ----- one list for each place -----
{
  const here = (n) => parts`a${n}b`[0];
  const there = (n) => parts`a${n}b`[0];
  console.log(here(1) === here(2), here(1) === there(1), here(1).raw === here(3).raw);
  const seen = new Set();
  for (let i = 0; i < 4; i++) seen.add(parts`${i}`[0]).add(here(i));
  console.log(seen.size);
  const cache = new WeakMap();
  let made = 0;
  const compiled = (strings, ...values) => {
    let f = cache.get(strings);
    if (!f) {
      made++;
      const texts = strings.map((s) => s.toUpperCase());
      cache.set(strings, f = (vs) => texts.map((t, i) => t + (vs[i] ?? "")).join(""));
    }
    return f(values);
  };
  const row = (a, b) => compiled`<td>${a}</td><td>${b}</td>`;
  console.log([1, 2, 3].map((x) => row(x, x * x)).join("|"), compiled`plain`, made);
}

// ----- an ordinary html tag, with templates in templates -----
{
  class Safe { constructor(text) { this.text = text; } toString() { return this.text; } }
  const escapes = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
  const show = (v) => Array.isArray(v) ? v.map(show).join("") : v === false || v == null ? "" : v instanceof Safe ? v.text : String(v).replace(/[&<>"]/g, (c) => escapes[c]);
  const html = (strings, ...values) => {
    let out = strings[0];
    for (let i = 1; i < strings.length; i++) out += show(values[i - 1]) + strings[i];
    return new Safe(out);
  };
  const item = ({ title, tags, done }) => html`<li class="${done && "done"}">${title}${tags.map((t) => html` <b>#${t}</b>`)}</li>`;
  const list = [{ title: "Milk & <eggs>", tags: ["shop", "\"now\""], done: true }, { title: "Rest", tags: [], done: false }];
  console.log(String(html`<ul>
  ${list.map(item)}
</ul>${undefined}${null}${0}`));
  const joined = (strings, ...values) => strings.reduce((all, s, i) => all + values[i - 1] + s);
  console.log(joined`1${2}3${4}5`, joined`x`);
  const [[first, ...rest], ...given] = parts`a${1}b${2}c`;
  console.log(first, rest, given);
  console.log(parts`${parts`${parts`in`[0][0]}`[1][0]}`[1][0], [...parts`p${1}q`[0]], [...parts`p${1}q`[0].entries()], parts`p${1}q`[0].at(-1));
}

// ----- `this`, and what comes first -----
{
  const log = [];
  const say = (x) => (log.push(x), x);
  const o = {
    mark: "o",
    get tag() { log.push("tag"); return function (strings, ...values) { log.push("call"); return this.mark + strings.join("_") + values; }; },
    make(strings) { return (more, ...values) => strings[0] + more.join("-") + values; },
  };
  console.log(o.tag`a${say(1)}b${say(2)}c`, o["tag"]`x`, log.join());
  console.log(o.make`one``two${3}three`, (() => parts)()`f`[0][0], (0, o.make)`z``y`);
  class Base { tag(strings, v) { return `${this.id}:${strings.raw[0]}:${v}`; } static of(strings) { return strings[0].length; } }
  class Child extends Base { id = 7; #own(strings, v) { return strings[1] + v + this.id; } run(v) { return [super.tag`s\t${v}`, this.#own`l${v}r`, this.tag`t${v}`]; } }
  console.log(new Child().run(hide(5)), Child.of`four`);
  function plain(strings) { return [this === undefined, arguments.length, strings?.length]; }
  console.log(plain`a${1}b${2}`, plain.call`x`);
  const kept = [];
  function keep(strings, v) { let n = v * 10; kept.push(() => n++); }
  for (let i = 0; i < 3; i++) keep`x${i}`;
  console.log(kept.map((f) => f()), kept.map((f) => f()));
  const deep = (strings, n) => n ? strings[1] + deep`<${n - 1}>` : strings[0];
  console.log(deep`[${3}]`);
  class Made { what = "made"; }
  const pick = (strings) => strings[0] === "thing" ? Made : null;
  console.log(new (pick`thing`)().what, new pick`thing`().what);
}

// ----- what isn't a function -----
for (const f of [() => { const nope = hide(undefined); return nope`x`; }, () => { const o = hide({}); return o.tag`x${1}`; }, () => hide(null)`x`]) {
  try { console.log(f()); } catch (e) { console.log(e.name, e.message); }
}

// ----- `String.raw` -----
{
  const log = [];
  const says = (n) => ({ toString() { log.push("text " + n); return "<" + n + ">"; } });
  const get = (n) => (log.push("get " + n), says(n));
  console.log(String.raw`C:\new\table${get(1)}\u00e9${get(2)}`, log);
  console.log(String.raw`\`${`\``}\${`, String.raw``.length, String.raw`${1}${null}${undefined}${[1, [2, 3]]}`, String.raw`line\
end`.length);
  try { console.log(String.raw`a${Symbol("s")}`); } catch (e) { console.log(e.name, e.message); }
  const source = new RegExp(String.raw`^\d+\s${hide("[a-z]")}+$`);
  console.log(source.test("12 abc"), source.test("12abc"), source.source);
}

// ----- values that are waited for -----
const later = (x) => new Promise((done) => setTimeout(done, 1, x));
async function page(user) {
  const tag = async (strings, ...values) => strings.join("*") + (await Promise.all(values)).join();
  return [parts`<p>${await later(user)}</p>`[1][0], await tag`a${later(1)}b${2}c`, parts`x${await later(1)}y${await later(2)}`];
}
function* steps() {
  const got = parts`a${yield 1}b${yield 2}`;
  yield got[0].length + got[1].join();
}
const walk = steps();
console.log(walk.next().value, walk.next("x").value, walk.next("y").value);
console.log(...await page("Bo"));
console.log((await page("Cy"))[2][0] === (await page("Di"))[2][0]);
