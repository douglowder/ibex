// How much room is there above LLVM? Same algorithm and same checks: LLVM's code against hand-written
// assembly.
#include "../runtime/copying.h"
#include <libproc.h>
#include <arm_neon.h>
#include <unistd.h>
#pragma STDC FP_CONTRACT OFF
#define NI __attribute__((noinline))
typedef struct {
  uint64_t i, c;
} PC;
static PC pc(void) {
  struct rusage_info_v4 r;
  proc_pid_rusage(getpid(), RUSAGE_INFO_V4, (rusage_info_t *)&r);
  return (PC){r.ri_instructions, r.ri_cycles};
}
static int cmpd(const void *a, const void *b) {
  double x = *(double *)a, y = *(double *)b;
  return x < y ? -1 : x > y;
}
// 60 rounds, first 10 dropped: median ns, and instructions and cycles over the kept rounds
#define RUN(name, expr, units)                                                                               \
  do {                                                                                                       \
    double t[60], k = 0;                                                                                     \
    PC p0 = {0};                                                                                             \
    for (int r = 0; r < 60; r++) {                                                                           \
      if (r == 10)                                                                                           \
        p0 = pc();                                                                                           \
      double a = now_ms();                                                                                   \
      k = (expr);                                                                                            \
      t[r] = now_ms() - a;                                                                                   \
    }                                                                                                        \
    PC p1 = pc();                                                                                            \
    qsort(t + 10, 50, 8, cmpd);                                                                              \
    printf("%-44s %7.3f ns  %6.2f cycles  %6.2f instr   chk=%.0f\n", name, t[35] * 1e6 / (units),            \
           (p1.c - p0.c) / 50.0 / (units), (p1.i - p0.i) / 50.0 / (units), k);                               \
  } while (0)
// ---- 1. recursion ---------------------------------------------------------------------------------
typedef struct {
  H h;
  ref type;
  int32_t start, end;
  ref a, b;
  int32_t x[3];
} Node;
static ref mkn(int d, int K, VM *vm) {
  int32_t p = (lcg() >> 8) % 100000;
  if (d == 0) {
    Node *n = (Node *)bump(vm, 24);
    n->h = (H){2 << 16 | 0, 0};
    n->type = 8;
    n->start = p;
    n->end = p + 3;
    return REF(n);
  }
  int k = p % K;
  ref a = mkn(d - 1, K, vm), b = mkn(d - 1, K, vm);
  int ex = k % 4;
  Node *n = (Node *)bump(vm, al8(28 + 4 * ex));
  n->h = (H){2 << 16 | (k + 1), 0};
  n->type = 16 + 8 * k;
  n->start = p;
  n->end = p + k + 2;
  n->a = a;
  n->b = b;
  for (int i = 0; i < ex; i++)
    n->x[i] = i;
  return REF(n);
}
NI __attribute__((cold)) JS int32_t ibail(CTX, ERR) {
  *err = (void *)2;
  return 0;
}
#define ADD(x, y)                                                                                            \
  ({                                                                                                         \
    int32_t z_;                                                                                              \
    if (UNLIKELY(__builtin_add_overflow(x, y, &z_)))                                                         \
      return ibail(vm, err);                                                                                 \
    z_;                                                                                                      \
  })
#define SUB(x, y)                                                                                            \
  ({                                                                                                         \
    int32_t z_;                                                                                              \
    if (UNLIKELY(__builtin_sub_overflow(x, y, &z_)))                                                         \
      return ibail(vm, err);                                                                                 \
    z_;                                                                                                      \
  })
#define KID(f, arg, c)                                                                                       \
  ({                                                                                                         \
    Node *k_ = P(Node, (c));                                                                                 \
    int32_t v_;                                                                                              \
    if ((uint16_t)k_->h.shape == 0)                                                                          \
      v_ = SUB(k_->end, k_->start);                                                                          \
    else {                                                                                                   \
      v_ = f(arg, vm, err);                                                                                  \
      if (UNLIKELY(*err))                                                                                    \
        return 0;                                                                                            \
    }                                                                                                        \
    v_;                                                                                                      \
  })
