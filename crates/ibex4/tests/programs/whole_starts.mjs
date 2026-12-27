// Loops whose variables are whole numbers if they start that way, called with numbers that are and numbers that aren't.
// And calculations that keep whole numbers whole: remainders, halves, signs. Integers have no -0, doubles do.
const show = (x) => Object.is(x, -0) ? "-0" : String(x);
const out = [];
const say = (name, ...a) => out.push(name + ": " + a.map(show).join(" "));
let seed = 99;
const random = (n) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n;
const odd = [0, -0, 1, 3, 2.5, -1, -0.5, NaN, Infinity, -Infinity, 2 ** 31 - 2, 2 ** 31, -(2 ** 31), 2 ** 32 + 1, 2 ** 53 - 1, 1e300];

// A heap of numbers, with positions that come from outside.
function up(heap, i) {
  let steps = 0;
  while (i > 0) {
    const parent = (i - 1) >> 1;
    if (!(heap[i] < heap[parent])) break;
    const x = heap[i]; heap[i] = heap[parent]; heap[parent] = x;
    i = parent;
    steps++;
  }
  return i * 100 + steps;
}
function down(heap, i, end) {
  for (let n = 0; n < 50; n++) {
    let least = i;
    const left = 2 * i + 1, right = left + 1;
    if (left < end && heap[left] < heap[least]) least = left;
    if (right < end && heap[right] < heap[least]) least = right;
    if (least === i) return i;
    const x = heap[i]; heap[i] = heap[least]; heap[least] = x;
    i = least;
  }
  return -7;
}
function floors(heap, i) {
  let n = 0;
  for (let left = 40; i > 0 && left > 0; left--) {
    const parent = Math.floor((i - 1) / 2);
    if (heap[parent] <= heap[i]) n++;
    i = parent;
  }
  return n * 10 + i;
}
const heap = [];
for (let i = 0; i < 200; i++) { heap.push(random(1000)); up(heap, heap.length - 1); }
say("heap", ...heap.slice(0, 12), floors(heap, 199), floors(heap, 57));
const sorted = [];
while (heap.length > 1) { sorted.push(heap[0]); heap[0] = heap.pop(); down(heap, 0, heap.length); }
say("sorted", ...sorted.filter((x, i) => i % 20 === 0));
for (const x of odd) say("odd " + show(x), up([5, 4, 3, 2, 1], x), down([5, 4, 3, 2, 1], x, 5), floors([1, 2, 3, 4, 5], x));

// Around in a circle, both ways.
function around(ring, at, n, by) {
  let text = "";
  for (let i = 0; i < n; i++) {
    text += ring[at];
    at = (at + by) % 5;
  }
  return text + " " + show(at);
}
function back(ring, at, n) {
  let text = "";
  for (let i = 0; i < n; i++) { text += ring[at]; at = (at - 1 + 5) % 5; }
  return text + " " + show(at);
}
const ring = ["a", "b", "c", "d", "e"];
for (const x of odd) out.push(around(ring, x, 7, 2) + " " + around(ring, x, 7, -1) + " " + back(ring, x, 6));

// The sign of a remainder is the sign of what is divided, also if nothing is left.
function rests(list, x, n) {
  let text = "", sum = 0;
  while (n-- > 0) {
    const r = x % 3, low = x - r, next = low + (x + 1) % 3;
    if (list[x] === 7) sum += 100;
    sum += low + next;
    text += show(r) + "," + show(low) + "," + show(next) + " ";
    x = x - 1;
  }
  return text + show(x) + " " + show(sum);
}
for (const x of [4, 2.5, -0, NaN, -5, 2 ** 31 + 3, 2 ** 53]) out.push(rests([1, 7, 7], x, 6));
function zeros(list, x, n) {
  let seen = "";
  while (n-- > 0) {
    if (list[x] > 2) seen += "+";
    const r = x % 4, half = Math.floor(x / 2), cut = Math.trunc(x / 2), top = Math.ceil(x / 2), eight = Math.floor(x / 8);
    seen += [r, -r, half, -half, cut, top, eight, Math.abs(x), Math.min(x, 0), Math.max(x, 0), Math.min(0, x), Math.max(-0, x), Math.round(x)].map(show).join(",") + ";";
    x--;
  }
  return seen;
}
for (const x of [2, 0.25, -0, -7, 2 ** 31]) out.push(zeros([1, 2, 3, 4], x, 5));
// Only the sum matters here, whatever the sign of nothing is.
function sums(list, b, n) {
  let total = 0;
  while (n-- > 0) {
    const base = b - b % 3, one = base + (b + 1) % 3, two = base + (b + 2) % 3;
    total += (list[one] || 0) * 2 + (list[two] || 0) * 3 + (list[base] || 0);
    b = b > 3 ? b - 4 : b + 5;
  }
  return total;
}
say("sums", ...odd.map((x) => sums([1, 2, 3, 4, 5, 6, 7, 8, 9], x, 40)));

