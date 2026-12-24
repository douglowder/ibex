#include <stdio.h>
#include <stdint.h>
#include <unistd.h>
#include <libproc.h>
uint64_t pp(uint64_t), ps(uint64_t), sp_(uint64_t), ss(uint64_t);
static uint64_t cyc(void) {
  struct rusage_info_v4 r;
  proc_pid_rusage(getpid(), RUSAGE_INFO_V4, (rusage_info_t *)&r);
  return r.ri_cycles;
}
int main(void) {
  struct {
    const char *n;
    uint64_t (*f)(uint64_t);
  } T[] = {{"saved as a pair,  restored as a pair", pp},
           {"saved as a pair,  restored one by one", ps},
           {"saved one by one, restored as a pair", sp_},
           {"saved one by one, restored one by one", ss}};
  uint64_t n = 50000000;
  for (int r = 0; r < 2; r++)
    for (int i = 0; i < 4; i++) {
      T[i].f(1000000);
      uint64_t a = cyc(), v = T[i].f(n), b = cyc();
      if (r)
        printf("%-40s %5.1f cycles per turn (%llu)\n", T[i].n, (double)(b - a) / n,
               (unsigned long long)(v & 7));
    }
}