static JS NI int32_t w_same(ref r, CTX, ERR) {
  STACKCHK();
  Node *n = P(Node, r);
  int32_t s = SUB(n->end, n->start);
  if ((uint16_t)n->h.shape == 0)
    return s;
  ref c = n->a;
  s = ADD(s, KID(w_same, c, c));
  c = n->b;
  return ADD(s, KID(w_same, c, c));
}
// better algorithm, still LLVM: caller already tested the child, passes its address; guard page instead of a
// stack check
static JS NI int32_t w_in(Node *n, CTX, ERR) {
  int32_t s = SUB(n->end, n->start);
  s = ADD(s, KID(w_in, k_, n->a));
  return ADD(s, KID(w_in, k_, n->b));
}
extern JS int32_t wa_same(ref r, CTX, ERR), wa_best(Node *n, CTX, ERR);
#define WL(call)                                                                                             \
  ({                                                                                                         \
    double c = 0;                                                                                            \
    for (int i = 0; i < 200; i++) {                                                                          \
      void *e = 0;                                                                                           \
      void **err = &e;                                                                                       \
      (void)err;                                                                                             \
      int32_t v = call;                                                                                      \
      if (e)                                                                                                 \
        abort();                                                                                             \
      c += v;                                                                                                \
    }                                                                                                        \
    c;                                                                                                       \
  })
// ---- 2. allocation --------------------------------------------------------------------------------
typedef struct {
  H h;
  ref l, r;
  int32_t v, pad;
} Tree;
typedef struct {
  uint64_t r;
  uint8_t *a;
} RA;
static JS NI __attribute__((cold)) ref slow(CTX, ERR) {
  *err = (void *)3;
  return 0;
}
#define NEWT(L, R, V)                                                                                        \
  ({                                                                                                         \
    uint8_t *p_ = vm->alloc, *e_ = p_ + 24;                                                                  \
    if (UNLIKELY(e_ > vm->limit))                                                                            \
      return slow(vm, err);                                                                                  \
    vm->alloc = e_;                                                                                          \
    Tree *t_ = (Tree *)p_;                                                                                   \
    t_->h = (H){4 << 16 | 1, 0};                                                                             \
    t_->l = (L);                                                                                             \
    t_->r = (R);                                                                                             \
    t_->v = (V);                                                                                             \
    REF(t_);                                                                                                 \
  })
static JS NI ref mk_mem(int d, CTX, ERR) {
  ref l, r;
  if (d == 1) {
    l = NEWT(0, 0, 1);
    r = NEWT(0, 0, 1);
  } else {
    l = mk_mem(d - 1, vm, err);
    if (UNLIKELY(*err))
      return 0;
    r = mk_mem(d - 1, vm, err);
    if (UNLIKELY(*err))
      return 0;
  }
  return NEWT(l, r, d);
}
// allocation pointer passed in and handed back in a register, which plain LLVM IR can express
#define NEWA(L, R, V)                                                                                        \
  ({                                                                                                         \
    uint8_t *p_ = a;                                                                                         \
    a += 24;                                                                                                 \
    if (UNLIKELY(a > vm->limit))                                                                             \
      return (RA){slow(vm, err), a};                                                                         \
    Tree *t_ = (Tree *)p_;                                                                                   \
    t_->h = (H){4 << 16 | 1, 0};                                                                             \
    t_->l = (L);                                                                                             \
    t_->r = (R);                                                                                             \
    t_->v = (V);                                                                                             \
    REF(t_);                                                                                                 \
  })
