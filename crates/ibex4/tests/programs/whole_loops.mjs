// Variables of loops that are whole numbers, though their types don't say how large they get. Compiled code keeps them in
// integers where that makes no difference, so these loops look for a difference.
const show = (x) => Object.is(x, -0) ? "-0" : String(x);
const out = [];
const say = (name, ...a) => out.push(name + ": " + a.map(show).join(" "));
let seed = 12345;
const random = (n) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n;

// Binary searches: every position comes from the last ones.
function find(list, x) {
  let min = 0, max = list.length - 1, mid;
  while (min <= max) {
    mid = min + (max - min >> 1);
    if (list[mid] < x) min = mid + 1;
    else if (list[mid] > x) max = mid - 1;
    else return mid;
  }
  return -min - 1;
}
function lower(list, x, from, to) {
  while (from < to) {
    const mid = from + to >>> 1;
    if (list[mid] < x) from = mid + 1; else to = mid;
  }
  return from;
}
function halves(list, x) {
  let lo = 0, hi = list.length;
  while (hi - lo > 1) {
    const mid = Math.floor((lo + hi) / 2);
    if (list[mid] <= x) lo = mid; else hi = mid;
  }
  return lo;
}
// Like the one of a parser that turns offsets into lines, with a missing element at the end.
function line(starts, at) {
  let min = 0, max = starts.length - 2, mid;
  if (at >= starts[starts.length - 1]) return starts.length - 1;
  while (min < max) {
    mid = min + (max - min >> 1);
    if (at < starts[mid]) max = mid - 1;
    else if (at >= starts[mid + 1]) min = mid + 1;
    else { min = mid; break; }
  }
  return min;
}
const sorted = [];
for (let i = 0, n = 0; i < 300; i++) sorted.push(n += random(9));
const typed = new Int32Array(sorted), doubles = new Float64Array(sorted.map((x) => x + 0.5));
let sums = [0, 0, 0, 0, 0];
for (let i = 0; i < 3000; i++) {
  const x = random(1300) - 20;
  sums[0] += find(sorted, x) + find(typed, x) * 3;
  sums[1] += lower(sorted, x, 0, sorted.length) - lower(doubles, x, i % 7, 200 + i % 100);
  sums[2] += halves(sorted, x);
  sums[3] += line(sorted, x);
  sums[4] += line(sorted, x + 0.5);
}
say("searches", ...sums);
for (const x of [NaN, -0, 0, Infinity, -Infinity, 1e300, 4.5]) say("odd " + show(x), find(sorted, x), lower(typed, x, 0, 300), halves(doubles, x), line(sorted, x));
say("empty", find([], 1), halves([], 1), line([], 1), line([0], 0), line([0, 5], 3));
// Positions that aren't whole, or aren't there.
say("parts", lower(sorted, 100, 0.5, 290.25), lower(sorted, 100, -5, 20), lower(sorted, 1e9, 0, 1000), lower(sorted, 100, NaN, 20), lower(sorted, 3, -0, 0));

// Two that approach each other, as in sorting.
function split(list, left, right) {
  const t = list[left + right >> 1];
  let i = left - 1, j = right + 1;
  while (true) {
    do i++; while (list[i] < t);
    do j--; while (list[j] > t);
    if (i >= j) return j;
    const x = list[i]; list[i] = list[j]; list[j] = x;
  }
}
function sort(list, left, right) {
  while (left < right) {
    const m = split(list, left, right);
    if (m - left < right - m) { sort(list, left, m); left = m + 1; } else { sort(list, m + 1, right); right = m; }
  }
  return list;
}
const mixed = Array.from({ length: 500 }, () => random(1000) - 500);
say("sorted", ...sort([...mixed], 0, 499).filter((x, i) => i % 50 === 0), ...sort(new Float64Array(mixed), 0, 499).filter((x, i) => i % 70 === 0));

// -0 is no integer.
function zeros(list, start) {
  let at = start, seen = "";
  for (let i = 0; i < list.length; i++) {
    seen += show(at) + (1 / at < 0 ? "<" : ">");
    at = list[i] === 0 ? at : list[i] < 0 ? -at : at - at;
  }
  return seen + show(at);
}
say("zeros", 1), out.push(zeros([0, -1, 0, -1, 1, -1, 0], 0), zeros([0, 0, 1], -0), zeros([-1, -1], 3));
function product(list, p) {
  let least = 0;
  for (let i = 0; i < list.length; i++) { p = p * list[i]; if (1 / p < least) least = 1 / p; }
  return show(p) + " " + show(least);
}
out.push(product([1, 2, 3], 1), product([5, 0, -3], 1), product([-1, 0], 1), product([-1, 0, -2], 1), product([0, 1, 2], -1));
function scaled(n, by) {
  let x = 0, low = 0;
  while (n-- > 0) { x = x * by; low += Object.is(x, -0) ? 1 : 0; if (n % 5 === 0) x = n; }
  return show(x) + " " + low;
}
out.push(scaled(20, 2), scaled(21, -1), scaled(23, 0), scaled(9, -3));

