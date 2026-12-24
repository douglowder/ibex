// Prototype Ibex4 runtime: 4 GiB cage, 32-bit refs, 8-byte headers, typed slots, bump nursery,
// conservative stack roots with pinning, evacuation in depth-first order. Research code.
#pragma once
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
#include <stdio.h>
#include <setjmp.h>
#include <pthread.h>
#include <sys/mman.h>
#include <mach/mach_time.h>
typedef uint32_t ref; // cage offset, 0 = null
typedef struct {
  uint32_t shape, meta;
} H; // shape = family<<16 | variant ; meta = gc bits (0..7) | aux
typedef struct VM {
  uint8_t *alloc, *limit;
  uint32_t poll, nlo, nhi, pad;
  char *stack_limit, *stack_base;
} VM;
#define JS __attribute__((swiftcall))
#define CTX VM *vm __attribute__((swift_context))
#define ERR void **err __attribute__((swift_error_result))
#define LIKELY(x) __builtin_expect(!!(x), 1)
#define UNLIKELY(x) __builtin_expect(!!(x), 0)
#define COLD __attribute__((noinline, cold, preserve_most))
#define P(T, r)                                                                                              \
  ((T *)((uint8_t *)vm + (uint32_t)(r))) // VM lives at the cage base: one pinned register serves both
