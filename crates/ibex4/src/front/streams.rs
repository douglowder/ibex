//! Async generators and `for await`.
//!
//! An async generator answers one request after the other, and its object keeps those that have to wait. A loop that
//! goes over one is itself what waits in that queue, so a turn of it makes neither a promise nor an object for the
//! item. Going over anything else is left to the library.
//!
//! @ref LLP 0038#6-running-code — a state machine that saves only live, typed variables

use super::*;
use ibex4_abi::{RETURN, THROW};

fn mode(k: i32) -> Const {
    Const::Num(F::new(k as f64))
}

impl<'a> Front<'a> {
    pub(super) fn wait_for(&mut self, v: V, pos: u32) -> V {
        let v = if self.p.thens { self.ask("%adopt", &[v], pos) } else { v };
        let v = self.emit(Op::Await, &[v], pos);
        self.waited();
        v
    }
    /// Is the function being lowered an async generator?
    pub(super) fn answers(&self) -> bool {
        self.cx.f.steps == Steps::Both
    }
    /// `yield` in an async generator: the value may be a promise, and so may what it's told to return.
    pub(super) fn give(&mut self, v: V, pos: u32) -> V {
        let v = self.wait_for(v, pos);
        self.emit(Op::Answer(false), &[v], pos);
        let y = self.emit(Op::Turn, &[], pos);
        let m = self.emit(Op::Mode, &[], pos);
        let (go, raise, leave) = (self.block(), self.block(), self.block());
        self.waited();
        self.end(Term::Cases(m, vec![(mode(THROW), raise), (mode(RETURN), leave)], go));
        self.start(raise);
        self.end(Term::Throw(y));
        self.start(leave);
        let r = self.wait_for(y, pos);
        self.exit(0, Term::Ret(Some(r)));
        self.start(go);
        y
    }
    pub(super) fn for_await(&mut self, f: &'a ForOfStatement<'a>, labels: Vec<String>) {
        let pos = f.right.span().start;
        let v = self.expr(&f.right);
        let it = self.ask("%async", &[v], pos);
        self.tell(it, said::iterated(&f.right));
        let (head, turn, cont, exit) = (self.block(), self.block(), self.block(), self.block());
        self.jump(head);
        self.start_loop(head);
        if let Some(s) = f.scope_id.get() {
            self.declare(s.index() as u32);
        }
        let r = self.emit(Op::Next(false), &[it], pos);
        self.waited();
        let over = self.ask("%asyncOver", &[it, r], pos);
        self.end(Term::Br(over, exit, turn));
        self.start(turn);
        let x = self.ask("%asyncItem", &[it, r], pos);
        self.cx.ctl.push(Ctl::Loop { labels, brk: exit, cont, iter: Some((it, Some(pos))) });
        let body = |l: &mut Self| {
            match &f.left {
                ForStatementLeft::VariableDeclaration(d) => l.bind(&d.declarations[0].id, x, true),
                t => l.assign_to(t.to_assignment_target(), x),
            }
            l.stmt(&f.body);
        };
        self.guarded(pos, body, |l| {
            // Whatever goes wrong here gives way to the exception that is the reason for it.
            l.guard(pos, |l| l.stop_asking(it, pos, false), |_, _| {});
        });
        self.cx.ctl.pop();
        self.jump(cont);
        self.start(cont);
        self.jump(head);
        self.seal(head);
        self.start(exit);
    }
    /// Tells what a loop goes over that it stops early, if it wants to know, and waits for the answer.
    pub(super) fn stop_asking(&mut self, it: V, pos: u32, check: bool) {
        let wants = self.ask("%asyncCloses", &[it], pos);
        let (go, out) = (self.block(), self.block());
        self.end(Term::Br(wants, go, out));
        self.start(go);
        let r = self.emit(Op::Next(true), &[it], pos);
        self.waited();
        if check {
            self.ask("%asyncChecked", &[it, r], pos);
        }
        self.jump(out);
        self.start(out);
    }
}

/// What an async generator does around its body: it waits until it's asked for something, answers with what the body
/// returns or throws, and from then on says that it's over. Being told to return before the start or after the end
/// makes it wait for the value all the same. That can have its own `then` if anything in the program has.
pub(super) fn wrap(f: &mut Func, thens: bool) {
    let pos = f.pos;
    let at = |b: &B| Some((*b, f.b(*b).insts.iter().position(|&v| f.op(v) == &Op::Start)?));
    let (b, i) = f.rpo().iter().find_map(at).unwrap();
    let body = f.cut(b, i + 1);
    let all = split::reach(f, body);
    let [enter, failed, more, over, raise, leave, wait, refused] = [(); 8].map(|_| f.block());
    let ask = |f: &mut Func, b: B, go: B| {
        let y = f.push(b, Op::Turn, &[], Rep::None, pos);
        let m = f.push(b, Op::Mode, &[], Rep::None, pos);
        f.bm(b).term = Term::Cases(m, vec![(mode(THROW), raise), (mode(RETURN), leave)], go);
        y
    };
    let sent = [ask(f, b, enter), ask(f, more, over)];
    f.bm(enter).term = Term::Try(body, failed);
    for k in all {
        f.bm(k).handler.get_or_insert(failed);
        if let Term::Ret(Some(x)) = f.b(k).term {
            f.push(k, Op::Answer(true), &[x], Rep::None, pos);
            f.bm(k).term = Term::Jmp(more);
        }
    }
    for k in [failed, refused] {
        let e = f.push(k, Op::Caught, &[], Rep::None, pos);
        f.push(k, Op::Refuse, &[e], Rep::None, pos);
        f.bm(k).term = Term::Jmp(more);
    }
    let none = f.push(over, Op::Undef, &[], Rep::None, pos);
    f.push(over, Op::Answer(true), &[none], Rep::None, pos);
    f.bm(over).term = Term::Jmp(more);
    let y = f.push(raise, Op::Phi, &sent, Rep::None, pos);
    f.push(raise, Op::Refuse, &[y], Rep::None, pos);
    f.bm(raise).term = Term::Jmp(more);
    let y = f.push(leave, Op::Phi, &sent, Rep::None, pos);
    f.bm(leave).term = Term::Try(wait, refused);
    f.bm(wait).handler = Some(refused);
    let y = if thens {
        let g = f.push(wait, Op::Builtin(Bi::find("%adopt").unwrap()), &[], Rep::None, pos);
        let u = f.push(wait, Op::Undef, &[], Rep::None, pos);
        f.push(wait, Op::Call, &[g, u, y], Rep::None, pos)
    } else {
        y
    };
    let x = f.push(wait, Op::Await, &[y], Rep::None, pos);
    f.push(wait, Op::Answer(true), &[x], Rep::None, pos);
    f.bm(wait).term = Term::Jmp(more);
    [raise, leave].iter().for_each(|&k| f.bm(k).preds = smallvec![b, more]);
    f.cleanup();
}
