; what the compiler would emit for: function total(rows) { let s = 0; for (const r of rows) s += weigh(r); return s; }
target triple = "arm64-apple-macosx14.0.0"
declare double @user_weigh(ptr, i32, i32, ptr, ptr)
declare void @rt_poll_slow(ptr)
define swiftcc double @js_total(i32 %rows, ptr swiftself %vm, ptr swifterror %err) #0 {
entry:
  %ok = alloca i32
  store i32 1, ptr %ok
  %a = getelementptr i8, ptr %vm, i32 %rows
  %lp = getelementptr i8, ptr %a, i64 8
  %n = load i32, ptr %lp
  %z = icmp eq i32 %n, 0
  br i1 %z, label %done, label %loop
loop:
  %i = phi i32 [ 0, %entry ], [ %i2, %next ]
  %s = phi double [ 0.0, %entry ], [ %s2, %next ]
  %pp = getelementptr i8, ptr %vm, i64 16
  %poll = load volatile i32, ptr %pp
  %pc = icmp eq i32 %poll, 0
  br i1 %pc, label %body, label %slow, !prof !0
slow:
  call void @rt_poll_slow(ptr %vm)
  br label %body
body:
  %e = getelementptr i8, ptr %a, i64 16
  %ep = getelementptr i32, ptr %e, i32 %i
  %o = load i32, ptr %ep
  %oz = zext i32 %o to i64
  %row = getelementptr i8, ptr %vm, i64 %oz
  %sh = load i32, ptr %row
  %fam = lshr i32 %sh, 16
  %g = icmp eq i32 %fam, 7
  br i1 %g, label %good, label %bad, !prof !0
bad:
  store ptr inttoptr (i64 2 to ptr), ptr %err
  ret double 0.0
good:
  %eps = getelementptr i8, ptr %vm, i64 64
  %v = call double @user_weigh(ptr %eps, i32 3, i32 1, ptr %row, ptr %ok)
  %okv = load i32, ptr %ok
  %okc = icmp ne i32 %okv, 0
  br i1 %okc, label %next, label %bad, !prof !0
next:
  %s2 = fadd double %s, %v
  %i2 = add nuw i32 %i, 1
  %c = icmp ult i32 %i2, %n
  br i1 %c, label %loop, label %done
done:
  %r = phi double [ 0.0, %entry ], [ %s2, %next ]
  ret double %r
}
!0 = !{!"branch_weights", i32 2000, i32 1}
attributes #0 = { nounwind "target-cpu"="apple-m1" }
