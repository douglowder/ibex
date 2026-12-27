class FinalizationRegistry {
  #tokens = new $$WeakMap();
  constructor(cleanup) {
    if (typeof cleanup !== "function") throw new $$TypeError("FinalizationRegistry: cleanup must be callable");
  }
  register(target, held, token = undefined) {
    if (target === held) throw new $$TypeError("FinalizationRegistry.prototype.register: target and holdings must not be same");
    if (token !== undefined) this.#tokens.set(token, true);
  }
  unregister(token) { return this.#tokens.delete(token); }
}
$$Object.defineProperty(FinalizationRegistry.prototype, $$Symbol.toStringTag, { value: "FinalizationRegistry", configurable: true });
