// A pair can be entirely present, entirely absent, or missing just its second member.
// A missing ID is different from word zero. Double in Number precision before indexing.
function sample(words, i, xy, out) {
  const x = words[i];
  for (let j = 0; j < out.length; j++) out[j] = x;
  const a = xy[x + x], b = xy[x + x + 1];
  out[0] = a;
  out[1] = b;
}
const xy = new Float64Array([99, 11, -0, 31, 41, 51, 61, 71]);
const words = new Uint32Array([0, 1, 2, 3, 1073741824, 2147483648, 2147483649, 4294967295]);
const out = new Float64Array(3);
const text = x => Object.is(x, -0) ? '-0' : String(x);
for (let n = 0; n < xy.length; n++) {
  const a = xy.subarray(1, n + 1);
  for (let i = -1; i <= words.length; i++) {
    sample(words, i, a, out);
    console.log(n, i, text(out[0]), text(out[1]), text(out[2]));
  }
}
