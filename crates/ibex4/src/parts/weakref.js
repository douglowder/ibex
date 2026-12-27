class WeakRef {
  #target;
  constructor(target) {
    if ((typeof target !== "object" || target === null) && typeof target !== "function" && typeof target !== "symbol") throw new $$TypeError("Invalid value used as weak reference target");
    this.#target = target;
  }
  deref() { return this.#target; }
}
$$Object.defineProperty(WeakRef.prototype, $$Symbol.toStringTag, { value: "WeakRef", configurable: true });
