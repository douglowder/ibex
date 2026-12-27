// The `d` flag of patterns.
// D flag literal.
{
  const m = /a(?<x>b)?(c)/d.exec("zzabc"); console.log(m.indices, m.indices.groups); console.log(m.indices[1], m.indices.groups.x);
}
// D flag match.
{
  const m = "zzabc".match(/a(?<x>b)?(c)/d); console.log(m.indices[0], m.indices[2]);
}
// D flag g matchAll.
{
  for (const m of "abcab".matchAll(/a(b)/dg)) console.log(m.index, m.indices[1][0], m.indices[1][1]);
}
// D run time.
{
  const f = ["d", "g"].join(""); const r = new RegExp("b", f); const m = r.exec("abc"); console.log(m.indices[0].join(), r.hasIndices);
}
// D printed.
{
  console.log(/b/d.exec("abc"));
}
// Indices groups.
{
  const mm = /(?<y>\d{4})-(?<m>\d\d)?/d.exec("on 2020-"); console.log(mm.indices.groups.y, mm.indices.groups.m, mm.indices.groups.y[0] + 1);
}
