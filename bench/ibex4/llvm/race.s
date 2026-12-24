.text
.p2align 5
// ---- recursion, same rules as LLVM's version: stack check from memory, entry test, error test after calls
.globl _wa_same
_wa_same:
  ldr x8,[x20,#0x20]
  add x9,x20,w0,uxtw
  cmp sp,x8
  b.lo Lover
  ldp w10,w11,[x9,#12]
  ldrh w12,[x9]
  subs w0,w11,w10
  b.vs Lbl
  cbz w12,1f                    // a leaf never builds a frame
  stp x30,x19,[sp,#-32]!
  str x22,[sp,#16]
  mov x22,x9
  mov w19,w0
  ldr w0,[x22,#20]
  ldrh w12,[x20,x0]
  cbz w12,2f
  bl _wa_same
  cbnz x21,9f
3: adds w19,w19,w0
  b.vs 8f
  ldr w0,[x22,#24]
  ldrh w12,[x20,x0]
  cbz w12,4f
  bl _wa_same
  cbnz x21,9f
5: adds w0,w19,w0
  b.vs 8f
  ldr x22,[sp,#16]
  ldp x30,x19,[sp],#32
1: ret
2: add x9,x20,x0
  ldp w10,w11,[x9,#12]
  subs w0,w11,w10
  b.vc 3b
  b 8f
4: add x9,x20,x0
  ldp w10,w11,[x9,#12]
  subs w0,w11,w10
  b.vc 5b
8: mov x21,#2
9: mov w0,#0
  ldr x22,[sp,#16]
  ldp x30,x19,[sp],#32
  ret
Lover: mov x21,#1
  mov w0,#0
  ret
Lbl: mov x21,#2
  mov w0,#0
  ret
.p2align 5
// ---- recursion, every trick: address argument, no stack or error test (guard page, unwind table), no frame pointer, duplicated paths
.globl _wa_best
_wa_best:
  stp x30,x19,[sp,#-32]!
  str x22,[sp,#16]
  ldp w10,w11,[x0,#12]
  mov x22,x0
  ldr w1,[x0,#20]
  subs w19,w11,w10
  b.vs 8f
  ldrh w12,[x20,x1]
  add x0,x20,x1
  cbz w12,2f
  bl _wa_best
  adds w19,w19,w0
  b.vs 8f
  ldr w1,[x22,#24]
  ldrh w12,[x20,x1]
  add x0,x20,x1
  cbz w12,4f
3: bl _wa_best
  adds w0,w19,w0
  b.vs 8f
  ldr x22,[sp,#16]
  ldp x30,x19,[sp],#32
  ret
2: ldp w10,w11,[x0,#12]
  ldr w1,[x22,#24]
  subs w0,w11,w10
  b.vs 8f
  ldrh w12,[x20,x1]
  adds w19,w19,w0
  b.vs 8f
  add x0,x20,x1
  cbnz w12,3b
4: ldp w10,w11,[x0,#12]
  ldr x22,[sp,#16]
  subs w0,w11,w10
  b.vs 8f
  adds w0,w19,w0
  b.vs 8f
  ldp x30,x19,[sp],#32
  ret
8: brk #1
.p2align 5
// ---- allocation: pointer pinned in x27, limit in x28, class word in x26
.globl _ma_best
_ma_best:
  stp x26,x30,[sp,#-32]!
  stp x27,x28,[sp,#16]
  ldp x27,x28,[x20]
  movz x26,#1
  movk x26,#4,lsl #16
  bl Lmk
  str x27,[x20]
  ldp x27,x28,[sp,#16]
  ldp x26,x30,[sp],#32
  ret
.p2align 5
Lmk: cmp w0,#1
  b.eq 1f
  stp x30,x19,[sp,#-32]!
  str x22,[sp,#16]
  mov w19,w0
  sub w0,w0,#1
  bl Lmk
  mov w22,w0
  sub w0,w19,#1
  bl Lmk
  mov x9,x27
  add x27,x27,#24
  cmp x27,x28
  b.hi 8f
  str x26,[x9]
  stp w22,w0,[x9,#8]
  str w19,[x9,#16]
  sub w0,w9,w20
  ldr x22,[sp,#16]
  ldp x30,x19,[sp],#32
  ret
1: mov x9,x27                    // three objects, three limit tests, like LLVM's version
  add x10,x9,#24
  cmp x10,x28
  b.hi 8f
  mov w11,#1
  stp x26,xzr,[x9]
  str w11,[x9,#16]
  add x12,x10,#24
  cmp x12,x28
  b.hi 8f
  stp x26,xzr,[x10]
  str w11,[x10,#16]
  add x27,x12,#24
  cmp x27,x28
  b.hi 8f
  sub w13,w9,w20
  sub w14,w10,w20
  str x26,[x12]
  stp w13,w14,[x12,#8]
  str w11,[x12,#16]
  sub w0,w12,w20
  ret
8: brk #2
.p2align 5
// ---- 96x96 product: 16 columns at once, two steps of k per turn, no fused multiply-add
.globl _mm_best
_mm_best:
  stp d8,d9,[sp,#-64]!
  stp d10,d11,[sp,#16]
  stp d12,d13,[sp,#32]
  stp d14,d15,[sp,#48]
  mov w3,#96
1: mov x4,#0
2: mov x5,x0
  add x6,x1,x4
  movi v16.2d,#0
  movi v17.2d,#0
  movi v18.2d,#0
  movi v19.2d,#0
  movi v20.2d,#0
  movi v21.2d,#0
  movi v22.2d,#0
  movi v23.2d,#0
  mov w7,#96
3: ldr d0,[x5],#8
  ldp q1,q2,[x6]
  ldp q3,q4,[x6,#32]
  ldp q5,q6,[x6,#64]
  ldp q7,q24,[x6,#96]
  fmul v1.2d,v1.2d,v0.d[0]
  fmul v2.2d,v2.2d,v0.d[0]
  fmul v3.2d,v3.2d,v0.d[0]
  fmul v4.2d,v4.2d,v0.d[0]
  add x6,x6,#768
  fmul v5.2d,v5.2d,v0.d[0]
  fmul v6.2d,v6.2d,v0.d[0]
  fmul v7.2d,v7.2d,v0.d[0]
  fmul v24.2d,v24.2d,v0.d[0]
  subs w7,w7,#1
  fadd v16.2d,v16.2d,v1.2d
  fadd v17.2d,v17.2d,v2.2d
  fadd v18.2d,v18.2d,v3.2d
  fadd v19.2d,v19.2d,v4.2d
  fadd v20.2d,v20.2d,v5.2d
  fadd v21.2d,v21.2d,v6.2d
  fadd v22.2d,v22.2d,v7.2d
  fadd v23.2d,v23.2d,v24.2d
  b.ne 3b
  add x8,x2,x4
  stp q16,q17,[x8]
  stp q18,q19,[x8,#32]
  stp q20,q21,[x8,#64]
  stp q22,q23,[x8,#96]
  add x4,x4,#128
  cmp x4,#768
  b.ne 2b
  add x0,x0,#768
  add x2,x2,#768
  subs w3,w3,#1
  b.ne 1b
  ldp d14,d15,[sp,#48]
  ldp d12,d13,[sp,#32]
  ldp d10,d11,[sp,#16]
  ldp d8,d9,[sp],#64
  ret
// recursion with the sum passed along (int64), last child as a loop; error test kept
.globl _wa_acc
.p2align 6
_wa_acc:
  stp x30,x22,[sp,#-16]!
1: ldp w10,w11,[x0,#12]
  ldr w2,[x0,#20]
  mov x22,x0
  sub w11,w11,w10               // start and end are proven non-negative here, as in the C version's int64 arithmetic
  ldrh w12,[x20,x2]
  add x1,x1,w11,sxtw
  add x0,x20,x2
  cbz w12,2f
  bl _wa_acc
  cbnz x21,4f
3: ldr w2,[x22,#24]
  ldrh w12,[x20,x2]
  add x0,x20,x2
  cbnz w12,1b
  ldp w10,w11,[x0,#12]
  sub w11,w11,w10
  add x1,x1,w11,sxtw
4: ldp x30,x22,[sp],#16
  ret
2: ldp w10,w11,[x0,#12]
  sub w11,w11,w10
  add x1,x1,w11,sxtw
  b 3b
// C-callable: (node, sum) -> sum
.globl _wa_acc_c
_wa_acc_c:
  stp x29,x30,[sp,#-32]!
  str x22,[sp,#16]
  bl _wa_acc
  mov x0,x1
  ldr x22,[sp,#16]
  ldp x29,x30,[sp],#32
  ret
