// Generators: what they keep, how they are resumed, stopped and passed on, and who can hold them.
let log = '';
const note = (x) => {
  log += x + ' ';
  return x;
};
const flush = (name) => {
  console.log(name + ':', log);
  log = '';
};

// ----- values kept across a yield -----
function* numbers(n) {
  let int = 1;
  let real = 0.5;
  let text = 'a';
  let flag = false;
  let list = [];
  let nothing;
  for (let i = 0; i < n; i++) {
    yield i;
    int = int * 3 + 1;
    real = real * 1.5 + i;
    text += int;
    flag = !flag;
    list.push(real);
    if (i > 1) nothing = { i, text };
  }
  return [int, real, text, flag, list.length, nothing === undefined ? 'none' : nothing.text];
}
const all = numbers(4);
for (let r = all.next(); ; r = all.next()) {
  if (r.done) {
    console.log(r.value);
    break;
  }
  note(r.value);
}
flush('numbers');

// More values than there are registers, and some that never change.
function* many(a, b, c, d) {
  const k = 'constant';
  let v1 = a + 1, v2 = b + 2, v3 = c + 3, v4 = d + 4, v5 = a * 0.5, v6 = b * 0.25, v7 = `${c}`, v8 = [d];
  let w1 = v1 * 2, w2 = v2 * 2, w3 = v3 * 2, w4 = v4 * 2, w5 = v5 * 2, w6 = v6 * 2, w7 = v7 + v7, w8 = [...v8, 1];
  let x1 = w1 ^ 1, x2 = w2 ^ 2, x3 = w3 ^ 3, x4 = w4 ^ 4, x5 = w5 / 3, x6 = w6 / 3, x7 = w7 + 'x', x8 = [...w8, 2];
  yield k;
  v1++;
  yield v1 + v2 + v3 + v4 + v5 + v6 + v7 + v8.length;
  w1--;
  yield w1 + w2 + w3 + w4 + w5 + w6 + w7 + w8.length;
  x1 += v1;
  yield x1 + x2 + x3 + x4 + x5 + x6 + x7 + x8.length + k;
}
for (const x of many(1, 2, 3, 4)) note(x);
flush('many');

// ----- sending, throwing and returning -----
function* echo(first) {
  let got = yield first;
  let n = 0;
  while (got !== 'stop') {
    got = yield `${n++}:${got}`;
  }
  return n;
}
const e = echo('hello');
console.log(e.next('ignored'), e.next('a'), e.next(12), e.next('stop'), e.next('after'));

function* careful() {
  for (let i = 0; ; i++) {
    try {
      note('try' + i);
      const x = yield i;
      note('got ' + x);
    } catch (err) {
      note('caught ' + err.message);
      if (err.message === 'last') return 'gave up';
    } finally {
      note('finally' + i);
    }
  }
}
const c = careful();
console.log(c.next(), c.next('A'), c.throw(new Error('one')), c.next('B'), c.throw(new Error('last')), c.next());
flush('careful');
const c2 = careful();
c2.next();
console.log(c2.return('bye'), c2.next(), c2.return('again'));
flush('returned');

// Before the first `next`, nothing in the body has run.
const c3 = careful();
console.log(c3.return(7), c3.next());
const c4 = careful();
try {
  c4.throw(new Error('early'));
} catch (err) {
  console.log(err.message, c4.next());
}
flush('never started');

// A `finally` can go on giving values, or replace what is returned.
function* stubborn() {
  try {
    yield 1;
    yield 2;
  } finally {
    yield 'cleaning';
    note('clean');
  }
}
const s1 = stubborn();
console.log(s1.next(), s1.return('x'), s1.next(), s1.next());
function* replaces() {
  try {
    yield 1;
  } finally {
    return 'mine';
  }
}
const s2 = replaces();
console.log(s2.next(), s2.return('yours'));
const s3 = replaces();
console.log(s3.next(), s3.throw(new Error('lost')));
flush('finally');

