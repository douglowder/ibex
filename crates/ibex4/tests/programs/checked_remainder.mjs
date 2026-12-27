// Each branch consumes the signed word. Only the in-bounds side can rely on a view's length.
function guarded(a, x) {
  if (a[x] !== 17) return -1;
  return x % 3 === 2 ? x - 2 : x + 1;
}
function first(a, x) {
  if (a[x] !== 17) return -1;
  return x % 3 === 1 ? 1 : 0;
}
function unsigned(a, x) {
  if ((x >>> 0) >= a.length) return -1;
  return x % 3 === 2 ? 20 : 30;
}
function inverted(a, x) {
  if (a[x] === 17) return 2 === x % 3 ? 31 : 32;
  return -1;
}
function unequal(a, x) {
  if (a[x] !== 17) return -1;
  return x % 3 !== 2 ? 40 : 41;
}
function compound(a, x) {
  return a[x] === 17 && x % 3 === 2 && x !== 5;
}
function shared(a, x) {
  if (a[x] !== 17) return -1;
  const r = x % 3;
  return (r === 2 ? 50 : 60) + r;
}
function others(a, x) {
  if (a[x] !== 17) return -1;
  return (x % 5 === 2 ? 1 : 0) + (x % 7 === 2 ? 2 : 0)
       + (x % 3 === 1 ? 4 : 0) + (x % 3 === 0 ? 8 : 0);
}
// Neither a signed upper bound nor a disjunction nor a bound on another word suffices.
function signed(a, x) { return x < a.length && x % 3 === 2; }
function join(a, x) { return (a[x] === 17 || a[0] === 17) && x % 3 === 2; }
function wrongWord(a, x, y) { return a[y] === 17 && x % 3 === 2; }
function outside(a, x) { return a[x] !== 17 && x % 3 === 2; }
function loose(x) { return (x >>> 0) <= 1073741824 && x % 3 === 2; }
function plain(x) { return x % 3 === 2; }

const words = new Int32Array([-2147483648,-1073741824,-5,-4,-3,-2,-1,0,1,2,3,4,5,6,7,8,9,11,12,14,15,16,
  1073741822,1073741823,1073741824,1073741825,1073741826,1073741827,2147483645,2147483646,2147483647]);
const view = new Int32Array(17);
for (let i = 0; i < view.length; i++) view[i] = 17;
view[11] = 19;
for (let n = 0; n <= 16; n += 4) {
  const a = view.subarray(1, n + 1);
  for (let i = 0; i < words.length; i++) {
    const x = words[i] | 0;
    console.log(n, x, guarded(a,x), first(a,x), unsigned(a,x), inverted(a,x), unequal(a,x),
      compound(a,x), shared(a,x), others(a,x), signed(a,x), join(a,x),
      wrongWord(a,x,i & 1), outside(a,x), loose(x), plain(x));
  }
}
