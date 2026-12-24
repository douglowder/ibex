function $replaceN(s, re, f) {
  const all = re.global;
  let at = 0;
  if (all) re.lastIndex = 0;
  else if (re.sticky) at = Math.max(Math.trunc(Number(re.lastIndex)) || 0, 0);
  let out = "";
  let from = 0;
  while (at <= s.length && $$find(re, s, at, /* count */)) {
    const a = $$start(re, 0);
    const b = $$end(re, 0, a);
    /* places */
    out += s.slice(from, a);
    out += String(f(s.slice(a, b), /* groups */ a, s));
    from = b;
    if (!all) {
      if (re.sticky) re.lastIndex = b;
      return out + s.slice(b);
    }
    at = a < b ? b : (re.unicode || re.unicodeSets) && s.codePointAt(b) > 65535 ? b + 2 : b + 1;
  }
  if (!all && re.sticky) re.lastIndex = 0;
  return out + s.slice(from);
}