// Past what doubles hold exactly.
function doubled(n) {
  let x = 1, y = 3;
  for (let i = 0; i < n; i++) { x = x + x; y = y + x - 1; }
  return show(x) + " " + show(y);
}
out.push(doubled(5), doubled(31), doubled(32), doubled(52), doubled(53), doubled(54), doubled(80), doubled(1100));
function climb(x, by, n) {
  let last = x, same = 0;
  while (n-- > 0) { x += by; if (x === last) same++; last = x; }
  return show(x) + " " + same;
}
out.push(climb(2 ** 53 - 3, 1, 10), climb(-(2 ** 53) + 3, -1, 10), climb(2 ** 31 - 3, 1, 10), climb(2 ** 32 - 3, 1, 10), climb(0.5, 1, 10), climb(-3, 1, 3), climb(-0, 0, 4));
function hash(text) {
  let a = 0, b = 7;
  for (let i = 0; i < text.length; i++) { a = (a * 31 + text.charCodeAt(i)) % 4294967291; b = b * 33 % 1000003 + a % 7; }
  return show(a) + " " + show(b);
}
out.push(hash(""), hash("abc"), hash("something longer, with more in it".repeat(9)));

// What a list says comes next, as in a mesh of triangles. The low half of `undefined` is 8.
function follow(next, at, n) {
  const seen = [];
  while (n-- > 0) {
    const to = next[at], base = at - at % 3;
    seen.push(show(at) + "/" + show(base + (at + 2) % 3));
    if (to === -1) break;
    at = to % 3 === 2 ? to - 2 : to + 1;
  }
  return seen.join(" ");
}
const mesh = new Int32Array([5, 8, 1, -1, 2, 0, 7, 4, 3]), plain = [5, 8, 1, undefined, 2, 0, 7, 4, 3];
out.push(follow(mesh, 0, 12), follow(mesh, 2, 9), follow(plain, 0, 12), follow(plain, 1, 12), follow(mesh, -0, 3), follow(mesh, 0.5, 3), follow(mesh, 9, 3), follow(mesh, -4, 3), follow(plain, NaN, 3), follow([8, 8, 8, undefined], 3, 4));
// A stack of positions in a typed array of unsigned numbers.
function legal(next, stack, a, n) {
  let i = 0, ar = 0, turns = "";
  while (n-- > 0) {
    const b = next[a], a0 = a - a % 3;
    ar = a0 + (a + 2) % 3;
    turns += show(ar) + ",";
    if (b === -1) { if (i === 0) break; a = stack[--i]; continue; }
    const b0 = b - b % 3, br = b0 + (b + 1) % 3;
    if (b % 2 === 0) { if (i < stack.length) stack[i++] = br; a = b0 + (b + 2) % 3; }
    else { if (i === 0) break; a = stack[--i]; }
  }
  return turns + show(ar) + " " + i;
}
out.push(legal(mesh, new Uint32Array(4), 0, 30), legal(mesh, new Uint32Array(4), 6, 30), legal(mesh, new Float64Array(4), 3, 30), legal(plain, [], 0, 30), legal(mesh, new Uint32Array(2), -0, 9), legal(mesh, new Uint32Array(2), 1e10, 9), legal(mesh, new Uint32Array(2), 2.5, 9), legal(mesh, new Uint32Array(2), NaN, 9));

// Exceptions and other ways out take the variables with them.
function thrown(list, stop) {
  let lo = 0, hi = list.length, steps = 0;
  try {
    while (lo < hi) {
      const mid = lo + (hi - lo >> 1);
      steps++;
      if (list[mid] === stop) throw new Error("at " + mid);
      if (list[mid] < stop) lo = mid + 1; else hi = mid;
    }
  } catch (e) {
    return e.message + " between " + show(lo) + " and " + show(hi) + " after " + steps;
  } finally {
    steps += lo;
  }
  return "nothing at " + show(lo) + " after " + steps;
}
for (const x of [sorted[0], sorted[17], sorted[150], sorted[299], -1, 1e6]) out.push(thrown(sorted, x));
function kept(list, x) {
  let lo = 0, hi = list.length - 1;
  const saved = [];
  while (lo < hi) {
    const mid = lo + (hi - lo >> 1);
    saved.push(() => lo * 1000 + mid);
    if (list[mid] < x) lo = mid + 1; else hi = mid;
  }
  return saved.map((f) => f()).join(" ");
}
out.push(kept(sorted, 500), kept(sorted, -5));
// Numbers that are texts or nothing on one way.
function some(list, x, other) {
  let at = 0, end = list.length - 1;
  while (at < end) {
    const mid = at + (end - at >> 1);
    if (list[mid] === x) return other;
    if (list[mid] < x) at = mid + 1; else end = mid;
  }
  return at;
}
out.push([some(sorted, sorted[149], "text"), some(sorted, sorted[149], null), some(sorted, -1, "text"), some(sorted, sorted[149] + 0.5, undefined), typeof some(sorted, 7.5, "text")].join(" "));
// From one table to the next, with an end far above what 32 bits hold.
function far(steps, at, end) {
  let n = 0;
  while (at < end && n < 1000) { at = at + steps[n % steps.length]; end = end - 1; n++; }
  return show(at) + " " + show(end) + " " + n;
}
out.push(far([1, 5e9, -3], 0, 2 ** 40), far([1, 2, 3], 2 ** 31 - 5, 2 ** 31 + 5), far([0.5, 1], 0, 10), far([1e15, 1e15, 2 ** 53], 1, 2 ** 53 + 2), far([-1], -(2 ** 31), 7), far([undefined], 0, 3), far([], 0, 3));
console.log(out.join("\n"));