// Nested regions, with values that change in between.
function* nested(n) {
  let at = 0;
  let trail = '';
  try {
    at = 1;
    for (let i = 0; i < n; i++) {
      try {
        at++;
        trail += at;
        yield at;
        at++;
        if (i === 1) throw new Error('inner' + at);
        yield -at;
      } catch (err) {
        trail += '!' + err.message + at;
        yield trail;
        at += 10;
      } finally {
        trail += '.';
        at += 100;
      }
    }
    throw new Error('outer');
  } catch (err) {
    yield err.message + ' ' + trail + at;
  } finally {
    note('end' + at);
  }
  return trail;
}
for (const x of nested(3)) note(x);
flush('nested');

// ----- leaving a loop early closes the generator -----
function* guarded(name, n) {
  try {
    for (let i = 0; i < n; i++) yield name + i;
  } finally {
    note('close ' + name);
  }
}
for (const x of guarded('a', 5)) {
  note(x);
  if (x === 'a1') break;
}
const search = (want) => {
  for (const x of guarded('b', 5)) if (x === want) return x + '!';
  return 'none';
};
note(search('b2'));
note(search('zz'));
try {
  for (const x of guarded('c', 5)) {
    note(x);
    if (x === 'c1') throw new Error('body');
  }
} catch (err) {
  note(err.message);
}
outer: for (const x of guarded('d', 3)) {
  for (const y of guarded('e', 3)) {
    note(x + y);
    if (y === 'e1' && x === 'd0') continue outer;
    if (y === 'e0' && x === 'd1') break outer;
  }
}
flush('closing');

// What closing throws replaces a `break`, but not an exception.
function* nasty() {
  try {
    yield 1;
    yield 2;
  } finally {
    throw new Error('from finally');
  }
}
try {
  for (const x of nasty()) break;
} catch (err) {
  note(err.message);
}
try {
  for (const x of nasty()) throw new Error('from body');
} catch (err) {
  note(err.message);
}
flush('nasty');

// ----- patterns, spreads and built-ins -----
const [p, q] = guarded('f', 9);
const [r0, ...rest] = guarded('g', 4);
const [only, , third = 'default'] = guarded('h', 1);
note([p, q, r0, rest.join('+'), only, third].join());
let a1, b1;
[a1, b1] = guarded('j', 9);
note(a1 + b1);
[a1, ...b1] = guarded('k', 3);
note(a1 + b1.join('+'));
note([...guarded('i', 3), 'x', ...numbers(2)].join());
note(Math.max(...numbers(5)));
note(Array.from(numbers(3)).length);
note(Array.from(numbers(3), (x, i) => x * 10 + i).join());
note(new Set(numbers(4)).size);
function* entries() {
  yield ['k1', 1];
  yield ['k2', 2];
  yield ['k1', 3];
}
const table = new Map(entries());
note(table.get('k1') + table.get('k2') + table.size);
note(Object.keys(Object.fromEntries(entries())).join());
flush('spreads');

// ----- yield* -----
function* inner(n) {
  try {
    for (let i = 0; i < n; i++) note('sent ' + (yield 'in' + i));
    return 'result';
  } catch (err) {
    note('inner caught ' + err.message);
    yield 'after';
    return 'recovered';
  } finally {
    note('inner end');
  }
}
function* outerOf(n) {
  const x = yield* inner(n);
  note('x=' + x);
  yield* [1, 2];
  yield* 'hé';
  yield* new Set([3]);
  yield* new Map([[4, 5]]);
  const y = yield* [];
  return x + y;
}
note([...outerOf(2)].map((x) => (Array.isArray(x) ? x.join('/') : x)).join());
const o1 = outerOf(3);
o1.next();
console.log(o1.next('A'), o1.throw(new Error('T')), o1.next(), o1.return('R'), o1.next());
const o2 = outerOf(3);
o2.next();
console.log(o2.return('R'));
flush('yield*');
function* overArray() {
  yield* [1, 2, 3];
}
const oa = overArray();
oa.next();
try {
  oa.throw(new Error('x'));
} catch (err) {
  console.log(err.name, oa.next());
}
const ob = overArray();
ob.next();
console.log(ob.return('early'), ob.next());

