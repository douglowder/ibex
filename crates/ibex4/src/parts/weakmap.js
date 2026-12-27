class $$baseWeakMap {
  #held = new $$WeakMap();
  constructor(iterable = undefined) {
    if (iterable !== undefined && iterable !== null) for (const pair of iterable) {
      if (typeof pair !== "object" && typeof pair !== "function" || pair === null) throw new $$TypeError(`Iterator value ${$$String(pair)} is not an entry object`);
      this.set(pair[0], pair[1]);
    }
  }
  delete(key) { return this.#held.delete(key); }
  get(key) { return this.#held.get(key); }
  set(key, value) { this.#held.set(key, value); return this; }
  has(key) { return this.#held.has(key); }
}
