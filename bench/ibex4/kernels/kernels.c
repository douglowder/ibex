// Six kernels as a good compiler could emit them. JavaScript versions: kernels.mjs. -DCOPYING selects the
// copying collector.
#ifdef COPYING
#include "../runtime/copying.h"
#else
#include "../runtime/nonmoving.h"
#endif
#pragma STDC FP_CONTRACT OFF
#define NI __attribute__((noinline))
#define F_PT 3
#define F_TREE 4
#define F_AST 5
#define F_SHAPE 6
#define F_ARR 7
typedef struct {
  H h;
  uint32_t len;
  ref store;
} Arr; // JS array: header, length, storage
typedef struct {
  H h;
  double x, y;
  int32_t z, pad;
} Rec; // {x,y,z}: 32 bytes
typedef struct {
  H h;
  ref l, r;
  int32_t v, pad;
} Tree; // {left,right,v}: 24 bytes
static JS NI __attribute__((cold)) double dbail(CTX, ERR) {
  *err = (void *)2;
  return 0;
}
#define GUARD(n, F)                                                                                          \
  do {                                                                                                       \
    if (UNLIKELY(((n)->h.shape >> 16) != (F)))                                                               \
      return dbail(vm, err);                                                                                 \
  } while (0)
#define CHK()                                                                                                \
  do {                                                                                                       \
    if (UNLIKELY(*err))                                                                                      \
      return 0;                                                                                              \
  } while (0)
#define DSTACK()                                                                                             \
  do {                                                                                                       \
    if (UNLIKELY((char *)__builtin_frame_address(0) < vm->stack_limit))                                      \
      return dbail(vm, err);                                                                                 \
  } while (0)
#define POLL()                                                                                               \
  do {                                                                                                       \
    if (UNLIKELY(__atomic_load_n(&vm->poll, __ATOMIC_RELAXED)))                                              \
      return dbail(vm, err);                                                                                 \
  } while (0)