// Recursion.
function* walk(t) {
  if (t === null) return 0;
  const l = yield* walk(t.left);
  yield t.key;
  const r = yield* walk(t.right);
  return l + r + 1;
}
const insert = (t, key) => {
  if (t === null) return { key, left: null, right: null };
  if (key < t.key) t.left = insert(t.left, key);
  else t.right = insert(t.right, key);
  return t;
};
let tree = null;
for (const k of [5, 2, 8, 1, 9, 3, 7, 4, 6]) tree = insert(tree, k);
for (const k of walk(tree)) note(k);
flush('tree');

// Values that are different on each way to a handler.
function* detour(n) {
  let how = 'none';
  let count = 0;
  while (count < n) {
    let step = count * 2;
    try {
      how = yield step;
      step += 1;
      if (how === 'throw') throw new Error('t' + step);
      how = yield step + 0.5;
      step += 10;
      if (how === 'throw') throw new Error('u' + step);
    } catch (err) {
      note(how + '/' + step + '/' + count + '/' + err.message);
    }
    count++;
  }
  return how + count;
}
const dt = detour(4);
dt.next();
for (const x of ['a', 'throw', 'throw', 'b', 'c', 'throw', 'd', 'e']) {
  const r = dt.next(x);
  note(r.value + (r.done ? '.' : ''));
}
flush('detour');

// What an old generator keeps must survive, however new it is.
function* hold() {
  let x = { v: 'none' };
  let list = ['empty'];
  while (true) {
    const n = yield x.v;
    if (!list[0].endsWith(x.v.slice(5))) note(list[0] + ' and ' + x.v);
    x = { v: 'item ' + n };
    list = ['list ' + n];
  }
}
const holders = [];
for (let i = 0; i < 500; i++) {
  holders.push(hold());
  holders[i].next();
}
let held = 0;
for (let i = 0; i < 30000; i++) held += holders[(i * 7) % 500].next(i).value.length;
note(held);
flush('old');

// The same where the generator becomes part of the loop that uses it.
function risky(n, when) {
  if (n > 50) return risky(n - 1, when);
  if (n === when) throw new Error('r' + n);
  return n;
}
function* tries(n) {
  let kept = 0.5;
  for (let i = 0; i < n; i++) {
    let at = i;
    let more = i * 0.25;
    try {
      yield at;
      at += 100;
      more += risky(i, 1);
      kept += at;
      yield at;
      at += 1000;
      more += risky(i, 2) + kept;
      yield more;
      at = -at;
      risky(i, 3);
    } catch (e) {
      note(e.message + '/' + at + '/' + more + '/' + kept);
    }
  }
}
for (const x of tries(5)) note(x);
flush('ways in');

// ----- one that is found running -----
let self;
function* loops() {
  yield 1;
  try {
    self.next();
  } catch (err) {
    yield err.name + ': ' + err.message;
  }
  yield 3;
}
self = loops();
console.log(self.next(), self.next(), self.next(), self.next());
// An exception ends it.
function* throws() {
  yield 1;
  throw new Error('done for');
}
const t1 = throws();
t1.next();
try {
  t1.next();
} catch (err) {
  console.log(err.message, t1.next());
}
// Also when it's one that has to know whether it is running.
function* failing(n) {
  yield n;
  if (n > 0) yield* failing(n - 1);
  throw new Error('end ' + n);
}
const t2 = failing(1);
t2.next();
t2.next();
for (let i = 0; i < 3; i++) {
  try {
    console.log(t2.next());
  } catch (err) {
    console.log(err.message);
  }
}

