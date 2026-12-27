// Built-in functions written in JavaScript. Each call in a program gets its own copy, compiled for exactly the
// types it uses, so callbacks are called directly and can be inlined.

// Merge sort: stable, as the language requires, with short runs sorted by insertion.
function $sort(a, before) {
  const n = a.length;
  for (let lo = 0; lo < n; lo += 8) {
    const hi = lo + 8 < n ? lo + 8 : n;
    for (let i = lo + 1; i < hi; i++) {
      const x = a[i];
      let j = i - 1;
      while (j >= lo && before(x, a[j]) < 0) {
        a[j + 1] = a[j];
        j--;
      }
      a[j + 1] = x;
    }
  }
  if (n <= 8) return;
  let from = a;
  let to = a.slice();
  for (let width = 8; width < n; width *= 2) {
    for (let lo = 0; lo < n; lo += 2 * width) {
      const mid = lo + width < n ? lo + width : n;
      const hi = lo + 2 * width < n ? lo + 2 * width : n;
      let i = lo;
      let j = mid;
      for (let k = lo; k < hi; k++) {
        if (i < mid && (j >= hi || !(before(from[j], from[i]) < 0))) to[k] = from[i++];
        else to[k] = from[j++];
      }
    }
    const t = from;
    from = to;
    to = t;
  }
  if (from !== a) for (let i = 0; i < n; i++) a[i] = from[i];
}

// Undefined isn't compared and goes last, with only missing elements after it.
function $sortSome(a, before) {
  const some = [];
  let nones = 0;
  let missing = false;
  for (let i = 0; i < a.length; i++) {
    if (!(i in a)) missing = true;
    else {
      const x = a[i];
      if (x === undefined) nones++;
      else some.push(x);
    }
  }
  some.sort(before);
  let i = 0;
  for (const x of some) a[i++] = x;
  for (; nones > 0; nones--) a[i++] = undefined;
  if (missing) for (; i < a.length; i++) delete a[i];
}

// Missing elements stay missing. `$$call(f, self, x)` is `f.call(self, x)`, whatever properties `f` has.
function $map(items, f, self) {
  const n = items.length;
  const out = new Array(n);
  for (let i = 0; i < n; i++) if (i in items) out[i] = $$call(f, self, items[i], i, items);
  return out;
}

function $copyWithin(items, to, from, end) {
  const n = items.length;
  let i = Math.trunc(to) || 0;
  if (i < 0) i = Math.max(i + n, 0);
  const part = items.slice(from, end);
  for (let k = 0; k < part.length && i < n; k++, i++) {
    if (k in part) items[i] = part[k];
    else delete items[i];
  }
}

function $flat(items) {
  const out = [];
  for (let i = 0; i < items.length; i++) {
    if (!(i in items)) continue;
    const x = items[i];
    if (Array.isArray(x)) {
      for (let j = 0; j < x.length; j++) if (j in x) out.push(x[j]);
    } else out.push(x);
  }
  return out;
}

function $flatDeep(items, depth) {
  const out = [];
  function go(list, d) {
    for (let i = 0; i < list.length; i++) {
      if (!(i in list)) continue;
      const x = list[i];
      if (d > 0 && Array.isArray(x)) go(x, d - 1);
      else out.push(x);
    }
  }
  go(items, depth === undefined ? 1 : Math.trunc(depth));
  return out;
}

function $flatMap(items, f, self) {
  const out = [];
  for (let i = 0; i < items.length; i++) {
    if (!(i in items)) continue;
    const x = $$call(f, self, items[i], i, items);
    if (Array.isArray(x)) {
      for (let j = 0; j < x.length; j++) if (j in x) out.push(x[j]);
    } else out.push(x);
  }
  return out;
}

function $reduceRight(items, f, init) {
  let acc = init;
  for (let i = items.length - 1; i >= 0; i--) if (i in items) acc = f(acc, items[i], i, items);
  return acc;
}

function $reduceRightOnly(items, f) {
  let i = items.length - 1;
  while (i >= 0 && !(i in items)) i--;
  if (i < 0) throw new TypeError("Reduce of empty array with no initial value");
  let acc = items[i--];
  for (; i >= 0; i--) if (i in items) acc = f(acc, items[i], i, items);
  return acc;
}

