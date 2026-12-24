// Time per node of one tree walk, by what the compiler knows about each property read. "STEERED" keeps the
// running sum out of a saved register pair.
#ifdef COPYING
#include "../runtime/copying.h"
#else
#include "../runtime/nonmoving.h"
#endif
// The sweep tree (k6 / k128): {type,start,end,[extras],a,b}. Three lowerings of the same JS walk.
#define F_NODE 2
typedef struct {
  H h;
  ref type;
  int32_t start, end;
  ref a, b;
  int32_t x[3];
} Node; // family layout: shared names get one offset
static JS ref mk(int d, int K, CTX) {
  int32_t p = (lcg() >> 8) % 100000;
  if (d == 0) {
    Node *n = (Node *)bump(vm, 24);
    n->h = (H){F_NODE << 16 | 0, 0};
    n->type = 8;
    n->start = p;
    n->end = p + 3;
    return REF(n);
  }
  int k = p % K;
  ref a = mk(d - 1, K, vm);
  ref b = mk(d - 1, K, vm);
  int ex = k % 4;
  Node *n = (Node *)bump(vm, al8(28 + 4 * ex));
  n->h = (H){F_NODE << 16 | (k + 1), 0};
  n->type = 16 + 8 * k;
  n->start = p;
  n->end = p + k + 2;
  n->a = a;
  n->b = b;
  for (int i = 0; i < ex; i++)
    n->x[i] = i;
  return REF(n);
}
static __attribute__((noinline, cold)) JS int32_t bail(CTX, ERR) {
  *err = (void *)2;
  return 0;
}
#define ADD(x, y)                                                                                            \
  ({                                                                                                         \
    int32_t z_;                                                                                              \
    if (UNLIKELY(__builtin_add_overflow(x, y, &z_)))                                                         \
      return bail(vm, err);                                                                                  \
    z_;                                                                                                      \
  })
#define SUB(x, y)                                                                                            \
  ({                                                                                                         \
    int32_t z_;                                                                                              \
    if (UNLIKELY(__builtin_sub_overflow(x, y, &z_)))                                                         \
      return bail(vm, err);                                                                                  \
    z_;                                                                                                      \
  })
// (a) layout proven: no test at all. The type switch reads the variant from the header.
static JS __attribute__((noinline)) int32_t w_proven(ref r, CTX, ERR) {
  STACKCHK();
  Node *n = P(Node, r);
  int32_t s = SUB(n->end, n->start);
  if ((uint16_t)n->h.shape == 0)
    return s;
  int32_t x = w_proven(n->a, vm, err);
  if (UNLIKELY(*err))
    return 0;
  s = ADD(s, x);
  x = w_proven(n->b, vm, err);
  if (UNLIKELY(*err))
    return 0;
  return ADD(s, x);
}
// (b) proof lost: one compare of the family half-word, repeated after every call because a callee could
// change the object
static JS __attribute__((noinline)) int32_t w_family(ref r, CTX, ERR) {
  STACKCHK();
  Node *n = P(Node, r);
  uint32_t sh = n->h.shape;
  if (UNLIKELY((sh >> 16) != F_NODE))
    return bail(vm, err);
  int32_t s = SUB(n->end, n->start);
  if ((uint16_t)sh == 0)
    return s;
  int32_t x = w_family(n->a, vm, err);
  if (UNLIKELY(*err))
    return 0;
  s = ADD(s, x);
  if (UNLIKELY((n->h.shape >> 16) != F_NODE))
    return bail(vm, err);
  x = w_family(n->b, vm, err);
  if (UNLIKELY(*err))
    return 0;
  return ADD(s, x);
}
// (c) nothing known: per-site inline cache {shape,offset}, then a shared (shape,name) table
typedef struct {
  uint32_t shape, off;
} IC;
static IC ics[8];
static struct {
  uint32_t shape, name, off;
} shared_tab[4096];
static COLD uint32_t ic_miss(VM *vm, uint32_t sh, uint32_t name, IC *ic) {
  uint32_t h = (sh * 31u + name * 2654435761u) >> 20;
  if (shared_tab[h].shape == sh && shared_tab[h].name == name) {
    *ic = (IC){sh, shared_tab[h].off};
    return shared_tab[h].off;
  }
  uint32_t off = name == 0 ? 8 : name == 1 ? 12 : name == 2 ? 16 : name == 3 ? 20 : 24;
  shared_tab[h].shape = sh;
  shared_tab[h].name = name;
  shared_tab[h].off = off;
  *ic = (IC){sh, off};
  return off;
}
static inline __attribute__((always_inline)) uint32_t get(VM *vm, Node *n, int site, int name) {
  uint32_t sh = n->h.shape;
  IC *ic = &ics[site];
  uint32_t off = LIKELY(ic->shape == sh) ? ic->off : ic_miss(vm, sh, name, ic);
  return *(uint32_t *)((uint8_t *)n + off);
}
static JS __attribute__((noinline)) int32_t w_ic(ref r, CTX, ERR) {
  STACKCHK();
  Node *n = P(Node, r);
  int32_t s = SUB((int32_t)get(vm, n, 0, 2), (int32_t)get(vm, n, 1, 1));
  if (get(vm, n, 2, 0) == 8)
    return s;
  int32_t x = w_ic(get(vm, n, 3, 3), vm, err);
  if (UNLIKELY(*err))
    return 0;
  s = ADD(s, x);
  x = w_ic(get(vm, n, 4, 4), vm, err);
  if (UNLIKELY(*err))
    return 0;
  return ADD(s, x);
}
// (a') and (b') with the callee's leaf test inlined into the caller, as Bun does (one level of recursion
// inlining)
#define KID(f, G, c)                                                                                         \
  ({                                                                                                         \
    Node *k_ = P(Node, (c));                                                                                 \
    G(k_) int32_t v_;                                                                                        \
    if ((uint16_t)k_->h.shape == 0)                                                                          \
      v_ = SUB(k_->end, k_->start);                                                                          \
    else {                                                                                                   \
      v_ = f((c), vm, err);                                                                                  \
      if (UNLIKELY(*err))                                                                                    \
        return 0;                                                                                            \
    }                                                                                                        \
    v_;                                                                                                      \
  })