static ref newarr(VM *vm, uint32_t n, const ref *e) {
  ref ek[8];
  for (uint32_t i = 0; i < n; i++)
    ek[i] = e[i];
  RefArr *s = (RefArr *)bump(vm, al8(16 + 4 * n));
  s->h = (H){SH_REFARR, 0};
  s->len = n;
  for (uint32_t i = 0; i < n; i++)
    s->e[i] = ek[i];
  Arr *a = (Arr *)bump(vm, 16);
  a->h = (H){F_ARR << 16 | 0, 0};
  a->len = n;
  a->store = REF(s);
  return REF(a);
}
static ref bigarr(VM *vm, uint32_t n) {
  ref s = old_alloc(vm, 16 + 4 * n), a = old_alloc(vm, 16);
  RefArr *S = P(RefArr, s);
  S->h = (H){SH_REFARR, 0};
  S->len = n;
  memset(S->e, 0, 4 * n);
  *P(Arr, a) = (Arr){{F_ARR << 16, 0}, n, s};
  return a;
}
static ref mkstr(VM *vm, char c, int v) {
  char b[16];
  int n = 0;
  char t[12];
  int k = 0;
  do
    t[k++] = '0' + v % 10, v /= 10;
  while (v);
  b[n++] = c;
  while (k)
    b[n++] = t[--k];
  Str *s = (Str *)bump(vm, 24 + al8(n));
  s->h = (H){SH_STR, 0};
  s->len = n;
  s->hash = 0;
  s->atom = 0;
  *(uint64_t *)(s->b + al8(n) - 8) = 0;
  memcpy(s->b, b, n);
  return REF(s);
}
// 2. alloc -----------------------------------------------------------------
static ref RING;
static JS NI double k_alloc(int n, CTX, ERR) {
  double s = 0;
  for (int i = 0; i < n; i++) {
    POLL();
    Arr *ring = P(Arr, RING);
    uint32_t ix = i & 1023;
    if (UNLIKELY(ix >= ring->len))
      return dbail(vm, err);
    Rec *o = P(Rec, P(RefArr, ring->store)->e[ix]);
    GUARD(o, F_PT);
    s += o->x + (double)o->z;
    Rec *q = (Rec *)bump(vm, 32);
    q->h = (H){F_PT << 16 | 1, 0};
    q->x = i * 0.5 + 0.25;
    q->y = i * 0.25;
    q->z = i;
    ring = P(Arr, RING);
    RefArr *st = P(RefArr, ring->store);
    st->e[ix] = REF(q);
    barrier(vm, REF(st), REF(q));
  }
  return s;
}
// 3. trees -----------------------------------------------------------------
static JS NI ref mktree(int d, CTX, ERR) {
  DSTACK();
  ref l = 0, r = 0;
  if (d) {
    l = mktree(d - 1, vm, err);
    CHK();
    r = mktree(d - 1, vm, err);
    CHK();
  }
  Tree *t = (Tree *)bump(vm, 24);
  t->h = (H){F_TREE << 16 | 1, 0};
  t->l = l;
  t->r = r;
  t->v = d ? d : 1;
  return REF(t);
}
static inline __attribute__((always_inline)) ref mkleaf(VM *vm) {
  Tree *t = (Tree *)bump(vm, 24);
  t->h = (H){F_TREE << 16 | 1, 0};
  t->l = 0;
  t->r = 0;
  t->v = 1;
  return REF(t);
}
static JS NI ref mktree_i(int d, CTX, ERR) {
  DSTACK();
  if (d == 0)
    return mkleaf(vm);
  ref l, r;
  if (d == 1) {
    l = mkleaf(vm);
    r = mkleaf(vm);
  } else {
    l = mktree_i(d - 1, vm, err);
    CHK();
    r = mktree_i(d - 1, vm, err);
    CHK();
  }
  Tree *t = (Tree *)bump(vm, 24);
  t->h = (H){F_TREE << 16 | 1, 0};
  t->l = l;
  t->r = r;
  t->v = d;
  return REF(t);
}
static JS NI double sumtree(ref r, CTX, ERR) {
  if (!r)
    return 0;
  DSTACK();
  Tree *t = P(Tree, r);
  GUARD(t, F_TREE);
  double s = t->v;
  ref l = t->l;
  double a = l ? sumtree(l, vm, err) : 0;
  CHK();
  s += a;
  GUARD(t, F_TREE);
  ref q = t->r;
  a = q ? sumtree(q, vm, err) : 0;
  CHK();
  return s + a;
}
static ref KEEP;
static JS NI double k_trees_i(int n, CTX, ERR) {
  double s = 0;
  for (int i = 0; i < n; i++) {
    POLL();
    ref t = mktree_i(10, vm, err);
    CHK();
    double a = sumtree(t, vm, err);
    CHK();
    s += a;
  }
  return s + P(Tree, KEEP)->v;
}
static JS NI double k_trees(int n, CTX, ERR) {
  double s = 0;
  for (int i = 0; i < n; i++) {
    POLL();
    ref t = mktree(10, vm, err);
    CHK();
    double a = sumtree(t, vm, err);
    CHK();
    s += a;
  }
  return s + P(Tree, KEEP)->v;
}
// 4. ast -------------------------------------------------------------------
enum { A_PROG, A_BLOCK, A_IF, A_CALL, A_MEMBER, A_IDENT, A_NUM, A_STR, A_BIN, A_RET, A_FUNC, A_ARRAY };
typedef struct {
  H h;
  ref type;
  int32_t start, end;
  ref c0;
  union {
    struct {
      ref c1, c2;
    };
    double num;
  };
} Ast; // 32 bytes at most
static ref AST_;
static int g_id;
static const uint8_t asz[] = {24, 24, 32, 32, 32, 24, 32, 32, 32, 24, 32, 24};
static const uint32_t arefs[] = {1u << 5, 1u << 5, 7u << 5, 3u << 5, 3u << 5, 1u << 5,
                                 0,       1u << 5, 6u << 5, 1u << 5, 7u << 5, 1u << 5};
