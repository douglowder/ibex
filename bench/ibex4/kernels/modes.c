#include <libproc.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>
int main(int c, char **v) {
  int fd[2];
  pipe(fd);
  pid_t p = fork();
  if (!p) {
    dup2(fd[1], 1);
    close(fd[0]);
    execv(v[1], v + 1);
    _exit(9);
  }
  close(fd[1]);
  char b[4096];
  int n = 0, k;
  while ((k = read(fd[0], b + n, 4095 - n)) > 0)
    n += k;
  b[n] = 0;
  b[strcspn(b, "\n")] = 0;
  siginfo_t si;
  waitid(P_PID, p, &si, WEXITED | WNOWAIT);
  struct rusage_info_v6 r = {0};
  proc_pid_rusage(p, RUSAGE_INFO_V6, (rusage_info_t *)&r);
  waitpid(p, 0, 0);
  printf("%-32s instr %.1fM cyc %.1fM pcore-instr %.0f%% \n", b, r.ri_instructions / 1e6, r.ri_cycles / 1e6,
         100.0 * r.ri_pinstructions / (r.ri_instructions + 1));
}
