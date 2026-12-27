class Date {
  #time;
  constructor(year, month, date, hours, minutes, seconds, ms) {
    const n = arguments.length;
    this.#time = n === 0 ? $$Date.now() : n === 1 ? Date.#from(year)
      : $$dateUTC($$dateOf(+year, +month, n > 2 ? +date : 1, n > 3 ? +hours : 0, n > 4 ? +minutes : 0, n > 5 ? +seconds : 0, n > 6 ? +ms : 0));
  }
  static #from(x) {
    if (typeof x === "number") return $$dateClip(x);
    if (x !== null && (typeof x === "object" || typeof x === "function")) {
      if (#time in x) return x.#time;
      x = $$value(x);
    }
    return typeof x === "string" ? $$dateParse(x) : $$dateClip(+x);
  }
  static now() { return $$Date.now(); }
  static parse(string) { return $$dateParse(`${string}`); }
  static UTC(year, month, date, hours, minutes, seconds, ms) {
    const n = arguments.length;
    return $$dateClip($$dateOf(+year, n > 1 ? +month : 0, n > 2 ? +date : 1, n > 3 ? +hours : 0, n > 4 ? +minutes : 0, n > 5 ? +seconds : 0, n > 6 ? +ms : 0));
  }
  // A time with some of its parts replaced, from the one numbered `k` on.
  static #here(t, k, n, a, b, c, d) { return $$dateUTC($$dateWith($$dateLocal(t), k, n, a, b, c, d)); }
  static #there(t, k, n, a, b, c, d) { return $$dateClip($$dateWith(t, k, n, a, b, c, d)); }
  getFullYear() { return $$datePart($$dateLocal(this.#time), 0); }
  getUTCFullYear() { return $$datePart(this.#time, 0); }
  getMonth() { return $$datePart($$dateLocal(this.#time), 1); }
  getUTCMonth() { return $$datePart(this.#time, 1); }
  getDate() { return $$datePart($$dateLocal(this.#time), 2); }
  getUTCDate() { return $$datePart(this.#time, 2); }
  getHours() { return $$datePart($$dateLocal(this.#time), 3); }
  getUTCHours() { return $$datePart(this.#time, 3); }
  getMinutes() { return $$datePart($$dateLocal(this.#time), 4); }
  getUTCMinutes() { return $$datePart(this.#time, 4); }
  getSeconds() { return $$datePart($$dateLocal(this.#time), 5); }
  getUTCSeconds() { return $$datePart(this.#time, 5); }
  getMilliseconds() { return $$datePart($$dateLocal(this.#time), 6); }
  getUTCMilliseconds() { return $$datePart(this.#time, 6); }
  getDay() { return $$datePart($$dateLocal(this.#time), 7); }
  getUTCDay() { return $$datePart(this.#time, 7); }
  getTime() { return this.#time; }
  valueOf() { return this.#time; }
  getYear() { return $$datePart($$dateLocal(this.#time), 0) - 1900; }
  getTimezoneOffset() { const t = this.#time; return $$Math.trunc((t - $$dateLocal(t)) / 60000) + 0; }
  // Each looks at its object first, which may be something else, and again once its first argument is a number.
  setTime(time) { this.#time; return this.#time = $$dateClip(+time); }
  setMonth(month, date) {
    this.#time;
    const n = arguments.length, a = +month, t = this.#time;
    return this.#time = Date.#here(t, 1, n, a, n > 1 ? +date : 0, 0, 0);
  }
  setUTCMonth(month, date) {
    this.#time;
    const n = arguments.length, a = +month, t = this.#time;
    return this.#time = Date.#there(t, 1, n, a, n > 1 ? +date : 0, 0, 0);
  }
  setDate(date) {
    this.#time;
    const a = +date, t = this.#time;
    return this.#time = Date.#here(t, 2, 1, a, 0, 0, 0);
  }
  setUTCDate(date) {
    this.#time;
    const a = +date, t = this.#time;
    return this.#time = Date.#there(t, 2, 1, a, 0, 0, 0);
  }
  setHours(hours, minutes, seconds, ms) {
    this.#time;
    const n = arguments.length, a = +hours, t = this.#time;
    return this.#time = Date.#here(t, 3, n, a, n > 1 ? +minutes : 0, n > 2 ? +seconds : 0, n > 3 ? +ms : 0);
  }
  setUTCHours(hours, minutes, seconds, ms) {
    this.#time;
    const n = arguments.length, a = +hours, b = n > 1 ? +minutes : 0, c = n > 2 ? +seconds : 0, d = n > 3 ? +ms : 0;
    return this.#time = Date.#there(this.#time, 3, n, a, b, c, d);
  }
  setMinutes(minutes, seconds, ms) {
    this.#time;
    const n = arguments.length, a = +minutes, t = this.#time;
    return this.#time = Date.#here(t, 4, n, a, n > 1 ? +seconds : 0, n > 2 ? +ms : 0, 0);
  }
  setUTCMinutes(minutes, seconds, ms) {
    this.#time;
    const n = arguments.length, a = +minutes, t = this.#time;
    return this.#time = Date.#there(t, 4, n, a, n > 1 ? +seconds : 0, n > 2 ? +ms : 0, 0);
  }
  setSeconds(seconds, ms) {
    this.#time;
    const n = arguments.length, a = +seconds, t = this.#time;
    return this.#time = Date.#here(t, 5, n, a, n > 1 ? +ms : 0, 0, 0);
  }
  setUTCSeconds(seconds, ms) {
    this.#time;
    const n = arguments.length, a = +seconds, t = this.#time;
    return this.#time = Date.#there(t, 5, n, a, n > 1 ? +ms : 0, 0, 0);
  }
  setMilliseconds(ms) {
    this.#time;
    const a = +ms, t = this.#time;
    return this.#time = Date.#here(t, 6, 1, a, 0, 0, 0);
  }
  setUTCMilliseconds(ms) {
    this.#time;
    const a = +ms, t = this.#time;
    return this.#time = Date.#there(t, 6, 1, a, 0, 0, 0);
  }
  setFullYear(year, month, date) {
    this.#time;
    const n = arguments.length, a = +year, t = this.#time;
    return this.#time = $$dateUTC($$dateWith(t === t ? $$dateLocal(t) : 0, 0, n, a, n > 1 ? +month : 0, n > 2 ? +date : 0, 0));
  }
  setUTCFullYear(year, month, date) {
    this.#time;
    const n = arguments.length, a = +year, t = this.#time;
    return this.#time = $$dateClip($$dateWith(t === t ? t : 0, 0, n, a, n > 1 ? +month : 0, n > 2 ? +date : 0, 0));
  }
  setYear(year) {
    this.#time;
    const a = +year, y = $$Math.trunc(a), t = this.#time;
    return this.#time = $$dateUTC($$dateWith(t === t ? $$dateLocal(t) : 0, 0, 1, y >= 0 && y <= 99 ? 1900 + y : a, 0, 0, 0));
  }
  toString() { return $$dateText(this.#time, 0); }
  toDateString() { return $$dateText(this.#time, 1); }
  toTimeString() { return $$dateText(this.#time, 2); }
  toUTCString() { return $$dateText(this.#time, 3); }
  toGMTString() { return $$dateText(this.#time, 3); }
  toISOString() {
    const t = this.#time;
    if (t !== t) throw new $$RangeError("Invalid time value");
    return $$dateText(t, 4);
  }
  toJSON(key) {
    if (this === undefined || this === null) throw new $$TypeError("Cannot convert undefined or null to object");
    const t = $$value(this, true);
    if (typeof t === "number" && t - t !== 0) return null;
    if (typeof this.toISOString !== "function") throw new $$TypeError("toISOString is not a function");
    return this.toISOString();
  }
  toLocaleString() { return $$unsupported("`Date.prototype.toLocaleString`"); }
  toLocaleDateString() { return $$unsupported("`Date.prototype.toLocaleDateString`"); }
  toLocaleTimeString() { return $$unsupported("`Date.prototype.toLocaleTimeString`"); }
}