static Ast *nn(VM *vm, int k, int p, int e) {
  Ast *n = (Ast *)bump(vm, asz[k]);
  n->h = (H){F_AST << 16 | k, 0};
  n->type = 8 * (k + 1);
  n->start = p;
  n->end = e;
  return n;
}
static JS NI ref mknode(int d, CTX) {
  int p = lcg() % 1000;
  ref a = 0, b = 0, c = 0;
  Ast *n;
  if (d == 0) {
    int k = p % 3;
    if (k == 0) {
      a = mkstr(vm, 'v', p % 50);
      n = nn(vm, A_IDENT, p, p + 3);
      n->c0 = a;
      return REF(n);
    }
    if (k == 1) {
      n = nn(vm, A_NUM, p, p + 1);
      n->num = p / 8.0;
      return REF(n);
    }
    a = mkstr(vm, 's', p);
    n = nn(vm, A_STR, p, p + 2);
    n->c0 = a;
    n->c1 = 0;
    return REF(n);
  }
  switch (p % 8) {
  case 0: {
    ref e[3];
    for (int i = 0; i < 3; i++)
      e[i] = mknode(d - 1, vm);
    a = newarr(vm, 3, e);
    n = nn(vm, A_BLOCK, p, p + 9);
    n->c0 = a;
    break;
  }
  case 1:
    a = mknode(d - 1, vm);
    b = mknode(d - 1, vm);
    c = p % 2 ? mknode(d - 1, vm) : 0;
    n = nn(vm, A_IF, p, p + 9);
    n->c0 = a;
    n->c1 = b;
    n->c2 = c;
    break;
  case 2: {
    a = mknode(d - 1, vm);
    ref e[2] = {0, 0};
    e[0] = mknode(d - 1, vm);
    e[1] = mknode(d - 1, vm);
    b = newarr(vm, 2, e);
    n = nn(vm, A_CALL, p, p + 9);
    n->c0 = a;
    n->c1 = b;
    break;
  }
  case 3:
    a = mknode(d - 1, vm);
    b = mknode(0, vm);
    n = nn(vm, A_MEMBER, p, p + 9);
    n->c0 = a;
    n->c1 = b;
    n->c2 = 0;
    break;
  case 4:
    a = mknode(d - 1, vm);
    b = mknode(d - 1, vm);
    n = nn(vm, A_BIN, p, p + 9);
    n->c0 = 8;
    n->c1 = a;
    n->c2 = b;
    break;
  case 5:
    a = mknode(d - 1, vm);
    n = nn(vm, A_RET, p, p + 9);
    n->c0 = a;
    break;
  case 6: {
    a = mkstr(vm, 'f', p);
    ref e[1] = {0};
    e[0] = mknode(0, vm);
    b = newarr(vm, 1, e);
    c = mknode(d - 1, vm);
    n = nn(vm, A_FUNC, p, p + 9);
    n->c0 = a;
    n->c1 = b;
    n->c2 = c;
    break;
  }
  default: {
    ref e[2] = {0, 0};
    e[0] = mknode(d - 1, vm);
    e[1] = mknode(d - 1, vm);
    a = newarr(vm, 2, e);
    n = nn(vm, A_ARRAY, p, p + 9);
    n->c0 = a;
  }
  }
  return REF(n);
}
static JS double walk(ref r, CTX, ERR);
static JS NI double walklist(ref r, CTX, ERR) {
  DSTACK();
  Arr *a = P(Arr, r);
  GUARD(a, F_ARR);
  double s = 0;
  for (uint32_t i = 0; i < a->len; i++) {
    POLL();
    ref e = P(RefArr, a->store)->e[i];
    if (UNLIKELY(!e))
      return dbail(vm, err);
    double v = walk(e, vm, err);
    CHK();
    s += v;
    if (UNLIKELY((a->h.shape >> 16) != F_ARR))
      return dbail(vm, err);
  }
  return s;
}
#define W(f, x)                                                                                              \
  ({                                                                                                         \
    double v_ = f((x), vm, err);                                                                             \
    CHK();                                                                                                   \
    v_;                                                                                                      \
  })
#define STRLEN(x)                                                                                            \
  ({                                                                                                         \
    Str *s_ = P(Str, (x));                                                                                   \
    if (UNLIKELY(s_->h.shape != SH_STR))                                                                     \
      return dbail(vm, err);                                                                                 \
    (double)s_->len;                                                                                         \
  })