function $findLast(items, f, self) {
  for (let i = items.length - 1; i >= 0; i--) {
    const x = items[i];
    if ($$call(f, self, x, i, items)) return x;
  }
  return undefined;
}

function $findLastIndex(items, f, self) {
  for (let i = items.length - 1; i >= 0; i--) if ($$call(f, self, items[i], i, items)) return i;
  return -1;
}

function $toReversed(items) {
  const out = [];
  for (let i = items.length - 1; i >= 0; i--) out.push(items[i]);
  return out;
}

function $toSorted(items, before) {
  const out = [];
  for (let i = 0; i < items.length; i++) out.push(items[i]);
  return before === undefined ? out.sort() : out.sort(before);
}

function $from(items, map, self) {
  const out = [], plain = $$plain(items);
  let i = 0;
  if (plain !== undefined) {
    const n = Math.trunc(plain.length);
    for (; i < n; i++) out.push(map === undefined ? plain[i] : $$call(map, self, plain[i], i));
    return out;
  }
  if (map === undefined) return [...items];
  for (const x of items) out.push($$call(map, self, x, i++));
  return out;
}

function $groupBy(items, f) {
  if (items === null || items === undefined) throw new TypeError("Object.groupBy called on null or undefined");
  const out = $$bare();
  let i = 0;
  for (const x of items) {
    let k = f(x, i++);
    // Only once, if that runs code of the program.
    if (typeof k === "object" || typeof k === "function") k = `${k}`;
    const list = out[k];
    if (list === undefined) out[k] = [x];
    else list.push(x);
  }
  return out;
}

function $mapGroupBy(items, f) {
  if (items === null || items === undefined) throw new TypeError("Map.groupBy called on null or undefined");
  const out = new Map();
  let i = 0;
  for (const x of items) {
    const k = f(x, i++), list = out.get(k);
    if (list === undefined) out.set(k, [x]);
    else list.push(x);
  }
  return out;
}

// ----- typed arrays -----
// `$$like(items, n)` is a new array of the same kind.

function $typedMap(items, f, self) {
  const n = items.length;
  const out = $$like(items, n);
  for (let i = 0; i < n; i++) out[i] = $$call(f, self, items[i], i, items);
  return out;
}

function $typedFilter(items, f, self) {
  const n = items.length;
  const out = $$like(items, n);
  let k = 0;
  for (let i = 0; i < n; i++) {
    const x = items[i];
    if ($$call(f, self, x, i, items)) out[k++] = x;
  }
  return out.slice(0, k);
}

function $typedToSorted(items, before) {
  const out = items.slice();
  return before === undefined ? out.sort() : out.sort(before);
}

function $typedToReversed(items) {
  return items.slice().reverse();
}

function $typedWith(items, at, x) {
  const n = items.length;
  let i = Math.trunc(at) || 0;
  if (i < 0) i += n;
  const y = Number(x);
  if (!(i >= 0 && i < n)) throw new RangeError("Invalid typed array index");
  const out = items.slice();
  out[i] = y;
  return out;
}

// All values are read before the first is mapped.
function $typedFrom(Kind, items, map, self) {
  const plain = $$plain(items);
  if (plain !== undefined) {
    const n = Math.max(Math.trunc(plain.length) || 0, 0), out = new Kind(n);
    for (let i = 0; i < n; i++) out[i] = map === undefined ? plain[i] : $$call(map, self, plain[i], i);
    return out;
  }
  if (map === undefined) return typeof items === 'string' || $$own(items) !== undefined ? new Kind([...items]) : new Kind(items);
  const list = [...items];
  const n = list.length;
  const out = new Kind(n);
  for (let i = 0; i < n; i++) out[i] = $$call(map, self, list[i], i);
  return out;
}

function $typedOf(Kind, ...items) {
  return new Kind(items);
}

// ----- maps and sets -----
function $mapEach(items, f, self) {
  for (const [k, x] of items) $$call(f, self, x, k, items);
}