#define NOG(n)
#define FG(n)                                                                                                \
  if (UNLIKELY(((n)->h.shape >> 16) != F_NODE))                                                              \
    return bail(vm, err);
static JS __attribute__((noinline)) int32_t w_proven_i(ref r, CTX, ERR) {
  STACKCHK();
  Node *n = P(Node, r);
  int32_t s = SUB(n->end, n->start);
  if ((uint16_t)n->h.shape == 0)
    return s;
  s = ADD(s, KID(w_proven_i, NOG, n->a));
  return ADD(s, KID(w_proven_i, NOG, n->b));
}
static JS __attribute__((noinline)) int32_t w_family_i(ref r, CTX, ERR) {
  STACKCHK();
  Node *n = P(Node, r);
  FG(n) int32_t s = SUB(n->end, n->start);
  if ((uint16_t)n->h.shape == 0)
    return s;
  s = ADD(s, KID(w_family_i, FG, n->a));
  FG(n) return ADD(s, KID(w_family_i, FG, n->b));
}
// (d) nothing known about the receiver: every NAME has one home word program-wide; the shape descriptor
// confirms it
static uint16_t names_at[NSH][16]; // indexed by variant here; a real table is indexed by shape id
static COLD uint32_t home_miss(VM *vm, uint32_t sh, uint32_t name) {
  return *(uint32_t *)0 + sh + name + (uint32_t)(uintptr_t)vm;
}
#define HOME(n, name, word)                                                                                  \
  ({                                                                                                         \
    uint32_t sh_ = (n)->h.shape;                                                                             \
    LIKELY(names_at[sh_ & 0xffff][word] == (name)) ? ((uint32_t *)(n))[word] : home_miss(vm, sh_, name);     \
  })
static JS __attribute__((noinline)) int32_t w_home(ref r, CTX, ERR) {
  STACKCHK();
  Node *n = P(Node, r);
  int32_t s = SUB((int32_t)HOME(n, 103, 4), (int32_t)HOME(n, 102, 3));
  if (HOME(n, 101, 2) == 8)
    return s;
  int32_t x = w_home(HOME(n, 104, 5), vm, err);
  if (UNLIKELY(*err))
    return 0;
  s = ADD(s, x);
  x = w_home(HOME(n, 105, 6), vm, err);
  if (UNLIKELY(*err))
    return 0;
  return ADD(s, x);
}
// the same reads with the running sum kept in its own stack slot
#define REC(f, c)                                                                                            \
  ({                                                                                                         \
    slot = s;                                                                                                \
    int32_t x_ = f((c), vm, err);                                                                            \
    if (UNLIKELY(*err))                                                                                      \
      return 0;                                                                                              \
    s = slot;                                                                                                \
    x_;                                                                                                      \
  })
