// Loops that differ in nothing but which value goes round to which variable.
function carried(k, n, p, q) {
  let t = 0;
  if (k > 9) return carried(k - 10, n, q, p);
  switch (k) {
    case 0: for (let i = 0; i < n; i++) { t = p * q + p; p = q; q = t; } return t;
    case 1: for (let i = 0; i < n; i++) { t = p * q + p; q = p; p = t; } return t;
    case 2: if (n > 1) { for (let i = 0; i < n; i++) { t = p * q + p; p = q; q = t; } } return t + 1;
    case 3: if (n > 1) { for (let i = 0; i < n; i++) { t = p * q + p; q = p; p = t; } } return t + 1;
    default: return 0;
  }
}
console.log([0, 1, 2, 3, 10, 11, 12, 13].map((k) => [1, 2, 3, 4].map((n) => carried(k, n, 1.5, 2.5)).join()).join(' '));