function $setEach(items, f, self) {
  for (const x of items) $$call(f, self, x, x, items);
}

/// The second argument of an error.
function $cause(e, o) {
  if ((typeof o === 'object' && o !== null || typeof o === 'function') && 'cause' in o) {
    Object.defineProperty(e, 'cause', { value: o.cause, writable: true, enumerable: false, configurable: true });
  }
}

// ----- functions -----
// One for each number of arguments given in advance, for functions that take few and can't tell how many there are.

function $bind0(f, self) {
  const $bound = (a, b, c, d, e, g) => $$call(f, self, a, b, c, d, e, g);
  return $bound;
}

function $bind1(f, self, x) {
  const $bound = (a, b, c, d, e, g) => $$call(f, self, x, a, b, c, d, e, g);
  return $bound;
}

function $bind2(f, self, x, y) {
  const $bound = (a, b, c, d, e, g) => $$call(f, self, x, y, a, b, c, d, e, g);
  return $bound;
}

function $bind3(f, self, x, y, z) {
  const $bound = (a, b, c, d, e, g) => $$call(f, self, x, y, z, a, b, c, d, e, g);
  return $bound;
}

function $bind(f, self, ...first) {
  const $bound = (...more) => $$apply(f, self, first.concat(more));
  return $bound;
}

// ----- promises -----
// Names that start with `$$` are functions of the runtime that only this file can use.

function $promise(run) {
  const p = $$pending();
  try {
    run((x) => { $$fulfill(p, x); }, (e) => { $$reject(p, e); });
  } catch (e) {
    $$reject(p, e);
  }
  return p;
}

// What resolving a promise does with an object that has a method called `then`: that decides instead, but later.
function $fulfill(p, x) {
  if (!$$lock(p)) return;
  const take = (x) => {
    let then;
    if ((typeof x === "object" && x !== null || typeof x === "function") && !(x instanceof Promise)) {
      try { then = x.then; } catch (e) { $$fail(p, e); return; }
    }
    if (typeof then !== "function") { $$finish(p, x); return; }
    let open = true;
    const first = () => { const was = open; open = false; return was; };
    Promise.resolve().then(() => {
      try {
        $$call(then, x, (v) => { if (first()) take(v); }, (e) => { if (first()) $$fail(p, e); });
      } catch (e) {
        if (first()) $$fail(p, e);
      }
    });
  };
  take(x);
}

// `Promise.resolve` for something that may be such an object. Waiting does the same first.
function $adopt(x) {
  if (x instanceof Promise) return x;
  const p = $$pending();
  $$fulfill(p, x);
  return p;
}

// The same for what the functions given to `then` and `catch` return.
function $then(p, f, g) {
  const q = $$pending();
  const run = (h, x) => {
    let y;
    try { y = h(x); } catch (e) { $$reject(q, e); return; }
    $$fulfill(q, y);
  };
  p.then(typeof f === "function" ? (x) => { run(f, x); } : (x) => { $$fulfill(q, x); }, typeof g === "function" ? (e) => { run(g, e); } : (e) => { $$reject(q, e); });
  return q;
}

function $catch(p, g) {
  return p.then(undefined, g);
}

function $withResolvers() {
  const promise = $$pending();
  return { promise, resolve: (x) => { $$fulfill(promise, x); }, reject: (e) => { $$reject(promise, e); } };
}

function $finally(p, f) {
  if (typeof f !== 'function') return p.then(f, f);
  return p.then(
    (x) => Promise.resolve(f()).then(() => x),
    (e) => Promise.resolve(f()).then(() => { throw e; }),
  );
}

// When the last promise has its answer, all of them do, so there's no need to collect the answers one by one.
function $all(items) {
  return new Promise((resolve, reject) => {
    const all = [];
    let left = 1;
    const done = () => { if (--left === 0) resolve(all.map((p) => $$settled(p))); };
    for (const x of items) {
      const p = Promise.resolve(x);
      left++;
      all.push(p);
      p.then(done, reject);
    }
    done();
  });
}