static JS __attribute__((noinline)) int32_t s_proven(ref r, CTX, ERR) {
  volatile int32_t slot;
  STACKCHK();
  Node *n = P(Node, r);
  int32_t s = SUB(n->end, n->start);
  if ((uint16_t)n->h.shape == 0)
    return s;
  int32_t x = REC(s_proven, n->a);
  s = ADD(s, x);
  x = REC(s_proven, n->b);
  return ADD(s, x);
}
static JS __attribute__((noinline)) int32_t s_family(ref r, CTX, ERR) {
  volatile int32_t slot;
  STACKCHK();
  Node *n = P(Node, r);
  uint32_t sh = n->h.shape;
  if (UNLIKELY((sh >> 16) != F_NODE))
    return bail(vm, err);
  int32_t s = SUB(n->end, n->start);
  if ((uint16_t)sh == 0)
    return s;
  int32_t x = REC(s_family, n->a);
  s = ADD(s, x);
  if (UNLIKELY((n->h.shape >> 16) != F_NODE))
    return bail(vm, err);
  x = REC(s_family, n->b);
  return ADD(s, x);
}
static JS __attribute__((noinline)) int32_t s_home(ref r, CTX, ERR) {
  volatile int32_t slot;
  STACKCHK();
  Node *n = P(Node, r);
  int32_t s = SUB((int32_t)HOME(n, 103, 4), (int32_t)HOME(n, 102, 3));
  if (HOME(n, 101, 2) == 8)
    return s;
  int32_t x = REC(s_home, HOME(n, 104, 5));
  s = ADD(s, x);
  x = REC(s_home, HOME(n, 105, 6));
  return ADD(s, x);
}
static JS __attribute__((noinline)) int32_t s_ic(ref r, CTX, ERR) {
  volatile int32_t slot;
  STACKCHK();
  Node *n = P(Node, r);
  int32_t s = SUB((int32_t)get(vm, n, 0, 2), (int32_t)get(vm, n, 1, 1));
  if (get(vm, n, 2, 0) == 8)
    return s;
  int32_t x = REC(s_ic, get(vm, n, 3, 3));
  s = ADD(s, x);
  x = REC(s_ic, get(vm, n, 4, 4));
  return ADD(s, x);
}
#define LOOP(f)                                                                                              \
  ({                                                                                                         \
    double c = 0;                                                                                            \
    for (int i = 0; i < 50; i++) {                                                                           \
      if (UNLIKELY(vm->poll))                                                                                \
        abort();                                                                                             \
      void *e = 0;                                                                                           \
      int32_t v = f(TREE, vm, &e);                                                                           \
      if (e)                                                                                                 \
        abort();                                                                                             \
      c += v;                                                                                                \
    }                                                                                                        \
    c;                                                                                                       \
  })
int main(void) {
  VM *vm = boot();
  static ref TREE;
  roots[nroots++] = &TREE;
  int Ks[] = {6, 128};
  for (int i = 0; i < 129; i++)
    defshape(F_NODE << 16 | i, K_OBJ, i ? al8(28 + 4 * ((i - 1) % 4)) : 24, i ? (1u << 5 | 1u << 6) : 0);
  for (int i = 0; i < 129; i++) {
    names_at[i][2] = 101;
    names_at[i][3] = 102;
    names_at[i][4] = 103;
    if (i) {
      names_at[i][5] = 104;
      names_at[i][6] = 105;
    }
  }
  for (int q = 0; q < 2; q++) {
    seed = 99;
    TREE = mk(10, Ks[q], vm);
    collect(vm, 1);
    printf("-- %d kinds, ns per node\n", Ks[q]);
    BENCH("proven", 40, 8, LOOP(w_proven), 1e6 / (50 * 2047.0));
    BENCH("family guard", 40, 8, LOOP(w_family), 1e6 / (50 * 2047.0));
    BENCH("proven, inlined", 40, 8, LOOP(w_proven_i), 1e6 / (50 * 2047.0));
    BENCH("family, inlined", 40, 8, LOOP(w_family_i), 1e6 / (50 * 2047.0));
    BENCH("home slot, no proof", 40, 8, LOOP(w_home), 1e6 / (50 * 2047.0));
    BENCH("STEERED proven", 40, 8, LOOP(s_proven), 1e6 / (50 * 2047.0));
    BENCH("STEERED family", 40, 8, LOOP(s_family), 1e6 / (50 * 2047.0));
    BENCH("STEERED home, no proof", 40, 8, LOOP(s_home), 1e6 / (50 * 2047.0));
    BENCH("STEERED site cache", 40, 8, LOOP(s_ic), 1e6 / (50 * 2047.0));
    BENCH("site cache + table", 40, 8, LOOP(w_ic), 1e6 / (50 * 2047.0));
  }
}
