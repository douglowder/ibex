// Promises, async functions, the order in which jobs run, and timers.

let out = [];
function note(x) {
  out.push(String(x));
}
function flush(name) {
  console.log(name + ': ' + out.join(' '));
  out = [];
}
// On a busy machine, timers only a millisecond apart don't always go off in order, not even in Node.
const later = (ms, x) => new Promise((resolve) => setTimeout(() => resolve(x), ms * 20));
const fails = (ms, m) => new Promise((_, reject) => setTimeout(() => reject(new Error(m)), ms * 20));

// ----- what comes first -----
async function steps(name, n) {
  note(name + 0);
  for (let i = 1; i <= n; i++) {
    await null;
    note(name + i);
  }
  return name;
}
const first = steps('a', 3);
const second = steps('b', 2);
note('main');
queueMicrotask(() => note('micro'));
Promise.resolve('r').then(note);
note(await second);
note(await first);
flush('order');

// Returning a promise takes longer than returning what it has.
async function direct() {
  return 1;
}
async function wrapped() {
  return Promise.resolve(2);
}
async function waited() {
  return await Promise.resolve(3);
}
const race1 = [wrapped().then(note), waited().then(note), direct().then(note)];
Promise.resolve().then(() => note('x')).then(() => note('y')).then(() => note('z')).then(() => note('w'));
await Promise.all(race1);
flush('ticks');

const shared = later(1, 'shared');
for (let i = 0; i < 5; i++) shared.then((x) => note(x + i));
(async () => note('f' + (await shared)))();
shared.then(() => note('last'));
await shared;
note('top');
await null;
flush('waiters');

// ----- values of every kind, and what is kept across a wait -----
async function same(x) {
  await null;
  return x;
}
const box = { n: 1, name: 'box' };
note(await same(5));
note(await same(-0.5));
note(await same('text'));
note(await same(undefined));
note(await same(null));
note(await same(true));
note((await same(box)) === box);
note((await same([1, 2, 3])).length);
note(await 7);
note(await box.name);
flush('values');

async function mixed(i) {
  if (i % 4 === 0) return i;
  if (i % 4 === 1) return 's' + i;
  if (i % 4 === 2) return i / 8;
  return i % 8 === 3 ? undefined : { i };
}
for (let i = 0; i < 9; i++) {
  const x = await mixed(i);
  note(typeof x === 'object' ? x.i : x);
}
flush('mixed');

async function many(a, b, c, text, list, flag) {
  const d = a * 1.5;
  const e = b + '!';
  let sum = 0;
  for (const x of list) sum += x + (await same(x)) * (await same(2));
  const o = { a, d, e };
  const f = await same(o);
  f.a++;
  if (flag) text += await same('?');
  return [a, b, c, d, e, sum, o.a, text, list.length, flag].join('/');
}
note(await many(1, 'b', null, 't', [1, 2, 3], true));
note(await many(2.5, 'c', undefined, '', [], false));
flush('kept');

// The parts of an expression that come first are worked out first.
const seen = [];
function mark(x) {
  seen.push(x);
  return x;
}
const cells = [10, 20, 30];
let k = 0;
cells[k++] += await same(mark(1));
cells[k++] = mark(2) + (await same(mark(3))) + mark(4);
note(cells.join());
note(`${mark('a')}${await same(mark('b'))}${mark('c')}`);
note(Math.max(mark(5), await same(mark(9)), mark(7)));
note((await same(false)) || (await same(mark('or'))));
note((await same(0)) && mark('never'));
note((await same(null)) ?? 'other');
note((await same(true)) ? await same('yes') : await same(mark('no')));
const { p: { q: [, inner] }, ...others } = await same({ p: { q: [1, 2] }, r: 3, s: 4 });
note(inner + others.r + others.s);
note(seen.join());
flush('expressions');

// ----- errors -----
async function bad(m) {
  await null;
  throw new Error(m);
}
async function worse(m) {
  throw m;
}
async function handled(how) {
  const log = [];
  try {
    log.push('try');
    if (how === 1) await bad('one');
    if (how === 2) await worse('two');
    if (how === 3) return 'returned ' + log.join();
    log.push(await same('body'));
  } catch (e) {
    log.push('catch', typeof e === 'string' ? e : e.message);
    await null;
    log.push('after');
    if (how === 2) return log.join();
  } finally {
    log.push('finally');
    await null;
    note(log.length);
  }
  return log.join();
}
for (let i = 0; i < 4; i++) note(await handled(i));
flush('try');