static JS NI double walk(ref r, CTX, ERR) {
  DSTACK();
  Ast *n = P(Ast, r);
  uint32_t sh = n->h.shape;
  if (UNLIKELY((sh >> 16) != F_AST))
    return dbail(vm, err);
  int32_t si;
  if (UNLIKELY(__builtin_sub_overflow(n->end, n->start, &si)))
    return dbail(vm, err);
  double s = si;
  switch (sh & 0xffff) {
  case A_PROG:
  case A_BLOCK:
    return s + W(walklist, n->c0);
  case A_IF:
    s += W(walk, n->c0);
    GUARD(n, F_AST);
    s += W(walk, n->c1);
    GUARD(n, F_AST);
    return s + (n->c2 ? W(walk, n->c2) : 1);
  case A_CALL:
    s += W(walk, n->c0);
    GUARD(n, F_AST);
    return s + W(walklist, n->c1);
  case A_MEMBER:
    s += W(walk, n->c0);
    GUARD(n, F_AST);
    return s + W(walk, n->c1);
  case A_IDENT:
    return s + STRLEN(n->c0);
  case A_NUM:
    return s + n->num;
  case A_STR:
    return s + STRLEN(n->c0);
  case A_BIN:
    s += W(walk, n->c1);
    GUARD(n, F_AST);
    return s + W(walk, n->c2);
  case A_RET:
    return s + W(walk, n->c0);
  case A_FUNC:
    s += W(walklist, n->c1);
    GUARD(n, F_AST);
    return s + W(walk, n->c2);
  case A_ARRAY:
    return s + W(walklist, n->c0);
  }
  return s;
}
static JS NI double k_ast(int reps, CTX, ERR) {
  double s = 0;
  for (int i = 0; i < reps; i++) {
    POLL();
    double v = walk(AST_, vm, err);
    CHK();
    s += v;
  }
  return s;
}
// 7. methods ---------------------------------------------------------------
typedef struct {
  H h;
  double a, b;
} Shp;
static ref SHAPES;
static JS NI double k_methods(int reps, CTX, ERR) {
  double s = 0;
  for (int r = 0; r < reps; r++) {
    POLL();
    for (uint32_t i = 0; i < P(Arr, SHAPES)->len; i++) {
      POLL();
      Shp *o = P(Shp, P(RefArr, P(Arr, SHAPES)->store)->e[i]);
      uint32_t sh = o->h.shape;
      if (UNLIKELY((sh >> 16) != F_SHAPE))
        return dbail(vm, err);
      double v;
      switch (sh & 0xffff) {
      case 0:
        v = 3.25 * o->a * o->a;
        break;
      case 1:
        v = o->a * o->b;
        break;
      default:
        v = 0.5 * o->a * o->b;
      }
      s += v;
    }
  }
  return s;
}

// 6. tokens ----------------------------------------------------------------
static ref SRC;
typedef struct {
  uint32_t hash;
  ref key;
  double v;
} ME;
typedef struct {
  ME e[64];
  int32_t ix[128];
  int n;
} SMap; // insertion-ordered open-addressed map, as Map requires
static inline uint64_t load_tail(const uint8_t *b, uint32_t n) {
  uint64_t w;
  memcpy(&w, b, 8);
  return n >= 8 ? w : w & ((1ull << (8 * n)) - 1);
} // strings are padded to 8, so this read is in bounds
static inline uint32_t hash_bytes(const uint8_t *b, uint32_t n) {
  uint64_t h = n * 0x9E3779B97F4A7C15ull;
  while (n > 8) {
    uint64_t w;
    memcpy(&w, b, 8);
    h = (h ^ w) * 0xD6E8FEB86659FD93ull;
    h ^= h >> 32;
    b += 8;
    n -= 8;
  }
  h = (h ^ load_tail(b, n)) * 0xD6E8FEB86659FD93ull;
  return (uint32_t)(h >> 32) | 1;
}
static inline int same(VM *vm, ref k, const uint8_t *b, uint32_t n) {
  Str *s = P(Str, k);
  if (s->len != n)
    return 0;
  const uint8_t *c = s->b;
  while (n > 8) {
    uint64_t x, y;
    memcpy(&x, b, 8);
    memcpy(&y, c, 8);
    if (x != y)
      return 0;
    b += 8;
    c += 8;
    n -= 8;
  }
  return load_tail(b, n) == load_tail(c, n);
}
static inline int find(VM *vm, SMap *m, uint32_t h, const uint8_t *b, uint32_t n, uint32_t *slot) {
  uint32_t i = h & 127;
  for (;; i = (i + 1) & 127) {
    int e = m->ix[i];
    if (!e) {
      *slot = i;
      return -1;
    }
    if (m->e[e - 1].hash == h && same(vm, m->e[e - 1].key, b, n))
      return e - 1;
  }
}
static ref slice(VM *vm, ref src, uint32_t st, uint32_t n) {
  Str *s = (Str *)bump(vm, 24 + al8(n));
  s->h = (H){SH_STR, 0};
  s->len = n;
  s->hash = 0;
  s->atom = 0;
  *(uint64_t *)(s->b + al8(n) - 8) = 0;
  memcpy(s->b, P(Str, src)->b + st, n);
  return REF(s);
}
#define IS(lit)                                                                                              \
  (n_ == sizeof(lit) - 1 && w_ == load_tail((const uint8_t *)lit "\0\0\0\0\0\0\0\0", sizeof(lit) - 1))
