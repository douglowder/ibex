// The low word wraps in wordSet, while wideSet keeps 2147483648.
function wordSet(x, a, b) { return (x & 1) !== 0 ? a : (b + 1) | 0; }
function wordClear(x, a, b) { return (x & 0x40000000) === 0 ? a : (b + 1) | 0; }
function signClear(x, a, b) { return (x & -2147483648) === 0 ? a : (b + 1) | 0; }
function negative(x, a, b) { return x < 0 ? a : (b + 1) | 0; }
function seven(x, a, b) { return x === 7 ? a : (b + 1) | 0; }
function zero(x, a, b) { return x === 0 ? 0 : (b + 1) | 0; }
function alreadySimple(x, a, b) { return x >= 7 ? b : (b + 1) | 0; }
function wideSet(x, a, b) { return (x & 16) !== 0 ? a - 2 : b + 1; }
function wideClear(x, a, b) { return (x & 8) === 0 ? b - 2 : b + 1; }
function wideLess(x, a, b) { return x < 3 ? a - 2147483648 : b + 1; }
// The increment is live elsewhere, on the true arm, or has a different operation.
function shared(x, a, b) {
  const n = (b + 1) | 0;
  return (x === 3 ? a : n) ^ n;
}
function trueArm(x, a, b) { return (x & 1) !== 0 ? (a + 1) | 0 : b; }
function two(x, a, b) { return x === 7 ? a : (b + 2) | 0; }
function subtract(x, a, b) { return x === 7 ? a : (b - 1) | 0; }
function compareWords(x, a, b) { return x < a ? a : (b + 1) | 0; }
function compound(x, a, b) { return x === 7 && a !== 0 ? a : (b + 1) | 0; }
function fraction(x, a, b) { return x === 7 ? a / 2 : b / 2 + 1; }

const words = new Int32Array([-2147483648,-2147483647,-1073741824,-1073741823,-9,-3,-2,-1,
  0,1,2,3,4,7,8,15,16,17,32,33,64,128,160,256,512,768,1023,1073741823,1073741824,
  1073741825,1431655765,2147483646,2147483647]);
for (let i = 0; i < words.length; i++) {
  const x = words[i] | 0;
  for (let j = 0; j < 6; j++) {
    const a = words[j + 5] | 0, b = words[j === 5 ? 0 : words.length - 1 - j] | 0;
    console.log(x,a,b,wordSet(x,a,b),wordClear(x,a,b),signClear(x,a,b),negative(x,a,b),
      seven(x,a,b),zero(x,a,b),alreadySimple(x,a,b),wideSet(x,a,b),wideClear(x,a,b),wideLess(x,a,b),
      shared(x,a,b),trueArm(x,a,b),two(x,a,b),subtract(x,a,b),compareWords(x,a,b),
      compound(x,a,b),fraction(x,a,b));
  }
}
