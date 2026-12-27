class $$baseWeakSet {
  #held = new $$WeakSet();
  constructor(iterable = undefined) {
    if (iterable !== undefined && iterable !== null) for (const value of iterable) this.add(value);
  }
  delete(value) { return this.#held.delete(value); }
  has(value) { return this.#held.has(value); }
  add(value) { this.#held.add(value); return this; }
}
