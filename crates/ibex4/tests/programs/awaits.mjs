// Functions whose promise is awaited at once may go on where they would have to stop. Nobody may be able to tell:
// everything has to happen in the order that it would if each `await` went through the queue.
const log = [];
const say = (x) => { log.push(x); return x; };
const show = (title) => { console.log(title + ':', log.join(' ')); log.length = 0; };
const tick = (name, n) => { let p = Promise.resolve(); for (let i = 1; i <= n; i++) p = p.then(() => say(name + i)); return p; };

async function one(name) { say(name + '('); await null; say(name + ')'); return name; }
async function two(name) { say(name + '['); const x = await one(name + 1); const y = await one(name + 2); say(name + ']'); return x + y; }
async function plain(name) { say(name + '!'); return name; }

// Nothing else to do, then with others in the queue before, between and after.
say(await two('a')); show('alone');
tick('t', 6); say(await two('b')); show('queue before');
async function between(name) { say(name + '{'); tick(name, 5); const x = await one('x'); tick(name + name, 3); await two('y'); say(name + '}'); return x; }
say(await between('c')); await tick('z', 3); show('queue between');

// The caller does something else before it waits, or doesn't wait at all.
async function late() { const p = one('p'); say('mine'); const q = one('q'); say('also mine'); return (await p) + (await q); }
say(await late()); show('later');
async function never() { one('n'); say('gone'); two('m'); return 'left'; }
say(await never()); await tick('w', 9); show('not awaited');
async function argument() { return await plain(await one('i') + say('j')); }
say(await argument()); show('argument');
const pairs = await Promise.all([two('u'), one('v'), plain('w')]); say(pairs.join()); show('together');

// What's called is only sometimes async, or one of several, or found when it's called.
const works = [one, two, plain, (n) => { one(n + 'k'); say(n + 'then'); return n; }, async (n, m = one(n + 'd')) => { say(n + 'body'); await null; say(n + 'end'); return n; }];
async function each() { let s = ''; for (let i = 0; i < works.length; i++) { s += await works[i]('f' + i); say('/'); } return s; }
say(await each()); await tick('w', 4); show('several');
function sync(name) { one(name); say(name + 'after'); return 5; }
async function throughSync() { say(await sync('s')); say('done'); }
await throughSync(); await tick('w', 3); show('through a plain function');
class Box { constructor() { this.name = 'box'; } get run() { one('get'); say('got'); return one; } async go(n) { say('go'); await null; return this.name + n; } }
const box = new Box();
async function members() { say(await box.run('r')); say(await box.go(1)); }
await members(); await tick('w', 3); show('members');
class A { constructor(n) { this.n = n; } async first() { await null; say('first'); return this.n; } async both() { return (await this.first()) + (await this.second()); } async second() { say('A2'); return 1; } }
class B extends A { async second() { await null; say('B2'); return (await super.second()) + 10; } }
async function classes() { say(await new A(1).both()); say(await new B(2).both()); }
tick('t', 3); await classes(); await tick('w', 5); show('classes');

// Errors on the way, and `finally`.
async function fails(name, when) { say(name + '<'); if (when === 0) throw new Error(name + 0); await null; if (when === 1) throw new Error(name + 1); say(name + '>'); return name; }
async function tries(name, when) { try { return await fails(name, when); } catch (e) { say('caught ' + e.message); await one(name + 'c'); return 'E'; } finally { say(name + 'finally'); await null; say(name + 'over'); } }
for (const when of [0, 1, 2]) say(await tries('e' + when, when)); show('errors');
tick('t', 12); for (const when of [0, 1, 2]) say(await tries('g' + when, when)); await tick('w', 3); show('errors with others');

// Two that take turns, each waiting for functions that wait.
async function worker(name, n) { for (let i = 0; i < n; i++) { say(name + i); await one(name + i); } return name; }
say((await Promise.all([worker('A', 3), worker('B', 2)])).join()); show('turns');

// Real waiting inside.
const later = (ms, x) => new Promise((go) => setTimeout(() => { say('timer' + x); go(x); }, ms));
async function sleepy(name) { say(name); const x = await later(5, name); say(name + 'woke'); await one(name); return x; }
async function outer() { const a = await sleepy('S'); say('-'); const b = await sleepy('T'); return a + b; }
setTimeout(() => say('other'), 1); say(await outer()); show('timers');

// Deep: each level waits first, so none of them may stay on the stack for good.
async function down(n) { await null; return n === 0 ? 0 : 1 + (await down(n - 1)); }
async function straight(n) { return n === 0 ? 0 : 1 + (await straight(n - 1)); }
async function loop(n) { let s = 0; for (let i = 0; i < n; i++) { s += await down(3); await one2(); } return s; }
async function one2() { await null; }
say(await down(7000)); say(await straight(2000)); say(await loop(1000)); show('deep');
async function mutual(n) { say(n); if (n > 0) { await null; await other(n - 1); } say('-' + n); }
async function other(n) { say('o' + n); await mutual(n); await null; say('p' + n); }
tick('t', 4); await mutual(3); await tick('w', 3); show('mutual');

// Out of stack, caught by someone who then calls an async function without waiting.
let depth = 0;
function dig() { depth++; return dig() + 1; }
async function tooDeep() { await null; try { dig(); } catch (e) { say(e instanceof RangeError); one('after'); say('first'); } return depth > 1000; }
say(await tooDeep()); await tick('w', 2); show('stack');
function digging(n) { try { return digging(n + 1); } catch { return quick(n); } }
async function quick() { say('q1'); await null; say('q2'); }
async function edge() { await digging(0); say('edge'); }
await edge(); await tick('w', 3); console.log(log.length > 3, log.slice(-6).join(' ')); log.length = 0;
one('last'); say('end of program'); await null; await null; show('end');
