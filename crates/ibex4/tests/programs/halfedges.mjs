// Missing reads and the -1 boundary are distinct. A repeated edge ends the walk.
function walk(i, starts, tri, links) {
  const start = starts[i];
  if (start === -1) return -1;
  let e = start, visits = 0;
  do {
    if (!tri.length || !links.length) return 73;
    visits = (visits + 1) | 0;
    e = e % 3 === 2 ? e - 2 : e + 1;
    if (tri[e] !== i) return visits * 100 + 10;
    e = links[e];
    if (e === -1) return visits * 100 + 20;
    if (visits === 7) return 700;
  } while (e !== start);
  return visits * 100 + 30;
}
const tri = new Uint32Array(12), links = new Int32Array(12);
const words = new Int32Array([-2147483648, -2, -1, 0, 1, 2, 3, 5, 8, 11, 12, 2147483647]);
for (let i = 0; i < links.length; i++) links[i] = i;
for (let i = 0; i <= words.length; i++) {
  const starts = words.subarray(i);
  for (let n = 0; n <= links.length; n++) {
    const a = links.subarray(0, n);
    console.log(i, n, walk(0, starts, tri, a));
  }
}
links[1] = -1;
links[2] = -2147483648;
links[3] = 2147483647;
for (let i = 0; i < words.length; i++) console.log(i, walk(0, words.subarray(i), tri, links));
