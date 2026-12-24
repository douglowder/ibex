// Arithmetic, conversions, and numbers as text.
function sum(n) { let s = 0; for (let i = 0; i < n; i++) s += i; return s; }
console.log(sum(10), sum(100000), sum(0));
function over(a) { let x = a; for (let i = 0; i < 40; i++) x = x * 2; return x; }
console.log(over(1), over(3), over(-1), over(0.5));
let big = 2147483647;
console.log(big + 1, -big - 2, big * big, (big + 1) | 0, big << 1, big >>> 1, -1 >>> 0, -1 >> 31, 1 << 31, 5 & 3, 5 | 3, 5 ^ 3, ~5);
const zero = (x) => 1 / x;
console.log(zero(0), zero(-0), zero(0 * -1), zero(-0 + 0), zero(-(0)), Object.is(-0, 0));
console.log(7 % 3, -7 % 3, 7 % -3, 7.5 % 2, -4 % 2, 1 / (-4 % 2), 5 % 0, 1e308 * 10, -1e308 * 10);
console.log(2 ** 10, 2 ** 0.5, (-8) ** 3, 2 ** -1, 1 ** NaN, NaN ** 0);
console.log(0.1 + 0.2, 1 / 3, 1e21, 1e-7, 123456789012345680000, 5e-324, 1.7976931348623157e308, 100, 1.5, -1.5, 0.000001, 1e300);
console.log(String(1e21), String(-0), `${0.1}`, (255).toString(16), (255).toString(2), (0.5).toString(2), (-255).toString(36), (3.14159).toFixed(2), (1.005).toFixed(2), (1e21).toFixed(2), (0).toFixed(3), (-1.5).toFixed(0), (2.5).toFixed(0));
console.log(parseInt("42px"), parseInt("0x1f"), parseInt("101", 2), parseInt("z", 36), parseInt(""), parseInt("-12.9"), parseFloat("3.5e2abc"), parseFloat(".5"), parseFloat("-Infinity"), parseFloat("x"));
console.log(Number("12"), Number(" 12 "), Number(""), Number("0x10"), Number("1e3"), Number("abc"), Number(true), Number(null), Number(undefined), +"5", -"5", +[], +{}, +[7]);
console.log(Math.floor(-1.5), Math.ceil(-1.5), Math.round(-1.5), Math.round(2.5), Math.round(0.49999999999999994), Math.trunc(-1.5), Math.abs(-3), Math.sqrt(16), Math.sign(-3), Math.max(1, 2, 3), Math.min(1, 2, 3), Math.max(), Math.min(), Math.max(1, NaN), Math.hypot(3, 4), Math.cbrt(27), Math.clz32(1), Math.fround(0.1), Math.imul(65537, 65537));
console.log(Number.isInteger(5), Number.isInteger(5.5), isNaN("x"), Number.isNaN("x"), isFinite("5"), Number.isFinite(1 / 0));
console.log(1 < 2, "a" < "b", "10" < "9", 10 < "9", null >= 0, undefined >= 0, NaN < 1, NaN == NaN, null == undefined, null === undefined, 1 == "1", 1 === "1", true == 1, "" == 0);
function mix(a, b) { return [a + b, a - b, a * b, a / b, a % b, a < b, a == b]; }
console.log(mix(6, 4), mix(6.5, 4), mix(-6, 0));
let i = 5; const post = i++ + ++i; console.log(i, post, i-- - --i, i);
let u = 1; u += 2; u -= 5; u *= 3; u /= 2; u %= 2; u <<= 3; u >>= 1; u >>>= 0; u |= 8; u &= 12; u ^= 5; u **= 2; console.log(u);
function clampSum(list) { let t = 0; for (const x of list) t = Math.min(1000, t + Math.max(0, x)); return t; }
console.log(clampSum([1, 2, -3, 4.5]), clampSum([999, 5]));
function collatz(n) { let c = 0; while (n !== 1) { n = n % 2 === 0 ? n / 2 : 3 * n + 1; c++; } return c; }
console.log(collatz(27), collatz(97));
function fib(n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
console.log(fib(20));
function mandel(cx, cy) { let x = 0, y = 0, n = 0; while (n < 50 && x * x + y * y < 4) { const t = x * x - y * y + cx; y = 2 * x * y + cy; x = t; n++; } return n; }
let row = ""; for (let k = 0; k < 20; k++) row += mandel(k / 10 - 1.5, 0.3) + " "; console.log(row);
console.log(isNaN(Math.random()), Math.random() < 1, performance.now() >= 0, Date.now() > 1e12);
console.log([1, 2, 3].length / 2, 10 / 4 | 0, 7 / 2 >> 0, 1e10 | 0, 4294967296.5 >>> 0, -5 >>> 28);
// Numbers that lie exactly between two spellings of the same length, among many that don't.
{
  let seed = 12345, text = '', sum = 0;
  const next = () => (seed = (seed * 1103515245 + 12345) % 2147483648);
  for (let i = 0; i < 6000; i++) {
    const m = 4503599627370496 + next() * 2097152 + (next() % 2097152);
    const x = m * 2 ** ((i % 40) - 24);
    const s = String(x);
    for (let k = 0; k < s.length; k++) sum = (sum * 31 + s.charCodeAt(k)) % 1000000007;
    if (i % 100 === 0) text += s + ' ';
  }
  console.log(text, sum);
  console.log(602624458028643.25, 602624458028643.75, 5e-324, 2 ** -1074 * 3, 2 ** 70 + 2 ** 18, 9007199254740993, 1125899906842624.125, 2 ** 1023);
}
// Printing and reading: halfway cases, the ends of the range, and every way to write a number.
const hard = [5e-324, 2.2250738585072014e-308, 2.225073858507201e-308, 1.7976931348623157e308, 9007199254740993, 4.35, 0.000035, 1.005, 2.5, 1e21, 1e-7, 123456789012345680000, 0.1 + 0.2, 1 / 3, 2 ** 70, 2 ** -30, 1.5e300, 16.375, 9.5e-7, 4503599627370497.5, 1e23, 8.41e21, 5e-5, 299792.458, -1.25, 6.62607015e-34];
for (const x of hard) console.log(x, x.toFixed(2).length, x.toPrecision(1), x.toPrecision(3), x.toPrecision(17), x.toPrecision(40), x.toExponential(), x.toExponential(0), x.toExponential(4), x.toExponential(20), Number(String(x)) === x);
for (const s of ["1e400", "1e-400", "2.4703282292062327e-324", "2.4703282292062328e-324", "1.7976931348623158e308", "1.7976931348623159e308", "9007199254740993", "9007199254740992.99999999999999999999999", "9007199254740993.00000000000000000000001", "0.500000000000000166533453693773481063544750213623046875", ".5", "5.", "+7", "-.5e1", "1e+2", " \n12\t", "0x1F", "0b101", "0o17", "1_000", "", "-", "e5", "Infinity", "-Infinity", "infinity", "12px"]) console.log(JSON.stringify(s), Number(s), parseFloat(s));
for (const bad of [() => (1).toPrecision(0), () => (1).toPrecision(101), () => (1).toExponential(-1), () => (1).toFixed(101)]) try { console.log(bad()); } catch (e) { console.log(e instanceof RangeError); }
console.log((0).toPrecision(3), (-0).toExponential(2), NaN.toPrecision(2), Infinity.toExponential(), (123.456).toPrecision(undefined), (0.00001).toPrecision(2), (1e21).toPrecision(22), (99.99).toPrecision(3), (0.5).toExponential(0));
let digits = 0;
for (let i = 0, x = 1.1; i < 2000; i++, x = x * 1.37 % 1e9) { const t = String(x); if (Number(t) !== x || parseFloat(t + "z") !== x) console.log("wrong", t); digits += t.length + (x / 1e12).toString().length + x.toPrecision(5).length; }
console.log(digits);
