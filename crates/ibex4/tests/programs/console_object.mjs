// `console` as a value, and what it can do besides `log`.
const say = (f) => { try { console.log(f()); } catch (e) { console.log(e.name + ": " + e.message); } };
const level = ["info", "log", "debug"]; for (const l of level) console[l](l, 1, { a: 1 });
say(() => typeof console + typeof console.log + typeof console["warn"] + typeof console.nope); say(() => Object.keys(console).length); say(() => "log" in console); say(() => console === console);
say(() => typeof (console === null || console === undefined ? undefined : console["warn"]));
const make = ({ logger = console, width = 80 } = {}) => ({ say: (x) => logger.log(x, width) }); make().say("default"); make({ logger: { log: (...a) => console.log("mine", ...a) } }).say("x");
const { log, info } = console; log("taken"); info("too"); const bound = console.log.bind(console, "bound:"); bound(1, 2); [1, 2].forEach((x) => console.log(x));
console.group("group %s", "A"); console.log("in\nside"); console.group(); console.info({ a: 1, b: [1, 2] }); console.groupEnd(); console.log("back"); console.groupCollapsed("B"); console.log(""); console.groupEnd(); console.groupEnd(); console.groupEnd(); console.log("out");
console.count(); console.count(); console.count("x"); console.count("default"); console.countReset(); console.count(); console.count(5); console.count("5"); console.dir({ a: { b: { c: { d: 1 } } }, s: "t" }); console.dir("text"); console.assert(1 === 1, "no");
say(() => Object.prototype.toString.call(console)); say(() => ({ ...console }).log === console.log); say(() => console.log.name + console.warn.name + console.log.length);
const old = console.log; let lines = 0; console.log = (...a) => { lines++; old("patched", ...a); }; console.log("one"); console["log"]("two"); say(() => lines); console.log = old; say(() => lines);