async function overrides(how) {
  try {
    if (how) throw new Error('lost');
    return 'lost too';
  } finally {
    await null;
    if (how < 2) return 'finally wins';
  }
}
note(await overrides(0));
note(await overrides(1));
try {
  await overrides(2);
} catch (e) {
  note(e.message);
}
flush('finally');

async function retry(times) {
  let tries = 0;
  outer: while (true) {
    for (let i = 0; ; i++) {
      try {
        tries++;
        if (tries < times) await bad('again ' + tries);
        if (i > 1) continue outer;
        break outer;
      } catch (e) {
        note(e.message);
        if (tries % 2) continue;
        continue outer;
      }
    }
  }
  return tries;
}
note(await retry(6));
flush('retry');

async function deep(n) {
  if (n === 0) return bad('bottom');
  try {
    return await deep(n - 1);
  } catch (e) {
    e.message += n;
    throw e;
  }
}
await deep(5).catch((e) => note(e.message));
async function defaults(a, b = a.missing.more) {
  return b;
}
const failing = defaults({});
note(failing instanceof Promise);
await failing.catch((e) => note(e instanceof TypeError));
note(await defaults(1, 2));
try {
  await Promise.reject('plain');
} catch (e) {
  note(e);
}
flush('errors');

// ----- then, catch and finally -----
const chained = Promise.resolve(1)
  .then((x) => x + 1)
  .then((x) => same(x * 10))
  .then((x) => {
    if (x === 20) throw new Error('at ' + x);
    return x;
  })
  .then(() => note('skipped'))
  .catch((e) => e.message)
  .finally(() => note('cleanup'))
  .then((x) => note(x));
await chained;
note(await Promise.resolve('kept').then(undefined, () => 0));
note(await Promise.reject(4).then((x) => x + 'no', (x) => x * 2));
note(await Promise.resolve(6).catch(() => 0));
note(await Promise.resolve(6).finally(() => 7));
await Promise.reject('first').finally(() => note('f')).catch(note);
await Promise.resolve(6).finally(() => { throw 'from finally'; }).catch(note);
const base = Promise.resolve('p');
note(Promise.resolve(base) === base);
note(base.then((x) => x) === base);
flush('then');

// ----- making promises -----
note(await new Promise((resolve, reject) => {
  resolve('once');
  resolve('twice');
  reject(new Error('never'));
  throw new Error('too late');
}));
await new Promise((resolve) => {
  throw new Error('early');
}).catch((e) => note(e.message));
note(await new Promise((resolve) => resolve(new Promise((resolve) => resolve(later(1, 'nested'))))));
const own = Promise.withResolvers();
setTimeout(own.resolve, 1, 'outside');
note(await own.promise);
let self;
const loop = new Promise((resolve) => {
  self = resolve;
});
self(loop);
await loop.catch((e) => note(e instanceof TypeError));
flush('new');

// ----- several at once -----
note((await Promise.all([1, 'two', later(2, 3), same(4)])).join());
note((await Promise.all([])).length);
note((await Promise.all(new Set([later(3, 'c'), later(1, 'a')]))).join());
note(await Promise.all([later(3, 'slow'), fails(1, 'quick'), fails(2, 'ignored')]).catch((e) => e.message));
note(await Promise.race([later(5, 'slow'), later(1, 'fast'), fails(3, 'lost')]));
const settled = await Promise.allSettled([1, bad('b'), worse('w'), later(1, 'x')]);
note(settled.map((s) => s.status + ':' + (s.status === 'fulfilled' ? s.value : s.reason.message ?? s.reason)).join());
const doubled = await Promise.all([1, 2, 3].map(async (x, i) => {
  await later(3 - i);
  note(x);
  return x * 2;
}));
note(doubled.join());
flush('several');

// ----- objects, closures and generators -----
class Account {
  constructor(name) {
    this.name = name;
    this.total = 0;
    this.log = [];
  }
  async add(n) {
    const before = this.total;
    await null;
    this.total = before + n;
    this.log.push(n);
    return this;
  }
  async twice(n) {
    const self = await this.add(n);
    return (await self.add(n)).total;
  }
  static async open(name) {
    await null;
    return new Account(name);
  }
}
class Shared extends Account {
  async add(n) {
    await super.add(n * 100);
    return this;
  }
}
const account = await Account.open('ann');
note(await account.twice(5));
note(await new Shared('bob').twice(2));
await Promise.all([account.add(1), account.add(2)]);
note(account.total + account.name + account.log);
let counter = 0;
const count = async () => {
  const mine = ++counter;
  await null;
  return () => mine * 100 + counter;
};
const made = await Promise.all([count(), count(), count()]);
note(made.map((f) => f()).join());
function* numbers(n) {
  for (let i = 0; i < n; i++) yield i;
}
async function walk(n) {
  let s = '';
  const names = new Map([['x', 1], ['y', 2]]);
  for (const i of numbers(n)) {
    for (const [name, v] of names) {
      if (i === 1) continue;
      if (i === 3) return s;
      s += name + (await same(v * i));
    }
  }
  return s + '.';
}
note(await walk(3));
note(await walk(9));
flush('objects');