// Signs that change, and nothing with a sign.
function swing(list, at, by, n) {
  let text = "";
  while (n-- > 0) { text += (list[at] ?? "-") + show(by) + " "; at += by; by = -by; if (n % 3 === 0) by = by + 1; }
  return text + show(at) + " " + show(by);
}
for (const [x, y] of [[2, 1], [0, 0], [1, -1], [0.5, 1], [-0, -0], [4, 2 ** 31]]) out.push(swing(ring, x, y, 9));
function gcd(a, b) { let n = 0; while (b !== 0 && n++ < 99) { const c = a % b; a = b; b = c; } return a; }
say("gcd", gcd(48, 36), gcd(-48, 36), gcd(48, -36), gcd(0, 5), gcd(-0, 5), gcd(7.5, 2.5), gcd(2 ** 40, 2 ** 33 * 3), gcd(NaN, 3), gcd(5, 0));
// Bounds, near and far.
function jumps(list, at, step, end) {
  let n = 0, sum = 0;
  while (at < end && n < 50) { sum += list[at] || 0; at = Math.min(at + step, end); step = Math.max(step - 1, 1); n++; }
  return show(at) + "/" + n + "/" + sum;
}
for (const x of odd) out.push([jumps(sorted, x, 7, 100), jumps(sorted, 3, x, 100), jumps(sorted, 0, 5, x)].join(" "));

// Past the last whole number that doubles hold, a step of one no longer changes anything.
function edge(list, i, n, far) {
  let text = "";
  while (n-- > 0) {
    if (list[i] === 3) text += "!";
    if (i === 5) i = far; else i = i + 1;
    if (n < 8) text += show(i) + " ";
  }
  return text;
}
out.push(edge([1, 2, 3, 4], 0, 14, 2 ** 53 - 3), edge([1, 2, 3, 4], 3, 12, 40), edge([1, 2, 3], 4.5, 9, 2 ** 53 - 3), edge([1, 2, 3], 5, 9, 2 ** 53));
function edgeDown(list, i, n, far) {
  let text = "";
  while (n-- > 0) {
    if (list[i] === 3) text += "!";
    if (i === 0) i = -far; else i--;
    if (n < 8) text += show(i) + " ";
  }
  return text + (i > -far ? "above" : "below");
}
out.push(edgeDown([1, 2, 3, 4], 3, 12, 2 ** 53 - 3), edgeDown([1, 2, 3, 4], 2.5, 12, 2 ** 53 - 3), edgeDown([3], -1, 5, 1));
// A test that says something only as long as nothing was brought back.
function near(list, i, n) {
  let hits = 0;
  while (n-- > 0) {
    if (i + 1 >= 2 ** 53) { hits += list[(i - 2 ** 53 + 3) % 4] ?? 50; i = i - 5; }
    else if (i === 2) { i = 2 ** 53 - 4; hits += list[i] ?? 1; }
    else { hits += list[i] ?? 0; i++; }
  }
  return show(i) + " " + hits;
}
out.push(near([1, 2, 3, 4], 0, 30), near([1, 2, 3, 4], 0.5, 30));

// The variables outlive the loop, in a function, an error or the next loop.
function later(list, from, to) {
  const saved = [];
  let i = from;
  for (; i < to; i++) if (list[i] % 2 === 1) saved.push(() => i);
  return saved.map((f) => show(f())).join(" ") + " " + show(i);
}
out.push(later([1, 2, 3, 4, 5], 0, 5), later([1, 2, 3, 4, 5], 0.5, 5), later([1, 2, 3], -0, 0), later([1, 2, 3], -0, 1));
function fails(list, i, end) {
  try {
    while (true) { if (i >= end) throw i; i += list[i] ?? 1; }
  } catch (e) {
    return show(e) + (e === i);
  }
}
say("fails", ...odd.slice(0, 7).map((x) => fails([1, 2, 1, 1], x, 6)), fails([0.5, 1], 0, 2), fails([1, 1], 0, -0), fails([1, 1], -0, 0));
function twice(list, a, b) {
  let n = 0;
  while (a < b) { if (list[a] > list[b]) n++; a++; b--; }
  while (a > 0) { if (list[a] > 500) n += 10; a -= 2; }
  return n + " " + show(a) + " " + show(b);
}
for (const x of odd) out.push(twice(sorted, x > 1e6 ? 1e6 : x < -1e6 ? -1e6 : x, 150));
// Quicksort that is asked to do the impossible.
function quick(list, left, right) {
  if (!(left < right)) return list;
  const t = list[Math.floor((left + right) / 2)];
  let i = left, j = right;
  while (i <= j) {
    while (list[i] < t) i++;
    while (list[j] > t) j--;
    if (i <= j) { const x = list[i]; list[i] = list[j]; list[j] = x; i++; j--; }
  }
  quick(list, left, j);
  quick(list, i, right);
  return list;
}
const mixed = Array.from({ length: 300 }, () => random(5000));
say("quick", ...quick([...mixed], 0, 299).filter((x, i) => i % 30 === 0), ...quick([3, 2, 1], 0, 2), ...quick([3, 2, 1], -0, 2), ...quick([3, 2, 1, 0], 1, 3));
console.log(out.join("\n"));
