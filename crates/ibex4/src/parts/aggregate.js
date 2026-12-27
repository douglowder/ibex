class AggregateError extends $$Error {
  constructor(errors, message = undefined, options = undefined) {
    super(message, options);
    const list = [...errors];
    $$Object.defineProperty(this, "errors", { value: list, writable: true, enumerable: false, configurable: true });
  }
}
$$Object.defineProperty(AggregateError.prototype, "name", { value: "AggregateError", writable: true, enumerable: false, configurable: true });
function $$any(items) {
  return new $$Promise((resolve, reject) => {
    const errors = [], none = () => reject(new AggregateError(errors, "All promises were rejected"));
    let all = 0, failed = 0;
    for (const x of items) {
      const at = all++;
      errors.push(undefined);
      $$Promise.resolve(x).then(resolve, (e) => {
        errors[at] = e;
        if (++failed === all) none();
      });
    }
    if (all === 0) none();
  });
}
