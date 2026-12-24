// A variable of the module that holds a number or an object, which nothing else refers to.
let mixed = 1, other = 'text'; const junk = [];
// Few large arrays fill the space for young objects as well as many small ones do.
function churn(n) { for (let i = 0; i < 1200; i++) junk[i % 8] = new Array(900).fill(i + 0.5); return n > 0 ? churn(n - 1) : 0; }
function put(k, n) { for (let i = 0; i < 20; i++) junk[i] = { i, t: [k, k, k, k, k, k] }; mixed = k % 2 ? { k, t: ['x' + k, [k]] } : k; other = k % 3 ? { up: { k } } : null; for (let i = 0; i < 20; i++) junk[i] = { i, t: [k, k, k, k, k, k] }; return n > 0 ? put(k, n - 1) : k; }
function look(n) { return n > 0 ? look(n - 1) : (typeof mixed === 'object' ? mixed.t[0] + mixed.t[1][0] + mixed.k : 'number ' + mixed) + (other ? other.up.k : other); }
for (let k = 0; k < 6; k++) { put(k, 1); junk.length = 0; churn(1); console.log(look(1)); }
