class $$baseMap {
  #held = new $$Map();
  constructor(iterable = undefined) {
    if (iterable !== undefined && iterable !== null) for (const pair of iterable) {
      if (typeof pair !== "object" && typeof pair !== "function" || pair === null) throw new $$TypeError(`Iterator value ${$$String(pair)} is not an entry object`);
      this.set(pair[0], pair[1]);
    }
  }
  static groupBy(items, callbackfn) { return $$Map.groupBy(items, callbackfn); }
  get size() { return this.#held.size; }
  get(key) { return this.#held.get(key); }
  set(key, value) { this.#held.set(key, value); return this; }
  has(key) { return this.#held.has(key); }
  delete(key) { return this.#held.delete(key); }
  clear() { this.#held.clear(); }
  entries() { return this.#held.entries(); }
  forEach(callbackfn, self = undefined) {
    const held = this.#held;
    // The built-in one says what is wrong.
    if (typeof callbackfn !== "function") held.forEach(callbackfn);
    for (const [key, value] of held) callbackfn.call(self, value, key, this);
  }
  keys() { return this.#held.keys(); }
  values() { return this.#held.values(); }
  [$$Symbol.iterator]() { return this.#held.entries(); }
}