static JS NI RA mk_thr(int d, uint8_t *a, CTX, ERR) {
  ref l, r;
  if (d == 1) {
    l = NEWA(0, 0, 1);
    r = NEWA(0, 0, 1);
  } else {
    RA q = mk_thr(d - 1, a, vm, err);
    if (UNLIKELY(*err))
      return q;
    l = (ref)q.r;
    q = mk_thr(d - 1, q.a, vm, err);
    if (UNLIKELY(*err))
      return q;
    r = (ref)q.r;
    a = q.a;
  }
  ref t = NEWA(l, r, d);
  return (RA){t, a};
}
extern JS ref ma_best(int d, CTX, ERR);
static double sumt(VM *vm, ref r) {
  if (!r)
    return 0;
  Tree *t = P(Tree, r);
  return t->v + sumt(vm, t->l) + sumt(vm, t->r);
}
#define ML(expr)                                                                                             \
  ({                                                                                                         \
    uint8_t *ka = vm->alloc, *kl = vm->limit;                                                                \
    uint8_t *reg = P(uint8_t, 3200u << 20);                                                                  \
    vm->limit = reg + (1 << 20);                                                                             \
    ref q = 0;                                                                                               \
    for (int i = 0; i < 40; i++) {                                                                           \
      vm->alloc = reg;                                                                                       \
      void *e = 0;                                                                                           \
      q = (expr);                                                                                            \
      if (e)                                                                                                 \
        abort();                                                                                             \
    }                                                                                                        \
    double c = sumt(vm, q);                                                                                  \
    vm->alloc = ka;                                                                                          \
    vm->limit = kl;                                                                                          \
    c;                                                                                                       \
  })
// ---- 3. floating point ----------------------------------------------------------------------------
#define N 96
static double A[N * N] __attribute__((aligned(64))), B[N * N] __attribute__((aligned(64))),
    C[N * N] __attribute__((aligned(64)));
static NI void m_plain(void) {
  for (int i = 0; i < N; i++)
    for (int j = 0; j < N; j++) {
      double s = 0;
      for (int k = 0; k < N; k++)
        s += A[i * N + k] * B[k * N + j];
      C[i * N + j] = s;
    }
}
// what our own optimizer would hand to LLVM: 16 columns at a time as vector IR, every sum still in
// JavaScript's order, no fused multiply-add
static NI void m_vec(void) {
  for (int i = 0; i < N; i++)
    for (int j = 0; j < N; j += 16) {
      float64x2_t s[8];
      for (int q = 0; q < 8; q++)
        s[q] = vdupq_n_f64(0);
      for (int k = 0; k < N; k++) {
        float64x2_t a = vdupq_n_f64(A[i * N + k]);
        const double *b = &B[k * N + j];
        for (int q = 0; q < 8; q++)
          s[q] = vaddq_f64(s[q], vmulq_f64(a, vld1q_f64(b + 2 * q)));
      }
      for (int q = 0; q < 8; q++)
        vst1q_f64(&C[i * N + j + 2 * q], s[q]);
    }
}
extern void mm_best(const double *A, const double *B, double *C);
static double csum(void) {
  double t = 0;
  for (int i = 0; i < N * N; i++)
    t += C[i];
  return t;
}

// steer LLVM: keep the running sum in its own stack slot, so it is never saved as half of a register pair
#define KIDV(c)                                                                                              \
  ({                                                                                                         \
    Node *k_ = P(Node, (c));                                                                                 \
    int32_t v_;                                                                                              \
    if ((uint16_t)k_->h.shape == 0)                                                                          \
      v_ = SUB(k_->end, k_->start);                                                                          \
    else {                                                                                                   \
      slot = s;                                                                                              \
      v_ = w_slot(k_, vm, err);                                                                              \
      if (UNLIKELY(*err))                                                                                    \
        return 0;                                                                                            \
      s = slot;                                                                                              \
    }                                                                                                        \
    v_;                                                                                                      \
  })
static JS NI int32_t w_slot(Node *n, CTX, ERR) {
  volatile int32_t slot;
  int32_t s = SUB(n->end, n->start);
  int32_t v = KIDV(n->a);
  s = ADD(s, v);
  v = KIDV(n->b);
  return ADD(s, v);
}
// steer LLVM: same rules as the prototype (stack check, entry test), sum in its own slot
#define KIDW(c)                                                                                              \
  ({                                                                                                         \
    Node *k_ = P(Node, (c));                                                                                 \
    int32_t v_;                                                                                              \
    if ((uint16_t)k_->h.shape == 0)                                                                          \
      v_ = SUB(k_->end, k_->start);                                                                          \
    else {                                                                                                   \
      slot = s;                                                                                              \
      v_ = w_slot2((c), vm, err);                                                                            \
      if (UNLIKELY(*err))                                                                                    \
        return 0;                                                                                            \
      s = slot;                                                                                              \
    }                                                                                                        \
    v_;                                                                                                      \
  })
