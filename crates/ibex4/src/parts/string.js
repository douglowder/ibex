class $$baseString {
  #held;
  constructor(value = undefined) { this.#held = arguments.length === 0 ? "" : `${value}`; }
  get length() { return this.#held.length; }
  at(index) { return this.#held.at(index); }
  charAt(pos) { return this.#held.charAt(pos); }
  charCodeAt(pos) { return this.#held.charCodeAt(pos); }
  codePointAt(pos) { return this.#held.codePointAt(pos); }
  concat(...strings) { let all = this.#held; for (const s of strings) all += `${s}`; return all; }
  endsWith(searchString, endPosition = undefined) { return this.#held.endsWith(searchString, endPosition); }
  includes(searchString, position = undefined) { return this.#held.includes(searchString, position); }
  indexOf(searchString, position = undefined) { return this.#held.indexOf(searchString, position); }
  lastIndexOf(searchString, position = undefined) { return this.#held.lastIndexOf(searchString, position); }
  localeCompare(that, locales = undefined, options = undefined) { return this.#held.localeCompare(that, locales, options); }
  match(regexp) { return this.#held.match(regexp); }
  matchAll(regexp) { return this.#held.matchAll(regexp); }
  normalize(form = undefined) { return this.#held.normalize(form); }
  padEnd(maxLength, fillString = undefined) { return this.#held.padEnd(maxLength, fillString); }
  padStart(maxLength, fillString = undefined) { return this.#held.padStart(maxLength, fillString); }
  repeat(count) { return this.#held.repeat(count); }
  replace(searchValue, replaceValue) { return this.#held.replace(searchValue, replaceValue); }
  replaceAll(searchValue, replaceValue) { return this.#held.replaceAll(searchValue, replaceValue); }
  search(regexp) { return this.#held.search(regexp); }
  slice(start, end) { return this.#held.slice(start, end); }
  split(separator, limit) { return this.#held.split(separator, limit); }
  startsWith(searchString, position = undefined) { return this.#held.startsWith(searchString, position); }
  substr(start, length) { return this.#held.substr(start, length); }
  substring(start, end) { return this.#held.substring(start, end); }
  toLowerCase() { return this.#held.toLowerCase(); }
  toString() { return this.#held; }
  toUpperCase() { return this.#held.toUpperCase(); }
  trim() { return this.#held.trim(); }
  trimEnd() { return this.#held.trimEnd(); }
  trimStart() { return this.#held.trimStart(); }
  valueOf() { return this.#held; }
  [$$Symbol.iterator]() { return this.#held[$$Symbol.iterator](); }
}
