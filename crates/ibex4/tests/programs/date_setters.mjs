class X extends Date { } class Y extends Date { #p = 1; z = 2 }
console.log(new X(0), new X(NaN), new Y(0), [new X(0)], { a: { b: { c: { d: new X(0), e: new Y(0), f: new Date(0) } } } });
console.log(Date, X, Date.prototype, X.prototype, [Date], Object.prototype.toString.call(Date.prototype), Object.prototype.toString.call(new X(0)));
class T extends Date { get [Symbol.toStringTag]() { return 'Tag' } } console.log(new T(0), Object.prototype.toString.call(new T(0)), String(new T(0)));
console.log(new Date(0) == new Date(0), new Date(0) <= new Date(0), new Date(5) - new Date(2), new Date(0) + new Date(0) === String(new Date(0)) + String(new Date(0)), 1 + new Date(NaN), new Date(NaN) == 'Invalid Date', new Date(7) == 7, new Date(7) * 2, -new Date(3), [new Date(2), new Date(1)].sort((a, b) => a - b)[0].getTime(), Math.max(new Date(3), new Date(9)), isNaN(new Date('')), Number(new Date(4)), new Date(4) | 0);
const o = {}; o[new Date(NaN)] = 1; console.log(o, new Map([[new Date(1), 2]]), new Set([new Date(2)]));
console.log(new Date(2020, 2, 8, 2, 30).toISOString(), new Date(2020, 10, 1, 1, 30).toISOString(), new Date(2020, 10, 1, 1, 30).toString(), new Date(2020, 2, 8, 1, 59, 59, 999).toISOString(), new Date(2020, 2, 8, 3).toISOString());
const d = new Date(2024, 0, 31, 10, 20, 30, 40);
const log = (...a) => console.log(...a, d.getTime(), d.toISOString !== undefined && !isNaN(d) ? d.toISOString() : 'NaN');
log(d.setMonth(1)); log(d.setMonth(5, 30)); log(d.setDate(0)); log(d.setDate(31.9)); log(d.setHours(25)); log(d.setHours(1, 2)); log(d.setHours(1, 2, 3, 4)); log(d.setHours(1, 2, 3, 4, 5)); log(d.setMinutes(70)); log(d.setMinutes(1, 2, 3)); log(d.setSeconds(-1)); log(d.setSeconds(1, 1000)); log(d.setMilliseconds(12345)); log(d.setFullYear(2020)); log(d.setFullYear(2020, 1, 29)); log(d.setFullYear(2021)); log(d.setYear(99)); log(d.setYear(2005)); log(d.getYear());
log(d.setUTCMonth(1)); log(d.setUTCMonth(5, 30)); log(d.setUTCDate(0)); log(d.setUTCHours(25)); log(d.setUTCHours(1, 2, 3, 4)); log(d.setUTCMinutes(1, 2, 3)); log(d.setUTCSeconds(1, 1000)); log(d.setUTCMilliseconds(12345)); log(d.setUTCFullYear(2020, 1, 29));
log(d.setMonth('3')); log(d.setMonth(1, undefined)); log(d.setMonth(1)); log(d.setHours(3)); log(d.setFullYear(2020)); log(d.setTime(1e12)); log(d.setHours()); log(d.setTime(5)); log(d.setMonth(1e9)); log(d.setTime('7')); log(d.setTime(8.64e15)); log(d.setUTCMilliseconds(1)); log(d.setUTCFullYear(1970)); log(d.setMinutes({ valueOf() { return 5 } })); log(d.setYear(NaN)); log(d.setYear(50));
console.log(d.getFullYear(), d.getMonth(), d.getDate(), d.getDay(), d.getHours(), d.getMinutes(), d.getSeconds(), d.getMilliseconds(), d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate(), d.getUTCDay(), d.getUTCHours(), d.getUTCMinutes(), d.getUTCSeconds(), d.getUTCMilliseconds());
console.log(Object.is(new Date(-0).getTime(), 0), Object.is(new Date(-0.5).getTime(), 0), new Date(1e8 * 864e5).getTime(), new Date(-1e8 * 864e5 - 1).getTime());
console.log(Date.now() - new Date() < 1000, Date.now() >= 1.7e12, typeof Date.now(), Number.isInteger(new Date().getTime()));
try { Date.prototype.getHours.call(3) } catch (e) { console.log(e.message) } try { new Date(0).foo() } catch (e) { console.log(e.message) }
{
const names = ['setHours', 'setMinutes', 'setSeconds', 'setMilliseconds', 'setMonth', 'setDate', 'setFullYear', 'setUTCHours', 'setUTCMinutes', 'setUTCSeconds', 'setUTCMilliseconds', 'setUTCMonth', 'setUTCDate', 'setUTCFullYear', 'setYear', 'setTime'];
for (const start of [NaN, 0]) for (const n of names) {
  const log = [], d = new Date(start), v = (k) => ({ valueOf() { log.push(k); if (k === 1) d.setTime(1e12 + 5); return 3 } });
  const x = d[n](v(0), v(1), v(2), v(3), v(4)); console.log(n, log.join(), x, d.getTime());
}
for (const n of ['setHours', 'setMonth', 'setFullYear', 'setSeconds']) { const d = new Date(NaN); const x = d[n]({ valueOf() { d.setTime(1e12); return 3 } }); console.log(n, x, d.getTime()) }
}
