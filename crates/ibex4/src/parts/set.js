class $$baseSet {
  #held = new $$Set();
  constructor(iterable = undefined) {
    if (iterable !== undefined && iterable !== null) for (const value of iterable) this.add(value);
  }
  get size() { return this.#held.size; }
  has(value) { return this.#held.has(value); }
  add(value) { this.#held.add(value); return this; }
  delete(value) { return this.#held.delete(value); }
  clear() { this.#held.clear(); }
  entries() { return this.#held.entries(); }
  forEach(callbackfn, self = undefined) {
    const held = this.#held;
    if (typeof callbackfn !== "function") held.forEach(callbackfn);
    for (const value of held) callbackfn.call(self, value, value, this);
  }
  keys() { return this.#held.values(); }
  values() { return this.#held.values(); }
  [$$Symbol.iterator]() { return this.#held.values(); }
}