function $allSettled(items) {
  return new Promise((resolve) => {
    const all = [];
    let left = 1;
    const done = () => { if (--left === 0) resolve(all); };
    for (const x of items) {
      const p = Promise.resolve(x);
      const i = all.length;
      left++;
      all.push({ status: "fulfilled", value: undefined });
      p.then((value) => { all[i] = { status: "fulfilled", value }; done(); }, (reason) => { all[i] = { status: "rejected", reason }; done(); });
    }
    done();
  });
}

function $race(items) {
  return new Promise((resolve, reject) => {
    for (const x of items) Promise.resolve(x).then(resolve, reject);
  });
}

// ----- regular expressions -----
// `$$find` looks for a match from a position on. Right after it, `$$start` and `$$end` tell where so many of its groups
// are. `$replace0` to `$replace9` are made from `front/replace.js`.

function $replaceText(s, x, f) {
  const i = s.indexOf(x);
  return i < 0 ? s : s.slice(0, i) + String(f(x, i, s)) + s.slice(i + x.length);
}

function $matchAll(s, by) {
  if (typeof by !== "string" && !by.global) throw new TypeError("String.prototype.matchAll called with a non-global RegExp argument");
  const re = typeof by === "string" ? new RegExp(by, "g") : new RegExp(by);
  if (typeof by !== "string") re.lastIndex = by.lastIndex;
  const all = function* () {
    for (;;) {
      const m = re.exec(s);
      if (m === null) return;
      if (m[0] === "") re.lastIndex += (re.unicode || re.unicodeSets) && s.codePointAt(re.lastIndex) > 65535 ? 2 : 1;
      yield m;
    }
  };
  return all();
}

// ----- objects with a `[Symbol.iterator]` of their own -----
// What a loop goes over: the same value if the language says how, or else what the object's method gives. If that is an
// object of the program too, a generator asks it. `all` is for `yield*`, which hands on whatever comes back to it.
function $iterable(x, all) {
  const f = $$iterator(x);
  if (f === undefined) return x;
  const got = $$call(f, x);
  if (typeof got !== "object" || got === null) throw new TypeError("Result of the Symbol.iterator method is not an object");
  const it = $$own(got);
  if (it === undefined) return got;
  const next = it.next;
  const checked = (r) => {
    if (typeof r !== "object" || r === null) throw new TypeError(`Iterator result ${r} is not an object`);
    return r;
  };
  const step = (sent) => checked($$call(next, it, sent));
  const steps = function* () {
    let sent;
    for (;;) {
      const r = step(sent);
      if (r.done) return r.value;
      sent = yield r.value;
    }
  };
  const closing = function* () {
    let sent, going = false;
    try {
      for (;;) {
        const r = step(sent);
        if (r.done) return r.value;
        going = true;
        sent = yield r.value;
        going = false;
      }
    } finally {
      if (going) checked(it.return());
    }
  };
  const handing = function* () {
    let sent, how = "go on";
    for (;;) {
      let r;
      if (how === "go on") r = step(sent);
      else if (how === "return") {
        const f = it.return;
        if (f === undefined) return sent;
        r = checked($$call(f, it, sent));
      } else {
        const f = it.throw;
        if (f === undefined) {
          if (it.return !== undefined) checked(it.return());
          throw new TypeError("The iterator does not provide a 'throw' method.");
        }
        r = checked($$call(f, it, sent));
      }
      if (r.done) return r.value;
      how = "return";
      try {
        sent = yield r.value;
        how = "go on";
      } catch (e) {
        sent = e;
        how = "throw";
      } finally {
        if (how === "return") {
          sent = $$leaving;
          continue;
        }
      }
    }
  };
  return all ? handing() : it.return === undefined ? steps() : closing();
}

function $points(x) {
  return Array.from(x).values();
}

