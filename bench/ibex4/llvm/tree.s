.text
.globl _hswalk
.p2align 6
_hswalk:
  ldr x8,[x20,#0x20]
  add x9,x20,w0,uxtw
  cmp sp,x8
  b.lo Lhsbail
  ldr w10,[x9]
  ldp w11,w12,[x9,#12]
  sub w13,w10,#0x50,lsl #12
  subs w12,w12,w11
  b.vs Lhsbail
  cmp w13,#11
  b.hi Lhsbail
  scvtf d0,w12
  orr w14,w13,#2
  cmp w14,#7
  b.eq Lhsk5
  cmp w13,#6
  b.eq Lhsk6
  adr x15,Lhstab
  ldrb w13,[x15,x13]
  adr x14,Lhsk0
  add x14,x14,x13,lsl #7
  br x14
Lhstab: .byte 0,0,2,3,4,5,6,5,8,9,10,0
.p2align 2
.p2align 7
Lhsk0:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hslist
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhsk1:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hslist
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhsk2:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hswalk
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#24]
  str d0,[sp,#16]
  bl _hswalk
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#28]
  cbz w0,1f
  str d0,[sp,#16]
  bl _hswalk
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
1: fmov d1,#1.0
  fadd d0,d0,d1
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhsk3:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hswalk
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#24]
  str d0,[sp,#16]
  bl _hslist
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhsk4:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hswalk
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#24]
  str d0,[sp,#16]
  bl _hswalk
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhsk5:
  ldr w0,[x9,#20]
  add x8,x20,x0
  ldr w1,[x8]
  ldr s1,[x8,#8]
  sub w1,w1,#0x10,lsl #12
  cmp w1,#3
  b.ne Lhsbail
  ucvtf d1,d1
  fadd d0,d0,d1
  ret
.p2align 7
Lhsk6:
  ldr d1,[x9,#24]
  fadd d0,d0,d1
  ret
.p2align 7
Lhsk7:
  ldr w0,[x9,#20]
  add x8,x20,x0
  ldr w1,[x8]
  ldr s1,[x8,#8]
  sub w1,w1,#0x10,lsl #12
  cmp w1,#3
  b.ne Lhsbail
  ucvtf d1,d1
  fadd d0,d0,d1
  ret
.p2align 7
Lhsk8:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#24]
  str d0,[sp,#16]
  bl _hswalk
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#28]
  str d0,[sp,#16]
  bl _hswalk
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhsk9:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hswalk
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhsk10:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#24]
  str d0,[sp,#16]
  bl _hslist
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#28]
  str d0,[sp,#16]
  bl _hswalk
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhsk11:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hslist
  cbnz x21,Lhserr
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 5
Lhserr: movi d0,#0
  ldp x30,x19,[sp],#32
  ret
Lhsbail: mov x21,#2
  movi d0,#0
  ret
.p2align 6
_hslist:
  ldr x8,[x20,#0x20]
  cmp sp,x8
  b.lo Lhsbail
  add x9,x20,w0,uxtw
  ldrh w10,[x9,#2]
  ldp w11,w12,[x9,#8]
  cmp w10,#7
  b.ne Lhsbail
  movi d0,#0
  cbz w11,2f
  stp x30,x19,[sp,#-32]!
  str x22,[sp,#16]
  add x19,x20,x12
  mov w22,w11
  add x19,x19,#16
1: ldr w8,[x20,#16]
  ldr w0,[x19],#4
  cbnz w8,3f
  cbz w0,3f
  str d0,[sp,#24]
  bl _hswalk
  cbnz x21,4f
  ldr d1,[sp,#24]
  subs w22,w22,#1
  fadd d0,d1,d0
  b.ne 1b
  ldr x22,[sp,#16]
  ldp x30,x19,[sp],#32
2: ret
3: mov x21,#2
4: movi d0,#0
  ldr x22,[sp,#16]
  ldp x30,x19,[sp],#32
  ret
.globl _hbwalk
.p2align 6
_hbwalk:
  add x9,x20,w0,uxtw
  ldr w10,[x9]
  ldp w11,w12,[x9,#12]
  sub w13,w10,#0x50,lsl #12
  subs w12,w12,w11
  b.vs Lhbbail
  cmp w13,#11
  b.hi Lhbbail
  scvtf d0,w12
  orr w14,w13,#2
  cmp w14,#7
  b.eq Lhbk5
  cmp w13,#6
  b.eq Lhbk6
  adr x15,Lhbtab
  ldrb w13,[x15,x13]
  adr x14,Lhbk0
  add x14,x14,x13,lsl #7
  br x14
Lhbtab: .byte 0,0,2,3,4,5,6,5,8,9,10,0
.p2align 2
.p2align 7
Lhbk0:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hblist
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhbk1:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hblist
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhbk2:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hbwalk
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#24]
  str d0,[sp,#16]
  bl _hbwalk
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#28]
  cbz w0,1f
  str d0,[sp,#16]
  bl _hbwalk
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
1: fmov d1,#1.0
  fadd d0,d0,d1
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhbk3:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hbwalk
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#24]
  str d0,[sp,#16]
  bl _hblist
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhbk4:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hbwalk
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#24]
  str d0,[sp,#16]
  bl _hbwalk
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhbk5:
  ldr w0,[x9,#20]
  add x8,x20,x0
  ldr w1,[x8]
  ldr s1,[x8,#8]
  sub w1,w1,#0x10,lsl #12
  cmp w1,#3
  b.ne Lhbbail
  ucvtf d1,d1
  fadd d0,d0,d1
  ret
.p2align 7
Lhbk6:
  ldr d1,[x9,#24]
  fadd d0,d0,d1
  ret
.p2align 7
Lhbk7:
  ldr w0,[x9,#20]
  add x8,x20,x0
  ldr w1,[x8]
  ldr s1,[x8,#8]
  sub w1,w1,#0x10,lsl #12
  cmp w1,#3
  b.ne Lhbbail
  ucvtf d1,d1
  fadd d0,d0,d1
  ret
.p2align 7
Lhbk8:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#24]
  str d0,[sp,#16]
  bl _hbwalk
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#28]
  str d0,[sp,#16]
  bl _hbwalk
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhbk9:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hbwalk
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhbk10:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#24]
  str d0,[sp,#16]
  bl _hblist
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldr w0,[x19,#28]
  str d0,[sp,#16]
  bl _hbwalk
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 7
Lhbk11:
  stp x30,x19,[sp,#-32]!
  mov x19,x9
  ldr w0,[x19,#20]
  str d0,[sp,#16]
  bl _hblist
  ldr d1,[sp,#16]
  fadd d0,d1,d0
  ldp x30,x19,[sp],#32
  ret
.p2align 5
Lhberr: movi d0,#0
  ldp x30,x19,[sp],#32
  ret
Lhbbail: mov x21,#2
  movi d0,#0
  ret
.p2align 6
_hblist:
  add x9,x20,w0,uxtw
  ldrh w10,[x9,#2]
  ldp w11,w12,[x9,#8]
  cmp w10,#7
  b.ne Lhbbail
  movi d0,#0
  cbz w11,2f
  stp x30,x19,[sp,#-32]!
  str x22,[sp,#16]
  add x19,x20,x12
  mov w22,w11
  add x19,x19,#16
1: ldr w8,[x20,#16]
  ldr w0,[x19],#4
  cbnz w8,3f
  cbz w0,3f
  str d0,[sp,#24]
  bl _hbwalk
  ldr d1,[sp,#24]
  subs w22,w22,#1
  fadd d0,d1,d0
  b.ne 1b
  ldr x22,[sp,#16]
  ldp x30,x19,[sp],#32
2: ret
3: mov x21,#2
4: movi d0,#0
  ldr x22,[sp,#16]
  ldp x30,x19,[sp],#32
  ret