#define REF(p) ((ref)((uint8_t *)(p) - (uint8_t *)vm))
enum { FWD = 1, PIN = 2, REM = 4 };
enum { K_OBJ, K_REFARR, K_RAW }; // tracing kinds
typedef struct {
  uint16_t kind, size;
  uint32_t refs;
} Desc; // refs: bitmap over 4-byte words
#define NSH 4096
static Desc *descs[256];
static inline Desc *desc(uint32_t sh) { return &descs[sh >> 16][sh & 0xffff]; }
static void defshape(uint32_t sh, int kind, int size, uint32_t refs) {
  if (!descs[sh >> 16])
    descs[sh >> 16] = calloc(NSH, sizeof(Desc));
  descs[sh >> 16][sh & 0xffff] = (Desc){kind, size, refs};
}
#define F_SYS 1
#define SH_REFARR (F_SYS << 16 | 1)
#define SH_F64ARR (F_SYS << 16 | 2)
#define SH_STR (F_SYS << 16 | 3)
#define SH_RAW (F_SYS << 16 | 4)
#ifndef NURS
#define NURS (4u << 20)
#endif
#define BLK (32u << 10)
#define NBLK (NURS / BLK)
#define OLD_LO (16u << 20)
#define OLD_HALF (1536u << 20)
#define NBASE (3584u << 20)
typedef struct {
  H h;
  uint32_t len, pad;
  ref e[];
} RefArr; // storage cell; meta>>8 unused
typedef struct {
  H h;
  uint32_t len, hash;
  ref atom;
  uint32_t pad;
  uint8_t b[];
} Str; // inline Latin-1, zero padded to 8
static uint32_t old_top, old_end, old_space;
static uint8_t pinblk[NBLK];
static int curblk;
static uint64_t gcs, majors, promoted;
static double gc_ms;
static ref *roots[64];
static int nroots;
static ref remset[1 << 20];
static int nrem;
static ref mstk[1 << 20];
static int nm;
static double now_ms(void) {
  static mach_timebase_info_data_t t;
  if (!t.denom)
    mach_timebase_info(&t);
  return mach_absolute_time() * (double)t.numer / t.denom / 1e6;
}
static inline uint32_t al8(uint32_t n) { return (n + 7) & ~7u; }
static uint32_t osize(H *h) {
  Desc *d = desc(h->shape);
  if (d->kind == K_OBJ)
    return d->size;
  uint32_t len = ((uint32_t *)h)[2];
  if (d->kind == K_REFARR)
    return al8(16 + 4 * len);
  if (h->shape == SH_F64ARR)
    return 16 + 8 * len;
  if (h->shape == SH_STR)
    return 24 + al8(len);
  return 16 + al8(len);
}
static int full; // 1 while a turn-boundary collection moves the old space too
static inline int moving(uint32_t r) {
  return (r >= NBASE) || (full && r >= OLD_LO && r < NBASE && ((r - OLD_LO) / OLD_HALF) != old_space);
}
static ref evac(VM *vm, ref r) {
  H *h = P(H, r);
  if (h->meta & FWD)
    return h->shape;
  if (h->meta & PIN)
    return r;
  uint32_t n = osize(h);
  ref to = old_top;
  old_top += n;
  if (old_top > old_end) {
    fprintf(stderr, "old full\n");
    exit(2);
  }
  memcpy(P(void, to), h, n);
  P(H, to)->meta &= ~(uint32_t)0xff;
  promoted += n;
  h->shape = to;
  h->meta |= FWD;
  mstk[nm++] = to;
  return to;
}
static void scan(VM *vm, ref o) {
  H *h = P(H, o);
  Desc *d = desc(h->shape);
  int young = 0;
#define SLOT(s)                                                                                              \
  do {                                                                                                       \
    ref v = (s);                                                                                             \
    if (v && moving(v)) {                                                                                    \
      v = evac(vm, v);                                                                                       \
      (s) = v;                                                                                               \
      if (v >= NBASE)                                                                                        \
        young = 1;                                                                                           \
    }                                                                                                        \
  } while (0)
  if (d->kind == K_OBJ) {
    uint32_t *w = (uint32_t *)h;
    for (uint32_t m = d->refs; m; m &= m - 1)
      SLOT(w[__builtin_ctz(m)]);
  } else if (d->kind == K_REFARR) {
    RefArr *a = (RefArr *)h;
    for (uint32_t i = a->len; i-- > 0;)
      SLOT(a->e[i]);
  }
  if (young && o < NBASE && !(h->meta & REM)) {
    h->meta |= REM;
    remset[nrem++] = o;
  }
}
static uint32_t cand[1 << 16];
static int nc;
static inline void pin_candidate(VM *vm, uint32_t off) {
  (void)vm;
  if (off - NBASE < NURS && nc < (1 << 16))
    cand[nc++] = off;
}
static int cmpu(const void *a, const void *b) {
  uint32_t x = *(uint32_t *)a, y = *(uint32_t *)b;
  return x < y ? -1 : x > y;
}
static void pin_all(VM *vm) {
  qsort(cand, nc, 4, cmpu);
  uint32_t p = 0, e = 0;
  for (int i = 0; i < nc; i++) {
    uint32_t off = cand[i];
    if (off >= e || !p) {
      uint32_t b = (off - NBASE) / BLK;
      p = NBASE + b * BLK;
      e = p + BLK;
    }
    while (p < e) {
      H *h = P(H, p);
      if (!h->shape) {
        p = e;
        break;
      }
      uint32_t n = osize(h);
      if (off < p + n) {
        if (!(h->meta & PIN)) {
          h->meta |= PIN;
          pinblk[(p - NBASE) / BLK] = 1;
          mstk[nm++] = p;
        }
        break;
      }
      p += n;
    }
  }
  nc = 0;
}
static void next_run(VM *vm) {
  while (curblk < (int)NBLK && pinblk[curblk])
    curblk++;
  if (curblk >= (int)NBLK) {
    vm->alloc = vm->limit = 0;
    return;
  }
  uint8_t *s = P(uint8_t, NBASE + curblk * BLK);
  vm->alloc = s;
  vm->limit = s + BLK;
  *(uint64_t *)s = 0;
  curblk++;
}
static __attribute__((noinline)) void collect(VM *vm, int f) {
  double t0 = now_ms();
  jmp_buf jb;
  setjmp(jb);
  gcs++;
  full = f;
  nm = 0;
  uint8_t was[NBLK];
  memcpy(was, pinblk, NBLK);
  memset(pinblk, 0, NBLK);
  if (f) {
    majors++;
    old_space ^= 1;
    old_top = OLD_LO + old_space * OLD_HALF;
    old_end = old_top + OLD_HALF;
    nrem = 0;
  } else {
    for (uint64_t *p = (uint64_t *)__builtin_frame_address(0) - 64; (char *)p < vm->stack_base; p++) {
      uint64_t w = *p, d = w - (uint64_t)(uintptr_t)vm;
      if (d < (1ull << 32))
        pin_candidate(vm, (uint32_t)d);
      pin_candidate(vm, (uint32_t)w);
      pin_candidate(vm, (uint32_t)(w >> 32));
    }
    pin_all(vm);
  }
  int np = nm;
  ref pins[4096];
  if (np > 4096)
    exit(3);
  memcpy(pins, mstk, np * 4);
  nm = 0;
  for (int i = 0; i < np; i++)
    scan(vm, pins[i]);
  int nr = nrem;
  static ref old_rem[1 << 20];
  memcpy(old_rem, remset, nr * 4);
  nrem = 0;
  for (int i = 0; i < nr; i++)
    P(H, old_rem[i])->meta &= ~REM;
  for (int i = 0; i < nr; i++)
    scan(vm, old_rem[i]);
  for (int i = 0; i < nroots; i++)
    if (*roots[i] && moving(*roots[i]))
      *roots[i] = evac(vm, *roots[i]);
  while (nm)
    scan(vm, mstk[--nm]);
  // kill everything unpinned in retained blocks so linear walks stay valid
  for (uint32_t b = 0; b < NBLK; b++) {
    uint32_t p = NBASE + b * BLK, e = p + BLK;
    if (!pinblk[b]) {
      *(uint64_t *)P(uint8_t, p) = 0;
      continue;
    }
    while (p < e) {
      H *h = P(H, p);
      if (!h->shape)
        break;
      uint32_t n = (h->meta & FWD) ? osize(P(H, h->shape)) : osize(h);
      if (h->meta & PIN)
        h->meta &= ~PIN;
      else {
        h->shape = SH_RAW;
        h->meta = 0;
        ((uint32_t *)h)[2] = n - 16;
      }
      p += n;
    }
  }
  full = 0;
  curblk = 0;
  next_run(vm);
  gc_ms += now_ms() - t0;
  (void)was;
  (void)jb;
}
static COLD uint8_t *alloc_slow(VM *vm, uint32_t n) {
  for (;;) {
    next_run(vm);
    if (!vm->alloc)
      collect(vm, 0);
    if (vm->alloc && vm->alloc + n <= vm->limit) {
      uint8_t *p = vm->alloc;
      vm->alloc += n;
      if (vm->alloc < vm->limit)
        *(uint64_t *)vm->alloc = 0;
      return p;
    }
  }
}
static inline __attribute__((always_inline)) uint8_t *bump(VM *vm, uint32_t n) {
  uint8_t *p = vm->alloc, *q = p + n;
  if (UNLIKELY(q > vm->limit))
    return alloc_slow(vm, n);
  vm->alloc = q;
  if (LIKELY(q < vm->limit))
    *(uint64_t *)q = 0;
  return p;
}
static COLD void remember(VM *vm, ref o) {
  P(H, o)->meta |= REM;
  remset[nrem++] = o;
}
static inline __attribute__((always_inline)) void barrier(VM *vm, ref holder, ref v) {
  if (UNLIKELY(holder < NBASE && v >= NBASE) && !(P(H, holder)->meta & REM))
    remember(vm, holder);
}
static ref old_alloc(VM *vm, uint32_t n) {
  ref r = old_top;
  old_top += al8(n);
  return r;
}
static VM *boot(void) {
  uint8_t *m = mmap(0, 8ull << 30, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON | MAP_NORESERVE, -1, 0);
  uint8_t *c = (uint8_t *)(((uintptr_t)m + (1ull << 32) - 1) & ~((1ull << 32) - 1));
  VM *vm = (VM *)c;
  old_space = 0;
  old_top = OLD_LO;
  old_end = OLD_LO + OLD_HALF;
  vm->stack_limit = (char *)__builtin_frame_address(0) - (6 << 20);
  vm->stack_base = (char *)pthread_get_stackaddr_np(pthread_self());
  curblk = 0;
  next_run(vm);
  defshape(SH_REFARR, K_REFARR, 0, 0);
  defshape(SH_F64ARR, K_RAW, 0, 0);
  defshape(SH_STR, K_RAW, 0, 0);
  defshape(SH_RAW, K_RAW, 0, 0);
  return vm;
}
static int32_t seed;
static inline int32_t lcg(void) {
  double d = (double)seed * 1103515245.0 + 12345.0;
  seed = (int32_t)((uint32_t)(int64_t)d & 0x7fffffff);
  return seed;
} // JS double semantics
#define BENCH(name, rounds, skip, expr, unit)                                                                \
  do {                                                                                                       \
    double t[64];                                                                                            \
    double chk = 0;                                                                                          \
    for (int r = 0; r < rounds; r++) {                                                                       \
      double a = now_ms();                                                                                   \
      chk = (expr);                                                                                          \
      t[r] = now_ms() - a;                                                                                   \
      if (old_top - (OLD_LO + old_space * OLD_HALF) > (64u << 20))                                           \
        collect(vm, 1);                                                                                      \
    }                                                                                                        \
    double *z = t + skip;                                                                                    \
    int m = rounds - skip;                                                                                   \
    for (int i = 1; i < m; i++)                                                                              \
      for (int j = i; j > 0 && z[j - 1] > z[j]; j--) {                                                       \
        double q = z[j];                                                                                     \
        z[j] = z[j - 1];                                                                                     \
        z[j - 1] = q;                                                                                        \
      }                                                                                                      \
    printf("%-22s %8.3f %s  chk=%.17g\n", name, z[m / 2] * (unit), (unit) == 1 ? "ms" : "ns", chk);          \
  } while (0)
#define STACKCHK()                                                                                           \
  do {                                                                                                       \
    if (UNLIKELY((char *)__builtin_frame_address(0) < vm->stack_limit)) {                                    \
      *err = (void *)1;                                                                                      \
      return 0;                                                                                              \
    }                                                                                                        \
  } while (0)
