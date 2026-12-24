// Totals that start at -0 stay -0 while nothing is added, whether a loop runs or not.
const sum = (list) => { let s = -0; for (const x of list) s += x; return s; };
function from(a, k) { let s = -0; for (let i = k; i < a.length; i++) s += a[i]; return s; }
function less(a, k) { let s = -0; for (let i = k; i < a.length; i++) s -= a[i]; return s; }
const whole = [1, 2, 3, 4, 5], none = [], back = [3, -3, 4, -4];
console.log(1 / sum(none), 1 / sum(whole), Object.is(sum(none), -0), 1 / sum(back));
for (let k = 0; k <= 5; k++) console.log(from(whole, k), 1 / from(whole, k), less(whole, k), 1 / less(whole, k));
let t = -0; for (let i = 0; i < none.length; i++) t += none[i] | 0; console.log(1 / t);
let u = -0; for (let i = 5; i < whole.length; i++) u += i; console.log(Object.is(u, -0), 1 / u);
function above(a, limit) { let s = -0; for (let i = 0; i < a.length; i++) if (a[i] > limit) s += a[i]; return s; }
const few = [1, 2, 3, 4, 5, 6, 7, 8]; for (const limit of [100, 7, 0, 8]) { const s = above(few, limit); console.log(s, 1 / s); }
function odd(a, k) { let s = -0; for (const x of a) { if (x % 2 === k) s += x; else if (x > 100) s -= x; } return s; }
console.log(Object.is(odd(few, 5), -0), odd(few, 1), Object.is(odd([2, 4], 1), -0));
function skip(a) { let s = -0; for (let i = 0; i < a.length; i++) { if (a[i] < 5) continue; s += a[i]; } return 1 / s; }
console.log(skip(few), skip([1, 2, 3]), skip([1, 9]));