static JS NI int32_t w_slot2(ref r, CTX, ERR) {
  volatile int32_t slot;
  STACKCHK();
  Node *n = P(Node, r);
  int32_t s = SUB(n->end, n->start);
  if ((uint16_t)n->h.shape == 0)
    return s;
  ref c = n->a;
  int32_t v = KIDW(c);
  s = ADD(s, v);
  c = n->b;
  v = KIDW(c);
  return ADD(s, v);
}
// our optimizer's job, not the emitter's: carry the sum along as an argument; the last call becomes a loop
static JS NI int64_t w_acc(Node *n, int64_t s, CTX, ERR) {
  for (;;) {
    s += (int64_t)n->end - n->start;
    Node *k = P(Node, n->a);
    if ((uint16_t)k->h.shape == 0)
      s += (int64_t)k->end - k->start;
    else {
      s = w_acc(k, s, vm, err);
      if (UNLIKELY(*err))
        return 0;
    }
    n = P(Node, n->b);
    if ((uint16_t)n->h.shape == 0)
      return s + ((int64_t)n->end - n->start);
  }
}
extern JS int64_t wa_acc_c(Node *n, int64_t s, CTX, ERR);
int main(void) {
  VM *vm = boot();
  static ref TREE;
  roots[nroots++] = &TREE;
  for (int i = 0; i < 7; i++)
    defshape(2 << 16 | i, K_OBJ, i ? al8(28 + 4 * ((i - 1) % 4)) : 24, i ? (1u << 5 | 1u << 6) : 0);
  seed = 99;
  TREE = mkn(10, 6, vm);
  collect(vm, 1);
  puts("recursion: per node of a syntax tree");
  double u = 200 * 2047.0;
  RUN("  LLVM, prototype", WL(w_same(TREE, vm, err)), u);
  RUN("  hand-written, same rules", WL(wa_same(TREE, vm, err)), u);
  RUN("  LLVM, better algorithm", WL(w_in(P(Node, TREE), vm, err)), u);
  RUN("  LLVM, prototype, sum kept out of the pair", WL(w_slot2(TREE, vm, err)), u);
  RUN("  LLVM, better algorithm, same steer", WL(w_slot(P(Node, TREE), vm, err)), u);
  RUN("  LLVM, sum passed along, last call a loop", WL((int32_t)w_acc(P(Node, TREE), 0, vm, err)), u);
  RUN("  hand-written, same algorithm + every trick", WL(wa_best(P(Node, TREE), vm, err)), u);
  RUN("  hand-written, sum passed along", WL((int32_t)wa_acc_c(P(Node, TREE), 0, vm, err)), u);
  puts("allocation: per object of a binary tree");
  u = 40 * 2047.0;
  void *e0 = 0;
  (void)e0;
  RUN("  LLVM, pointer in memory", ML(mk_mem(10, vm, &e)), u);
  RUN("  LLVM, pointer passed in a register", ML(({
        RA z = mk_thr(10, vm->alloc, vm, &e);
        (ref) z.r;
      })),
      u);
  RUN("  hand-written, pointer pinned in a register", ML(ma_best(10, vm, &e)), u);
  puts("floating point: per multiply-add of a 96x96 matrix product");
  for (int i = 0; i < N * N; i++) {
    A[i] = ((lcg() >> 4) % 1000) / 8.0;
    B[i] = ((lcg() >> 4) % 1000) / 16.0;
  }
  u = (double)N * N * N * 4;
  RUN("  LLVM, plain loop", ({
        for (int z = 0; z < 4; z++)
          m_plain();
        csum();
      }),
      u);
  RUN("  LLVM, loop arranged by our optimizer", ({
        for (int z = 0; z < 4; z++)
          m_vec();
        csum();
      }),
      u);
  RUN("  hand-written", ({
        for (int z = 0; z < 4; z++)
          mm_best(A, B, C);
        csum();
      }),
      u);
}