// ----- `for await` over anything but an async generator -----
// How to ask for the next item, whether to say that the loop stops early, and how. What a loop goes over says so, or else
// each item of a common iteration is waited for.
function $async(x) {
  const f = $$asyncIterator(x);
  if (f !== undefined && f !== null) {
    const it = $$call(f, x);
    if (typeof it !== "object" && typeof it !== "function" || it === null) throw new TypeError("Result of the Symbol.asyncIterator method is not an object");
    const next = it.next;
    let end;
    return { ask: () => $$call(next, it), closes: () => (end = it.return) !== undefined && end !== null, leave: () => $$call(end, it) };
  }
  const own = $$iterator(x);
  const checked = (r) => {
    if (typeof r !== "object" && typeof r !== "function" || r === null) throw new TypeError(`Iterator result ${r} is not an object`);
    return r;
  };
  let step, stop;
  const walk = (it) => {
    step = () => it.next();
    stop = () => $$stop(it);
  };
  if (own === undefined || own === null) walk($$walk(x));
  else {
    const got = $$call(own, x);
    if (typeof got !== "object" && typeof got !== "function" || got === null) throw new TypeError("Result of the Symbol.iterator method is not an object");
    const it = $$own(got);
    if (it === undefined) walk($$walk(got));
    else {
      const next = it.next;
      step = () => checked($$call(next, it));
      stop = () => {
        const f = it.return;
        return f === undefined || f === null ? null : checked($$call(f, it));
      };
    }
  }
  const wait = (r, going) => {
    const done = !!r.done;
    let p;
    try {
      p = Promise.resolve(r.value);
    } catch (e) {
      if (!done && going) stop();
      throw e;
    }
    return p.then((value) => ({ value, done }), (e) => {
      if (!done && going) try { stop(); } catch {}
      throw e;
    });
  };
  return {
    ask: () => {
      try { return wait(step(), true); } catch (e) { return Promise.reject(e); }
    },
    closes: () => true,
    leave: () => {
      try {
        const r = stop();
        return r === null ? Promise.resolve({ value: undefined, done: true }) : wait(r, false);
      } catch (e) { return Promise.reject(e); }
    },
  };
}

function $asyncAsk(it) {
  return $$adopt(it.ask());
}

function $asyncCloses(it) {
  return it.closes();
}

function $asyncLeave(it) {
  return $$adopt(it.leave());
}

function $asyncChecked(r) {
  if (typeof r !== "object" && typeof r !== "function" || r === null) throw new TypeError(`Iterator result ${r} is not an object`);
  return r;
}

function $asyncOver(r) {
  if (typeof r !== "object" && typeof r !== "function" || r === null) throw new TypeError(`Iterator result ${r} is not an object`);
  return !!r.done;
}

function $asyncItem(r) {
  return r.value;
}

// ----- `Object.entries(o).map(f)` and the like -----
// The array for each pair is made here, so it isn't made at all if the callback only takes it apart. Reading the values
// can't change which names there are: this is only used by programs in which objects themselves have no getters.
function $entriesMap(o, f) {
  const k = Object.keys(o), x = Object.values(o), n = k.length, out = new Array(n);
  for (let i = 0; i < n; i++) out[i] = f([k[i], x[i]], i);
  return out;
}

function $entriesForEach(o, f) {
  const k = Object.keys(o), x = Object.values(o), n = k.length;
  for (let i = 0; i < n; i++) f([k[i], x[i]], i);
}

function $entriesSome(o, f) {
  const k = Object.keys(o), x = Object.values(o), n = k.length;
  for (let i = 0; i < n; i++) if (f([k[i], x[i]], i)) return true;
  return false;
}

function $entriesEvery(o, f) {
  const k = Object.keys(o), x = Object.values(o), n = k.length;
  for (let i = 0; i < n; i++) if (!f([k[i], x[i]], i)) return false;
  return true;
}

function $entriesFilter(o, f) {
  const k = Object.keys(o), x = Object.values(o), n = k.length, out = [];
  for (let i = 0; i < n; i++) if (f([k[i], x[i]], i)) out.push([k[i], x[i]]);
  return out;
}

function $entriesFind(o, f) {
  const k = Object.keys(o), x = Object.values(o), n = k.length;
  for (let i = 0; i < n; i++) if (f([k[i], x[i]], i)) return [k[i], x[i]];
}

function $entriesFlatMap(o, f) {
  const k = Object.keys(o), x = Object.values(o), n = k.length, out = [];
  for (let i = 0; i < n; i++) {
    const y = f([k[i], x[i]], i);
    if (Array.isArray(y)) {
      for (let j = 0; j < y.length; j++) if (j in y) out.push(y[j]);
    } else out.push(y);
  }
  return out;
}

