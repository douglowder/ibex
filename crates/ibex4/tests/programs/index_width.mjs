// Out-of-view words stay missing. Wraparound can put a missing index back inside the view.
function step(x, a) {
  const j = x % 3 === 2 ? x - 2 : x + 1;
  return a[j];
}
function offset(x, a) {
  const j = x % 3 === 2 ? x + 1 : x - 2;
  return a[j];
}
function tooFar(x, a) {
  const j = x % 3 === 2 ? x + 2147483651 : x - 2147483648;
  return a[j];
}
const word = new Int32Array([-2147483648, -2147483647, -2147483646, -2, -1, 0, 1, 2, 3, 4, 5, 6, 2147483645, 2147483646, 2147483647]);
for (let i = -1; i <= word.length; i++) {
  const x = word[i];
  console.log(i, step(x, word), offset(x, word), tooFar(x, word));
}
