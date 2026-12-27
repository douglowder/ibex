// Each of the first six functions has one mask, one comparison and one choice.
function loSet(x, a, b) { return (x & 1) !== 0 ? a : b; }
function loClear(x, a, b) { return (x & 1) === 0 ? a : b; }
function hiSet(x, a, b) { return (x & 0x40000000) !== 0 ? a : b; }
function hiClear(x, a, b) { return 0 === (x & 0x40000000) ? a : b; }
function signSet(x, a, b) { return (x & 0x80000000) !== 0 ? a : b; }
function signClear(x, a, b) { return (x & -2147483648) === 0 ? a : b; }
function floatArms(x) { return (x & 0x200) === 0 ? -0.5 : 1.25; }
function wideArms(x) { return (x & 64) !== 0 ? x + 2147483648 : x - 2147483648; }
function nested(x, a, b) {
  const value = (x & 0x20) === 0 ? a : b;
  return (x & 0x80) !== 0 ? value : x;
}
// Keep the masked value or its predicate alive across another choice.
function reuseMask(x, a, b) {
  const m = x & 0x40000000;
  return m === 0 ? a : m;
}
function reuseTest(x, a, b) {
  const c = (x & 32) !== 0;
  return ((c ? a : b) ^ (c ? 71 : 17)) | 0;
}
function chainAnd(x, a, b) { return (x & 16) === 0 && a !== 0 ? a : b; }
function chainOr(x, a, b) { return a < 0 || (x & 4) !== 0 ? a : b; }
function several(x, a, b) { return (x & 0x300) !== 0 ? a : b; }
function scattered(x, a, b) { return (x & 0x40000005) === 0 ? a : b; }
function nonzero(x, a, b) { return (x & 7) === 2 ? a : b; }
function dynamic(x, a, b) { return (x & a) !== 0 ? a : b; }

const words = new Int32Array([-2147483648,-2147483647,-1073741824,-1073741823,-3,-2,-1,
  0,1,2,3,4,7,16,17,32,33,64,128,160,256,512,768,1023,1073741823,1073741824,
  1073741825,1431655765,2147483646,2147483647]);
for (let i = 0; i < words.length; i++) {
  const x = words[i] | 0;
  for (let j = 0; j < 4; j++) {
    const a = words[j + 6] | 0, b = words[words.length - 1 - j] | 0;
    console.log(x,a,b,loSet(x,a,b),loClear(x,a,b),hiSet(x,a,b),hiClear(x,a,b),
      signSet(x,a,b),signClear(x,a,b),floatArms(x),wideArms(x),nested(x,a,b),
      reuseMask(x,a,b),reuseTest(x,a,b),chainAnd(x,a,b),chainOr(x,a,b),
      several(x,a,b),scattered(x,a,b),nonzero(x,a,b),dynamic(x,a,b));
  }
}
