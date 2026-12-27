// Signed remainder keeps the dividend's sign. Missing words yield NaN, not an integer residue.
function next(a, i) {
  const x = a[i];
  return x % 3 === 2 ? x - 2 : x + 1;
}
function two(x) { return x % 3 === 2; }
function others(x) {
  console.log(x % 5 === 4, 1 === x % 7, x % 9 === 2, x % 2147483647 === 2,
              x % 3 === 3, x % 3 === -1, x % 3 === 0, x % 2 === 1);
}
function shared(a, i) {
  const x = a[i], r = x % 3;
  console.log(i, x, r, Object.is(r, -0), r === 2, r !== 2, r === 1, r === 0, x - r);
}
const words = new Int32Array([-2147483648, -2147483647, -2147483646, -2147483645, -1431655766, -1073741824,
  -15, -9, -8, -7, -6, -5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
  1073741824, 1431655765, 2147483643, 2147483644, 2147483645, 2147483646, 2147483647]);
for (let i = -1; i <= words.length; i++) {
  const x = words[i];
  console.log(i, next(words, i), x % 3 === 2, two(x | 0));
  others(x | 0);
  shared(words, i);
}
