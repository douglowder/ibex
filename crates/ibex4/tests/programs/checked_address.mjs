// x and y are unsigned words. A miss at 2^32+k can still hit index k after truncation.
function doubled(a, x) { return a[x + x]; }
function signed(a, b, x) {
  const j = x + x;
  return a[j] === undefined ? b[j | 0] : -1;
}
function selected(a, x) { return a[x % 3 === 2 ? x - 2 : x + 1]; }
function pair(a, b, x, y) {
  const j = x + y;
  if (!a[j]) return -1;
  return b[j | 0];
}
function different(a, b, x, y, z) {
  if (a[x + y] === undefined) return -1;
  return b[(x + z) | 0];
}
function miss(a, b, x, y) {
  const j = x + y;
  if (a[j] !== undefined) return -1;
  return b[j | 0];
}
function join(a, b, x, y) {
  const j = x + y;
  const first = a[j];
  const code = first === undefined ? 1 : 2;
  return (b[j | 0] | 0) + 1000 * code;
}

const ids = new Uint32Array([0,1,2,3,4,5,6,7,2147483647,2147483648,2147483649,4294967294,4294967295]);
const data = new Int32Array([17,21,34,45,56,67,78,89]);
const values = new Float64Array([61,62,63,64,65,66,67,68]);
for (let n = 0; n <= 8; n += 4) {
  const a = data.subarray(0, n), b = values.subarray(0, 8 - (n >> 1));
  for (let i = 0; i < ids.length; i++) {
    const x = ids[i] >>> 0;
    for (let k = 0; k < ids.length; k++) {
      const y = ids[k] >>> 0, z = ids[(k+1)%ids.length] >>> 0;
      console.log(n,x,y,x+y,(x+y)|0,doubled(a,x),signed(a,b,x|0),selected(a,x|0),pair(a,b,x,y),
        different(a,b,x,y,z),miss(a,b,x,y),join(a,b,x,y));
    }
  }
}