#define TOKENIZE(NAME, BORROW)                                                                               \
  static JS NI double NAME(ref src, CTX, ERR) {                                                              \
    SMap m;                                                                                                  \
    memset(m.ix, 0, sizeof m.ix);                                                                            \
    m.n = 0;                                                                                                 \
    Str *S = P(Str, src);                                                                                    \
    if (UNLIKELY(S->h.shape != SH_STR))                                                                      \
      return dbail(vm, err);                                                                                 \
    uint32_t i = 0, n = S->len;                                                                              \
    int kw = 0;                                                                                              \
    while (i < n) {                                                                                          \
      POLL();                                                                                                \
      uint32_t c = S->b[i];                                                                                  \
      if (c == 32) {                                                                                         \
        i++;                                                                                                 \
        continue;                                                                                            \
      }                                                                                                      \
      if ((c >= 97 && c <= 122) || (c >= 48 && c <= 57)) {                                                   \
        uint32_t st = i;                                                                                     \
        do {                                                                                                 \
          ++i;                                                                                               \
          c = i < n ? S->b[i] : 0;                                                                           \
        } while ((c >= 97 && c <= 122) || (c >= 48 && c <= 57));                                             \
        uint32_t n_ = i - st;                                                                                \
        const uint8_t *b = S->b + st;                                                                        \
        ref w = 0;                                                                                           \
        if (!BORROW) {                                                                                       \
          w = slice(vm, src, st, n_);                                                                        \
          b = P(Str, w)->b;                                                                                  \
        }                                                                                                    \
        uint64_t w_ = load_tail(b, n_);                                                                      \
        if (IS("let") || IS("const") || IS("return") || IS("if") || IS("else"))                              \
          kw++;                                                                                              \
        uint32_t h = hash_bytes(b, n_), sl;                                                                  \
        int e = find(vm, &m, h, b, n_, &sl);                                                                 \
        double v = e < 0 ? 1 : m.e[e].v + 1;                                                                 \
        e = find(vm, &m, h, b, n_, &sl);                                                                     \
        if (e < 0) {                                                                                         \
          if (m.n >= 64)                                                                                     \
            return dbail(vm, err);                                                                           \
          if (!w)                                                                                            \
            w = slice(vm, src, st, n_);                                                                      \
          m.e[m.n] = (ME){h, w, 0};                                                                          \
          m.ix[sl] = ++m.n;                                                                                  \
          e = m.n - 1;                                                                                       \
        }                                                                                                    \
        m.e[e].v = v;                                                                                        \
      } else                                                                                                 \
        i++;                                                                                                 \
    }                                                                                                        \
    double s = kw;                                                                                           \
    for (int j = 0; j < m.n; j++)                                                                            \
      s = (double)((int64_t)(s * 31 + m.e[j].v) % 1000003);                                                  \
    return s;                                                                                                \
  }
TOKENIZE(tok_alloc, 0) TOKENIZE(tok_borrow, 1) static JS NI double k_tok_a(int reps, CTX, ERR) {
  double s = 0;
  for (int i = 0; i < reps; i++) {
    double v = tok_alloc(SRC, vm, err);
    CHK();
    s += v;
  }
  return s;
}
static JS NI double k_tok_b(int reps, CTX, ERR) {
  double s = 0;
  for (int i = 0; i < reps; i++) {
    double v = tok_borrow(SRC, vm, err);
    CHK();
    s += v;
  }
  return s;
}
#define RUN(f, n)                                                                                            \
  ({                                                                                                         \
    void *e = 0;                                                                                             \
    double v = f(n, vm, &e);                                                                                 \
    if (e)                                                                                                   \
      abort();                                                                                               \
    v;                                                                                                       \
  })