function $entriesReduce(o, f, a) {
  const k = Object.keys(o), x = Object.values(o), n = k.length;
  for (let i = 0; i < n; i++) a = f(a, [k[i], x[i]], i);
  return a;
}

// ----- JSON with a function -----
// The function is given every value, with the one it's in, and says what to write in its place.
function $stringify(value, f, space) {
  if (typeof f !== "function") return JSON.stringify(value, f, space);
  const gap = typeof space === "number" ? " ".repeat(Math.max(0, Math.min(10, space))) : typeof space === "string" ? space.slice(0, 10) : "";
  const around = [];
  const write = (holder, key, x, before) => {
    if ((typeof x === "object" && x !== null) || typeof x === "function") {
      const own = x.toJSON;
      if (typeof own === "function") x = $$call(own, x, key);
    }
    x = $$call(f, holder, key, x);
    if (typeof x === "function") return undefined;
    if (typeof x !== "object" || x === null || x instanceof String) return JSON.stringify(x);
    if (around.includes(x)) throw new TypeError("Converting circular structure to JSON");
    around.push(x);
    const inside = before + gap, list = Array.isArray(x), parts = [];
    if (list) {
      for (let i = 0; i < x.length; i++) parts.push(write(x, `${i}`, x[i], inside) ?? "null");
    } else {
      for (const k of Object.keys(x)) {
        const text = write(x, k, x[k], inside);
        if (text !== undefined) parts.push(JSON.stringify(k) + (gap === "" ? ":" : ": ") + text);
      }
    }
    around.pop();
    const open = list ? "[" : "{", close = list ? "]" : "}";
    if (parts.length === 0) return open + close;
    return gap === "" ? open + parts.join(",") + close : `${open}\n${inside}${parts.join(`,\n${inside}`)}\n${before}${close}`;
  };
  return write({ "": value }, "", value, "");
}

// The function is given every value, the innermost first, and says what comes in its place. The parsed data itself isn't
// changed, which only a function that uses `this` could tell. Those are refused.
function $parse(text, f) {
  if (typeof f !== "function") return JSON.parse(text);
  const look = (x) => {
    if (typeof x !== "object" || x === null) return x;
    if (Array.isArray(x)) {
      const out = x.slice();
      for (let i = 0; i < x.length; i++) {
        const y = f(`${i}`, look(x[i]));
        if (y === undefined) delete out[i];
        else out[i] = y;
      }
      return out;
    }
    const out = { ...x };
    for (const k of Object.keys(x)) {
      const y = f(k, look(x[k]));
      if (y === undefined) delete out[k];
      else out[k] = y;
    }
    return out;
  };
  return f("", look(JSON.parse(text)));
}

// What reading, writing, looking for and deleting a property of a proxy do. Each name that the program gives has a copy of
// these, and there's one for names that are only known when it runs. `$$trap` calls the copy of the handler's function
// that belongs to the same name.
function $proxyGet(p, name) {
  const t = $$target(p);
  const h = $$handler(p);
  const f = h.get;
  if (f === undefined || f === null) return t[name];
  return $$trap(f, h, t, name, p);
}
function $proxySet(p, name, x) {
  const t = $$target(p);
  const h = $$handler(p);
  const f = h.set;
  if (f === undefined || f === null) t[name] = x;
  else if (!$$trap(f, h, t, name, x, p)) throw new TypeError("'set' on proxy: trap returned falsish for property '" + String(name) + "'");
}
function $proxyHas(p, name) {
  const t = $$target(p);
  const h = $$handler(p);
  const f = h.has;
  if (f === undefined || f === null) return name in t;
  return !!$$trap(f, h, t, name);
}
function $proxyDelete(p, name) {
  const t = $$target(p);
  const h = $$handler(p);
  const f = h.deleteProperty;
  if (f === undefined || f === null) return delete t[name];
  if (!$$trap(f, h, t, name)) throw new TypeError("'deleteProperty' on proxy: trap returned falsish for property '" + String(name) + "'");
  return true;
}
