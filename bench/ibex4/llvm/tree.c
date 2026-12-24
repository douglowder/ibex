// The syntax-tree kernel four ways: plain C, C arranged the way our optimizer would hand it to LLVM, and
// hand-written assembly (tree.s). -DSTEPS=n stops after n of the three arrangements.
#define NO_MAIN
#include "../kernels/kernels.c"
#ifndef STEPS
#define STEPS 3
#endif
#if STEPS >= 1 // Leaf kinds return before a frame is built, and the stack check doesn't force one.
#define ENTER()                                                                                              \
  do {                                                                                                       \
    register char *sp_ __asm__("sp");                                                                        \
    if (UNLIKELY(sp_ < vm->stack_limit))                                                                     \
      return dbail(vm, err);                                                                                 \
  } while (0)
#else
#define ENTER() DSTACK()
#endif
#if STEPS >= 2 // No call here changes a shape, so a check never has to be repeated.
#define AGAIN(n, F)
#else
#define AGAIN(n, F) GUARD(n, F)
#endif
#if STEPS >= 3 // The running sum gets a stack slot of its own instead of a saved register.
#define SUM() volatile double slot
#define ADD_CALL(f, x)                                                                                       \
  do {                                                                                                       \
    slot = s;                                                                                                \
    double v_ = f((x), vm, err);                                                                             \
    CHK();                                                                                                   \
    s = slot + v_;                                                                                           \
  } while (0)
#else
#define SUM()
#define ADD_CALL(f, x)                                                                                       \
  do {                                                                                                       \
    double v_ = f((x), vm, err);                                                                             \
    CHK();                                                                                                   \
    s += v_;                                                                                                 \
  } while (0)
#endif
static JS NI double swalk(ref r, CTX, ERR);
static JS NI double swalklist(ref r, CTX, ERR) {
  ENTER();
  Arr *a = P(Arr, r);
  GUARD(a, F_ARR);
  SUM();
  double s = 0;
#if STEPS >= 2
  const uint32_t len = a->len;
  const ref *items = P(RefArr, a->store)->e;
#else
#define len a->len
#define items P(RefArr, a->store)->e
#endif
  for (uint32_t i = 0; i < len; i++) {
    POLL();
    ref e = items[i];
    if (UNLIKELY(!e))
      return dbail(vm, err);
    ADD_CALL(swalk, e);
    AGAIN(a, F_ARR);
  }
  return s;
}
#undef len
#undef items
static JS NI double swalk(ref r, CTX, ERR) {
  ENTER();
  Ast *n = P(Ast, r);
  uint32_t sh = n->h.shape, kind = sh & 0xffff;
  if (UNLIKELY((sh >> 16) != F_AST))
    return dbail(vm, err);
  int32_t si;
  if (UNLIKELY(__builtin_sub_overflow(n->end, n->start, &si)))
    return dbail(vm, err);
  double s = si;
#if STEPS >= 1
  if (kind == A_IDENT || kind == A_STR)
    return s + STRLEN(n->c0);
  if (kind == A_NUM)
    return s + n->num;
#endif
  SUM();
  switch (kind) {
  case A_PROG:
  case A_BLOCK:
  case A_ARRAY:
    ADD_CALL(swalklist, n->c0);
    return s;
  case A_IF:
    ADD_CALL(swalk, n->c0);
    AGAIN(n, F_AST);
    ADD_CALL(swalk, n->c1);
    AGAIN(n, F_AST);
    if (!n->c2)
      return s + 1;
    ADD_CALL(swalk, n->c2);
    return s;
  case A_CALL:
    ADD_CALL(swalk, n->c0);
    AGAIN(n, F_AST);
    ADD_CALL(swalklist, n->c1);
    return s;
  case A_MEMBER:
    ADD_CALL(swalk, n->c0);
    AGAIN(n, F_AST);
    ADD_CALL(swalk, n->c1);
    return s;
  case A_BIN:
    ADD_CALL(swalk, n->c1);
    AGAIN(n, F_AST);
    ADD_CALL(swalk, n->c2);
    return s;
  case A_RET:
    ADD_CALL(swalk, n->c0);
    return s;
  case A_FUNC:
    ADD_CALL(swalklist, n->c1);
    AGAIN(n, F_AST);
    ADD_CALL(swalk, n->c2);
    return s;
  case A_IDENT:
  case A_STR:
    return s + STRLEN(n->c0);
  case A_NUM:
    return s + n->num;
  }
  return s;
}
extern JS double hswalk(ref r, CTX, ERR), hbwalk(ref r, CTX, ERR);
#define REPEAT(name, f)                                                                                      \
  static JS NI double name(int reps, CTX, ERR) {                                                             \
    double s = 0;                                                                                            \
    for (int i = 0; i < reps; i++) {                                                                         \
      POLL();                                                                                                \
      double v = f(AST_, vm, err);                                                                           \
      CHK();                                                                                                 \
      s += v;                                                                                                \
    }                                                                                                        \
    return s;                                                                                                \
  }
REPEAT(k_steered, swalk)
REPEAT(k_hs, hswalk)
REPEAT(k_hb, hbwalk)
int main(void) {
  VM *vm = setup();
  void *e = 0;
  for (int round = 0; round < 2; round++) {
    if (STEPS == 3)
      BENCH("LLVM, plain C", 12, 4, RUN(k_ast, 12), 1);
    BENCH("LLVM, steered", 12, 4, RUN(k_steered, 12), 1);
    if (STEPS < 3)
      continue;
    BENCH("assembly", 12, 4, RUN(k_hs, 12), 1);
    BENCH("assembly, no checks", 12, 4, RUN(k_hb, 12), 1);
  }
}