static VM *setup(void) {
  VM *vm = boot();
  defshape(F_PT << 16 | 1, K_OBJ, 32, 0);
  defshape(F_TREE << 16 | 1, K_OBJ, 24, 3u << 2);
  defshape(F_ARR << 16, K_OBJ, 16, 1u << 3);
  for (int i = 0; i < 12; i++)
    defshape(F_AST << 16 | i, K_OBJ, asz[i], arefs[i]);
  for (int i = 0; i < 3; i++)
    defshape(F_SHAPE << 16 | i, K_OBJ, i ? 24 : 16, 0);
  roots[nroots++] = &RING;
  roots[nroots++] = &KEEP;
  roots[nroots++] = &AST_;
  roots[nroots++] = &SHAPES;
  roots[nroots++] = &SRC;
  seed = 12345;
  for (int i = 0; i < 2000; i++)
    lcg(); // PTS draws 2 per record
  RING = bigarr(vm, 1024);
  for (int i = 0; i < 1024; i++) {
    ref o = old_alloc(vm, 32);
    *P(Rec, o) = (Rec){{F_PT << 16 | 1, 0}, 0.5, 0.5, 0, 0};
    {
      ref st = P(Arr, RING)->store;
      P(RefArr, st)->e[i] = o;
      barrier(vm, st, o);
    }
  }
  void *e = 0;
  KEEP = mktree(16, vm, &e);
  ref body = bigarr(vm, 40);
  static ref B;
  B = body;
  roots[nroots++] = &B;
  for (int i = 0; i < 40; i++) {
    ref k = mknode(8, vm);
    ref st = P(Arr, B)->store;
    P(RefArr, st)->e[i] = k;
    barrier(vm, st, k);
  }
  Ast *ro = nn(vm, A_PROG, 0, 1000000);
  ro->c0 = B;
  AST_ = REF(ro);
  for (int i = 0; i < 16; i++)
    lcg(); /* SMALL */
  {
    static const char *W[] = {"let",    "const", "return", "foo",  "bar", "items",
                              "length", "value", "if",     "else", "x1",  "y22"};
    static char buf[80000];
    int n = 0;
    for (int i = 0; i < 6000; i++) {
      const char *w = W[lcg() % 12];
      int l = strlen(w);
      memcpy(buf + n, w, l);
      n += l;
      const char *sp = lcg() % 5 == 0 ? " = " : " ";
      l = strlen(sp);
      memcpy(buf + n, sp, l);
      n += l;
    }
    SRC = old_alloc(vm, 24 + al8(n) + 8);
    Str *s = P(Str, SRC);
    s->h = (H){SH_STR, 0};
    s->len = n;
    s->hash = s->atom = 0;
    memcpy(s->b, buf, n);
  }
  SHAPES = bigarr(vm, 1000);
  for (int i = 0; i < 1000; i++) {
    int k = lcg() % 3;
    double a = (lcg() % 100) / 4.0, b = (lcg() % 100) / 8.0;
    ref o = old_alloc(vm, k ? 24 : 16);
    Shp *q = P(Shp, o);
    q->h = (H){F_SHAPE << 16 | k, 0};
    q->a = a;
    if (k)
      q->b = b;
    {
      ref st = P(Arr, SHAPES)->store;
      P(RefArr, st)->e[i] = o;
      barrier(vm, st, o);
    }
  }
  if (!getenv("NOCOLLECT"))
    collect(vm, 1);
  gcs = majors = promoted = 0;
  gc_ms = 0;
  return vm;
}
#ifndef NO_MAIN
int main(void) {
  VM *vm = setup();
  void *e = 0;
  BENCH("alloc", 12, 4, RUN(k_alloc, 400000), 1);
  printf("   gcs %llu, majors %llu, promoted %.1f MB, gc %.2f ms\n", gcs, majors, promoted / 1e6, gc_ms);
  gcs = majors = promoted = 0;
  gc_ms = 0;
  BENCH("trees", 12, 4, RUN(k_trees, 200), 1);
  printf("   gcs %llu, majors %llu, promoted %.1f MB, gc %.2f ms\n", gcs, majors, promoted / 1e6, gc_ms);
  BENCH("trees, leaf inlined", 12, 4, RUN(k_trees_i, 200), 1);
  printf("   gcs %llu, promoted %.1f MB, gc %.2f ms\n", gcs, promoted / 1e6, gc_ms);
  BENCH("ast", 12, 4, RUN(k_ast, 12), 1);
  BENCH("tokens, slices alloc", 12, 4, RUN(k_tok_a, 12), 1);
  BENCH("tokens, borrowed", 12, 4, RUN(k_tok_b, 12), 1);
  BENCH("methods", 12, 4, RUN(k_methods, 1500), 1);
}
#endif
