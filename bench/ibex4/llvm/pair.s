.text
// x0 is ready early each turn; x1 is computed from it through a long chain. Only x0 feeds the next turn.
.macro LATE
  mov x1,x0
  .rept 7
  mul x1,x1,x2
  .endr
.endm
.macro FN name, st, ld
.globl _\name
.p2align 5
_\name:
  sub sp,sp,#32
  mov x2,#3
  mov x9,x0
  mov x0,#1
1: LATE
  .if \st
  stp x0,x1,[sp]
  .else
  str x0,[sp]
  str x1,[sp,#8]
  .endif
  .if \ld
  ldp x0,x1,[sp]
  .else
  ldr x0,[sp]
  ldr x1,[sp,#8]
  .endif
  add x0,x0,#1
  subs x9,x9,#1
  b.ne 1b
  add x0,x0,x1
  add sp,sp,#32
  ret
.endm
FN pp,1,1
FN ps,1,0
FN sp_,0,1
FN ss,0,0