// ----- parameters, `this`, closures -----
let calls = 0;
function* defaults(a = note('a' + ++calls), { b, c: [d] = [note('d')] } = {}, ...more) {
  note('body');
  yield a;
  yield b;
  yield d;
  yield more.length;
}
const d1 = defaults();
flush('before the body');
for (const x of d1) note(x);
for (const x of defaults(1, { b: 2, c: [3] }, 4, 5)) note(x);
flush('defaults');
class Bag {
  constructor(...items) {
    this.items = items;
  }
  *each() {
    for (let i = 0; i < this.items.length; i++) yield this.items[i];
  }
  *pairs(other) {
    for (const a of this.each()) for (const b of other.each()) yield [a, b];
  }
  static *count(n) {
    while (n > 0) yield n--;
  }
}
for (const [a, b] of new Bag(1, 2).pairs(new Bag('x', 'y'))) note(a + b);
for (const x of Bag.count(3)) note(x);
flush('methods');
function* makers(n) {
  let shared = 0;
  for (let i = 0; i < n; i++) {
    yield () => ++shared * 10 + i;
    shared += 100;
  }
}
const fs = [...makers(3)];
note(fs.map((f) => f()).join());
note(fs.map((f) => f()).join());
const captured = (k) => {
  let total = k;
  const g = function* () {
    while (total < 20) {
      total += yield total;
    }
  };
  const it = g();
  it.next();
  it.next(5);
  total += 1;
  it.next(2);
  return total;
};
note(captured(3));
flush('closures');

// ----- several kinds of iterable in one place -----
const sum = (xs) => {
  let s = 0;
  for (const x of xs) s += x;
  return s;
};
note(sum([1, 2, 3]) + sum(new Set([4, 5])) + sum(numbers(4)) + sum(Bag.count(3)));
const firstOf = (xs) => {
  for (const x of xs) return x;
};
note(firstOf('text') + firstOf([1]) + firstOf(guarded('z', 2)) + firstOf(guarded('y', 1)));
const pick = (k) => (k === 0 ? numbers(2) : k === 1 ? Bag.count(2) : echo(9));
for (let k = 0; k < 3; k++) {
  const g = pick(k);
  note(g.next().value + '/' + g.next(1).value);
}
function* mixed(xs) {
  yield* xs;
}
note([...mixed([1]), ...mixed(new Set([2])), ...mixed(numbers(3))].join());
flush('mixed');

// ----- as values -----
const shown = numbers(1);
console.log(shown, [shown], String(shown), JSON.stringify({ shown }), typeof shown, Object.keys(shown).length);
const queue = [numbers(3), numbers(2), numbers(4)];
while (queue.length > 0) {
  const g = queue.shift();
  const { value, done } = g.next();
  if (!done) {
    note(value);
    queue.push(g);
  }
}
flush('queue');

// ----- loops that never end, and plenty of garbage -----
function* naturals() {
  let n = 0;
  while (true) yield n++;
}
function* take(xs, n) {
  if (n <= 0) return;
  for (const x of xs) {
    yield x;
    if (--n === 0) return;
  }
}
function* map(xs, f) {
  for (const x of xs) yield f(x);
}
function* filter(xs, f) {
  for (const x of xs) if (f(x)) yield x;
}
let total = 0;
for (const x of take(map(filter(naturals(), (n) => n % 3 === 0), (n) => ({ n, half: n / 2 })), 2000)) total += x.n + x.half;
console.log(total);
function* primes() {
  const found = [];
  for (const n of naturals()) {
    if (n < 2) continue;
    let ok = true;
    for (const p of found) {
      if (p * p > n) break;
      if (n % p === 0) {
        ok = false;
        break;
      }
    }
    if (ok) {
      found.push(n);
      yield n;
    }
  }
}
console.log([...take(primes(), 25)].join());