async function fib(n) {
  return n < 2 ? n : (await fib(n - 1)) + (await fib(n - 2));
}
note(await fib(12));
async function sumTo(n) {
  let s = 0;
  for (let i = 0; i < n; i++) s += await direct();
  return s;
}
note(await sumTo(1000));
const crowd = [];
for (let i = 0; i < 2000; i++) crowd.push((async () => {
  const mine = [i, 'c' + i];
  await later(i % 3);
  await null;
  return mine[0] + mine[1].length;
})());
note((await Promise.all(crowd)).reduce((a, b) => a + b, 0));
flush('many');

// ----- what waits must survive collections, however old or new it is -----
const gates = [];
const answers = [];
for (let i = 0; i < 500; i++) {
  const g = Promise.withResolvers();
  gates.push(g);
  if (i % 2) g.promise.then((x) => answers.push(x.v.length + i));
}
const after = async (g, i) => {
  await g.promise;
  return { v: 'later ' + i };
};
const tasks = gates.map(after);
const recent = [];
const churn = () => {
  for (let i = 0; i < 4000; i++) recent[i & 63] = { v: 'garbage ' + i };
};
churn();
gates.forEach((g, i) => g.resolve({ v: 'answer ' + i }));
churn();
for (const g of gates) answers.push((await g.promise).v);
churn();
for (const t of tasks) answers.push((await t).v);
note(answers.length + ' ' + answers.join('').length + ' ' + answers.slice(248, 252) + ' ' + answers.slice(748, 752) + ' ' + answers.at(-1));
flush('survivors');

// A job queued between two awaits runs before the second goes on.
async function between() {
  const { promise, resolve } = Promise.withResolvers();
  promise.then((x) => note('queued ' + x));
  await null;
  const [a, b] = [Promise.resolve('a'), Promise.resolve('b')];
  note(await a);
  resolve('first');
  note(await b);
}
await between();
flush('between');

// ----- timers -----
setTimeout(() => note('t3'), 5);
setTimeout(() => {
  note('t1');
  queueMicrotask(() => note('m1'));
  Promise.resolve().then(() => note('m2'));
}, 1);
setTimeout(() => note('t2'), 1);
const cancelled = setTimeout(() => note('cancelled'), 2);
clearTimeout(cancelled);
clearTimeout(undefined);
await later(6);
flush('timers');
let ticks = 0;
await new Promise((resolve) => {
  const id = setInterval((name) => {
    note(name + ++ticks);
    if (ticks === 3) {
      clearInterval(id);
      resolve();
    }
  }, 1, 'i');
});
await later(3);
flush('interval');

// ----- how promises look -----
console.log(Promise.resolve(5), Promise.resolve('text'), new Promise(() => {}));
console.log(Promise.resolve({ a: 1, b: [1, 2] }), [Promise.resolve()]);
const lost = Promise.reject(3);
console.log(lost, String(lost), typeof lost, JSON.stringify({ lost }));
lost.catch(() => {});

// ----- the program's own code -----
function reads() {
  return afterwards;
}
try {
  reads();
} catch (e) {
  console.log(e.name, e.message);
}
await null;
const afterwards = 'set';
console.log(reads());
const fns = [];
for (let i = 0; i < 3; i++) {
  await later(0);
  fns.push(() => i);
  if (i === 1) continue;
  try {
    if (i === 2) await bad('at the top');
  } catch ({ message }) {
    console.log(message, i);
  } finally {
    await null;
    console.log('finally', i);
  }
}
console.log(fns.map((f) => f()).join());
const twins = [];
for (let i = 0; i < 2; i++) {
  await null;
  twins.push(() => 1);
}
for (let i = 0; i < 2; i++) twins.push(() => 1);
console.log(twins[0] === twins[1], twins[2] === twins[3], twins[0] === twins[0]);
class Late {
  value() {
    return 'late';
  }
}
console.log(new Late().value(), await new Late().value());
setTimeout(async () => {
  await null;
  console.log('the end');
}, 1);
new Promise((resolve) => resolve(1)).then(() => console.log('before that'));
// What a function sets going between two waits comes before what follows the second.
{
  let go;
  const p = new Promise((yes) => { go = yes; });
  p.then(() => console.log("told"));
  const f = async () => { await 1; go(5); await 2; console.log("went on"); };
  await f();
}
