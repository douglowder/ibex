//! The compiler's one intermediate form: a control-flow graph in SSA form. The front end emits JavaScript-level
//! operations. Lowering replaces them with machine-level ones in a new graph of the same kind.

use crate::builtins::Bi;
use crate::rtsig::Rt;
use ibex4_abi::Store;
use rustc_hash::FxHashMap;
use smallvec::{SmallVec, smallvec};
use std::fmt::Write;
use std::sync::Arc;

pub type V = u32;
pub type B = u32;
pub type Atom = u32;
pub type FnId = u32;
pub type Args = SmallVec<[V; 3]>;
pub const NO_BLOCK: B = u32::MAX;

/// How a value is held in a register.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rep {
    None,
    I32,
    Bool,
    Ref,
    /// A value of any type, whose numbers are doubles.
    Any,
    /// The same, except that its numbers are tagged 32-bit integers.
    AnyI,
    /// The same, with numbers in either form, as the runtime returns them.
    Loose,
    F64,
    I64,
    Ptr,
    /// Two doubles.
    Vec,
}
impl Rep {
    pub fn float(self) -> bool {
        matches!(self, Rep::F64 | Rep::Vec)
    }
    pub fn wide(self) -> bool {
        matches!(self, Rep::Any | Rep::AnyI | Rep::Loose | Rep::I64 | Rep::Ptr | Rep::F64)
    }
    pub fn untyped(self) -> bool {
        matches!(self, Rep::Any | Rep::AnyI | Rep::Loose)
    }
}

/// A double, compared by bits.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct F(pub u64);
impl F {
    pub fn new(x: f64) -> F {
        F(x.to_bits())
    }
    pub fn get(self) -> f64 {
        f64::from_bits(self.0)
    }
}
impl std::fmt::Debug for F {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}", self.get())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Const {
    Undef,
    Null,
    Bool(bool),
    Num(F),
    Str(Atom),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinOp {
    Add, Sub, Mul, Div, Mod, Exp, And, Or, Xor, Shl, Shr, Ushr,
    Lt, Le, Gt, Ge, Eq, Ne, SEq, SNe, In, InstanceOf,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnOp {
    Neg, Plus, BitNot, Not, TypeOf, Inc, Dec, ToNumeric, ToStr, ToKey,
}

/// What a branch or a test proves about a value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Rk {
    Truthy,
    Falsy,
    Is(u16),
    Not(u16),
    /// One of these constants, or none of them.
    In(Arc<[Const]>),
    Out(Arc<[Const]>),
    /// An object with a property that satisfies this.
    Prop(Atom, Arc<Rk>),
    /// Compared with argument 1. The negative forms also hold when an operand is NaN.
    Lt, Le, Gt, Ge, NotLt, NotLe, NotGt, NotGe, Same,
    /// Compared with argument 2, once argument 1 has been added to it, taken from it, or it from argument 1.
    Plus(Arc<Rk>), Minus(Arc<Rk>), From(Arc<Rk>),
    /// The position of an iteration that isn't done.
    Index,
    /// Its properties are gone through, and argument 1 is the name of one.
    Lists,
    IsArray, NotArray, IsInstance, NotInstance,
    /// Objects that `typeof` calls "function", and the others.
    Callable, NotCallable,
    /// Values that `typeof` calls "object", and the others.
    Object, NotObject,
}
impl Rk {
    /// The comparison that holds with its sides changed over. None for anything else.
    pub fn swap(&self) -> Option<Rk> {
        use Rk::*;
        Some(match self {
            Lt => Gt,
            Le => Ge,
            Gt => Lt,
            Ge => Le,
            NotLt => NotGt,
            NotLe => NotGe,
            NotGt => NotLt,
            NotGe => NotLe,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Alu {
    Add, Sub, Mul, Div, Rem, And, Or, Xor, Shl, Sar, Shr,
    /// Bits that leave on the right come back on the left.
    Ror,
    /// The second operand's bits are turned over first.
    AndNot, OrNot,
    /// The upper half of the product of two numbers without signs.
    High,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fpu {
    Add, Sub, Mul, Div, Min, Max,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fun {
    Neg, Abs, Sqrt, Floor, Ceil, Trunc, Even,
    /// Replaces any NaN with the one NaN that can't be mistaken for a tag.
    Canon,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Conv {
    /// 32-bit integer, unsigned 32-bit integer, or 64-bit integer to double.
    I2F, L2F,
    /// Double to integer, when the range is known to fit.
    F2I, F2L,
    /// `ToInt32`.
    JsI32,
    Sext, Zext,
    /// The low 32 bits.
    Low,
    Bits2F, F2Bits,
    /// How many bits are 0 before the first 1, and the bytes in the opposite order.
    Clz, Rev,
    /// The bits of a single-precision number to a double, and back.
    Half2F, F2Half,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cc {
    Eq, Ne, Lt, Le, Gt, Ge, Lo, Ls, Hi, Hs,
    /// The floating-point tests that also hold when an operand is NaN.
    NotLt, NotLe, NotGt, NotGe,
    /// Some bit of a constant mask is set, or none is.
    Has, Lacks,
}
impl Cc {
    pub fn negate(self, float: bool) -> Cc {
        use Cc::*;
        match self {
            Eq => Ne,
            Ne => Eq,
            Lt if float => NotLt,
            Le if float => NotLe,
            Gt if float => NotGt,
            Ge if float => NotGe,
            NotLt => Lt,
            NotLe => Le,
            NotGt => Gt,
            NotGe => Ge,
            Lt => Ge,
            Le => Gt,
            Gt => Le,
            Ge => Lt,
            Lo => Hs,
            Hs => Lo,
            Hi => Ls,
            Ls => Hi,
            Has => Lacks,
            Lacks => Has,
        }
    }
    pub fn swap(self) -> Cc {
        use Cc::*;
        match self {
            Eq | Ne | Has | Lacks => self,
            Lt => Gt, Gt => Lt, Le => Ge, Ge => Le, Lo => Hi, Hi => Lo, Ls => Hs, Hs => Ls,
            NotLt => NotGt, NotGt => NotLt, NotLe => NotGe, NotGe => NotLe,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tag {
    Int, Ref, Double,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mt {
    I8, U8, I16, U16, W, D, F32, F64,
    /// A double from a typed array, where a NaN can have any bits.
    Raw,
    Q,
}
impl Mt {
    pub fn size(self) -> u32 {
        match self {
            Mt::I8 | Mt::U8 => 1,
            Mt::I16 | Mt::U16 => 2,
            Mt::W | Mt::F32 => 4,
            Mt::D | Mt::F64 | Mt::Raw => 8,
            Mt::Q => 16,
        }
    }
    pub fn of(s: Store) -> Mt {
        match s {
            Store::I32 | Store::Ref => Mt::W,
            Store::F64 => Mt::F64,
            Store::Any => Mt::D,
        }
    }
}

/// Which memory an access can touch. Accesses in different classes never overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Alias {
    /// Never changes once written: string bytes, captured constants, new objects' headers before they escape.
    Frozen,
    Vm,
    Global(u32),
    Shape,
    Meta,
    Field(Atom),
    /// A property whose name is only known when the program runs.
    Fields,
    /// Array memory is told apart by class: arrays that no access can confuse are in different classes.
    ArrLen(u32),
    ArrStore(u32),
    Elem(u32),
    /// Which keys are in a `Map` or `Set`, and what belongs to them.
    Keys,
    Entry,
    /// How far an iterator is.
    Iter,
    /// Where a regular expression goes on.
    Last,
    /// Promises, and how many jobs are waiting.
    Promise,
    Jobs,
    Cell(u32),
    /// Captured variable `i` of a function's closure objects. Written only when the closure is made.
    Cap(FnId, u32),
    Other,
}

impl Alias {
    /// Can these be the same memory?
    pub fn meets(self, o: Alias) -> bool {
        self == o || matches!((self, o), (Alias::Field(_), Alias::Fields) | (Alias::Fields, Alias::Field(_)))
    }
}

/// A comparison in a chain: whether it joins the answer so far with "and" rather than "or", whether it should hold
/// rather than fail, and what it is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Link {
    pub and: bool,
    pub yes: bool,
    pub op: Op,
}
pub type Chain = Arc<[Link]>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    // ----- both levels -----
    Num(F),
    Param(u16),
    This,
    /// The running function's own object.
    SelfFn,
    Phi,
    Copy,
    SlotLoad(u16),
    SlotStore(u16),
    Caught,

    // ----- JavaScript level -----
    Str(Atom),
    Sym(Atom),
    Undef,
    Null,
    Bool(bool),
    Empty,
    Rest(u16),
    Refine(Rk),
    GetGlobal(u32),
    SetGlobal(u32),
    /// The declaration itself: ends the global's dead zone.
    InitGlobal(u32),
    /// Where a `var` begins to be `undefined`, until its declaration runs.
    Hoist(u32),
    NewCell,
    GetCell,
    SetCell,
    CheckInit(Atom),
    Capture(u16),
    Closure(FnId),
    /// Constructor and prototype for a class. Arguments: the parent, if any, then captured variables of the
    /// constructor and of each method in order.
    Class(u32),
    /// Gives an object a getter (1) or a setter (2). If that captures variables, the object also has it under the last
    /// name, so that compiled code can call it at once.
    DefMethod(Atom, u8, Option<Atom>),
    NewObj(Arc<[Atom]>),
    CopyProps,
    /// The object that a literal with spreads made, now that everything in it is there. Then come all its values.
    Made,
    /// Everything in an object except these names, and those in a list of keys, if there's a second argument.
    ObjRest(Arc<[Atom]>),
    GetProp(Atom),
    SetProp(Atom),
    /// Defines rather than assigns: ignores setters and prototypes.
    DefProp(Atom),
    GetElem,
    SetElem,
    DefElem,
    DelProp(Atom),
    DelElem,
    NewArr,
    ArrPush,
    ArrSpread,
    Bin(BinOp),
    Un(UnOp),
    /// Callee, `this`, arguments.
    Call,
    /// An array with everything a value yields. If the value is an array, that's the value itself, so nothing may
    /// change it before the result is used.
    Items,
    /// Callee, `this`, the first arguments, and an array with the rest.
    CallSpread,
    New,
    /// The class, the first arguments, and an array with the rest.
    NewSpread,
    /// The parent constructor, called on `this`.
    SuperCall,
    SuperSpread,
    /// The same with the running constructor's own arguments, for a class that doesn't write a constructor.
    SuperForward,
    SuperGet(Atom),
    Builtin(Bi),
    /// Reading a name that doesn't exist: throws.
    NoName(Atom),
    /// Something the compiler doesn't have yet, which it names. A program that gets here can't go on, unless there are
    /// two arguments, and they're the same.
    Stop(Atom),
    Regex(Atom, Atom),
    IterInit,
    IterDone,
    IterValue,
    IterTake,
    IterRest,
    IterClose,
    /// The names a `for-in` loop visits, as an array.
    ForInKeys,
    /// Checks that the loop should still visit this name.
    ForInHas,
    /// Waits for a promise, until its function is split in two. After that:
    Await,
    /// Can the function go on with this at once? Only if it isn't a promise without an answer, nothing else is waiting
    /// to run, and this isn't the function's first run, whose caller must go on first.
    Ready,
    /// A promise's answer, or the value itself for anything else.
    Settled,
    /// Makes a function's object wait. The name stands for what will be sent, but nothing is kept under it.
    Park(Atom),
    /// What was sent, or an exception.
    Sent(Atom),
    /// Runs the second half for the first time, and for an async function tells it whether it may go on.
    Step,
    /// Whether the caller allows that (see `abi::vm::MAY`).
    May,
    /// Asks an asynchronous iteration for its next item, or to stop if this says so, and waits for the answer. After its
    /// function is split: asks on behalf of the function's object. The name stands for the answer, as in `Park`.
    Next(bool),
    Ask(Atom, bool),
    /// Gives whoever has waited longest for an async generator an item or, if this says so, what it returned.
    Answer(bool),
    /// The same with an exception.
    Refuse,
    /// Waits until an async generator is asked for more, unless somebody waits already, and gives what they sent. After
    /// the generator is split: does somebody wait, what the first of them sent, and how to go on, which are like the
    /// result of a `Mode`.
    Turn,
    Asked,
    First(Atom),
    FirstMode,
    /// What came with a request that it waited for.
    Got(Atom),
    NewPromise,
    Resolve,
    Reject,
    /// Gives a value, and gets the one that `next` was called with.
    Yield,
    /// Straight after a `Yield`: 0 to go on, 1 to throw the value it gave, 2 to return it. After a `Turn`, as in `abi`.
    Mode,
    /// The end of the parameters, where a generator's object is made.
    Start,
    /// A generator's object, with values for some of its properties. The rest have none until something is kept there.
    Frame(Arc<[Atom]>),
    Keep(Atom),
    Take(Atom),
    /// Notes that the generator is running, and that an exception ended it.
    Begin,
    Fail,
    /// Throws, because the generator is running already.
    Busy,
    /// `throw` and `return` on something being iterated: is it finished?
    IterThrow,
    IterReturn,
    /// Ends an iteration because of an exception, which matters more than anything that goes wrong here.
    IterFail,
    /// What a finished iteration returned, or the second argument for things that don't.
    IterResult,

    // ----- machine level -----
    I(i64),
    A(Alu),
    AK(Alu, i64),
    /// Second operand shifted left first.
    AShl(Alu, u8),
    /// `a * b + c`, `c - a * b`. The second also for doubles, rounded once.
    MAdd,
    MSub,
    FA(Fpu),
    F1(Fun),
    Conv(Conv),
    Cmp(Cc, Rep),
    CmpK(Cc, Rep, i64),
    Tag(Tag),
    Sel,
    Not,
    /// Address of an object, and back.
    PtrOf,
    RefOf,
    VmPtr(u32),
    Ld(Mt, i32, Alias),
    LdX(Mt, Alias),
    St(Mt, i32, Alias),
    StX(Mt, Alias),
    /// An object of this size. Its memory is not cleared.
    Alloc(u32),
    /// Records that the object at this offset from a pointer now refers to another one.
    Barrier(i32),
    CallFn(FnId),
    CallRt(Rt),
    /// The text of all these, one after another: references to strings, numbers, and untyped values that aren't
    /// objects. The back end chooses what to call for it.
    Join,
    /// A string of two to seven characters that take one byte each, or of up to fifteen: a word with the first ones, for
    /// longer strings another one, how many there are, and the hash or 0. The back end makes the object, if one is needed.
    Short(bool),
    /// The string for one character.
    Char,
    /// The character that a string consists of, if it's one that takes one byte. For any other reference, some number
    /// above 255.
    Code,
    Poll,
    /// Two equal doubles, arithmetic on each of a pair, and a pair times a single double.
    Dup,
    VA(Fpu),
    V1(Fun),
    VMul,

    // ----- chosen just before registers are assigned -----
    /// Load from the start of the object a reference names.
    LdR(Mt, Alias),
    /// A comparison and the choice it makes: operands, then the two values.
    SelCmp(Cc, Rep),
    /// The flag adds one to the false arm at the result width.
    SelCmpK(Cc, Rep, i64, bool),
    SelTag(Tag),
    /// Several comparisons at once: their operands in order. Then the same with two values to choose from.
    All(Chain),
    SelAll(Chain),
    /// The string itself, unless it is a rope.
    Flat,
    /// The entry for a key in a table, or 0: the table, its mask, the key's hash and the key. Says whether that is a
    /// string, whose hash is 0 until something works it out.
    Find(bool),
    /// Sets up the stack frame.
    Enter,
    Spill(u32),
    Reload(u32),
}
impl Op {
    /// An ordinary call: it may use any register that calls don't preserve.
    pub fn calls(&self) -> bool {
        matches!(self, Op::CallFn(_) | Op::CallRt(_) | Op::Join)
    }
    pub fn constant(&self) -> bool {
        matches!(self, Op::I(_) | Op::Num(_))
    }
    /// Does this JavaScript-level instruction give a value, rather than only doing something?
    pub fn gives(&self) -> bool {
        use Op::*;
        !matches!(self, SlotStore(_) | Keep(_) | Begin | Fail | Park(_) | Step | Resolve | Reject | Ask(..) | Answer(_) | Refuse | SetGlobal(_) | InitGlobal(_) | Hoist(_) | SetCell | SetProp(_) | DefProp(_) | SetElem | DefElem | DefMethod(..) | CopyProps | ArrPush | ArrSpread | IterClose | IterFail)
    }
}

#[derive(Clone, Debug)]
pub struct Inst {
    pub op: Op,
    pub a: Args,
    pub rep: Rep,
    /// Source offset, for error messages.
    pub pos: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Term {
    None,
    Jmp(B),
    Br(V, B, B),
    /// Fused comparison: condition, operand type, operands (second is a constant when `Err`), targets.
    BrCmp(Cc, Rep, V, Result<V, i64>, B, B),
    /// Branch on a value's tag.
    BrTag(Tag, V, B, B),
    /// Several comparisons, and their operands.
    BrAll(Chain, Args, B, B),
    /// JavaScript `switch` on constants.
    Cases(V, Vec<(Const, B)>, B),
    /// Jump table for `value - base`. The default is absent when the value is known to be in range.
    Table(V, i64, Vec<B>, Option<B>),
    Ret(Option<V>),
    Throw(V),
    /// Enters a protected region: body, handler.
    Try(B, B),
    Dead,
}
impl Term {
    pub fn succs(&self) -> SmallVec<[B; 2]> {
        match self {
            Term::Jmp(b) => smallvec![*b],
            Term::Br(_, t, f) | Term::BrCmp(_, _, _, _, t, f) | Term::BrTag(_, _, t, f) | Term::BrAll(_, _, t, f) | Term::Try(t, f) => smallvec![*t, *f],
            Term::Cases(_, c, d) => c.iter().map(|x| x.1).chain([*d]).collect(),
            Term::Table(_, _, t, d) => t.iter().copied().chain(*d).collect(),
            _ => smallvec![],
        }
    }
    pub fn map_succs(&mut self, mut f: impl FnMut(B) -> B) {
        match self {
            Term::Jmp(b) => *b = f(*b),
            Term::Br(_, t, e) | Term::BrCmp(_, _, _, _, t, e) | Term::BrTag(_, _, t, e) | Term::BrAll(_, _, t, e) | Term::Try(t, e) => {
                *t = f(*t);
                *e = f(*e);
            }
            Term::Cases(_, c, d) => {
                c.iter_mut().for_each(|x| x.1 = f(x.1));
                *d = f(*d);
            }
            Term::Table(_, _, t, d) => {
                t.iter_mut().for_each(|x| *x = f(*x));
                if let Some(d) = d {
                    *d = f(*d);
                }
            }
            _ => {}
        }
    }
    pub fn uses(&self) -> SmallVec<[V; 2]> {
        match self {
            Term::Br(v, ..) | Term::BrTag(_, v, ..) | Term::Cases(v, ..) | Term::Table(v, ..) | Term::Throw(v) | Term::Ret(Some(v)) => smallvec![*v],
            Term::BrCmp(_, _, a, Ok(b), ..) => smallvec![*a, *b],
            Term::BrCmp(_, _, a, ..) => smallvec![*a],
            Term::BrAll(_, a, ..) => a.iter().copied().collect(),
            _ => smallvec![],
        }
    }
    pub fn map_uses(&mut self, mut f: impl FnMut(V) -> V) {
        match self {
            Term::Br(v, ..) | Term::BrTag(_, v, ..) | Term::Cases(v, ..) | Term::Table(v, ..) | Term::Throw(v) | Term::Ret(Some(v)) => *v = f(*v),
            Term::BrCmp(_, _, a, b, ..) => {
                *a = f(*a);
                if let Ok(b) = b {
                    *b = f(*b);
                }
            }
            Term::BrAll(_, a, ..) => a.iter_mut().for_each(|x| *x = f(*x)),
            _ => {}
        }
    }
}

#[derive(Clone, Debug)]
pub struct Block {
    pub insts: Vec<V>,
    pub preds: SmallVec<[B; 2]>,
    pub term: Term,
    /// Where an exception raised here is caught.
    pub handler: Option<B>,
    /// Rarely runs: laid out away from the rest and never a reason to keep something in a register.
    pub cold: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FnKind {
    Main, Plain, Arrow, Method, Ctor, DerivedCtor,
}
/// Whether a function runs from start to end, or stops on the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steps {
    One,
    Yields,
    Awaits,
    Both,
}
impl Steps {
    pub fn of(generator: bool, is_async: bool) -> Steps {
        match (generator, is_async) {
            (false, false) => Steps::One,
            (true, false) => Steps::Yields,
            (false, true) => Steps::Awaits,
            (true, true) => Steps::Both,
        }
    }
}
/// What the two halves of a generator share: the function that makes its object, and the one that goes on from where
/// it stopped.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gen {
    pub resume: FnId,
    /// The function that makes a generator throw or return, a copy of the one that goes on.
    pub stop: FnId,
    /// The object's properties. The first holds what a generator gave last, the second what it returned, or an async
    /// function's promise, and the third where it is.
    pub names: Vec<Atom>,
    /// The third property's value once it has finished. One more means that it's running.
    pub done: u32,
    /// Something in it may have to run when it's told to stop early.
    pub careful: bool,
    /// It stops to wait for promises, and only the runtime goes on with it.
    pub waits: bool,
    /// An async generator, which answers one request after the other. Of its first two names, which nothing is stored
    /// under, one stands for the items it gives and the other for the objects that say so. The fourth stands for what
    /// it's sent.
    pub stream: bool,
}
impl Gen {
    pub fn value(&self) -> Atom {
        self.names[0]
    }
    pub fn result(&self) -> Atom {
        self.names[1]
    }
    pub fn state(&self) -> Atom {
        self.names[2]
    }
}

#[derive(Clone, Debug)]
pub struct Func {
    pub name: String,
    pub kind: FnKind,
    pub steps: Steps,
    pub halves: Option<Arc<Gen>>,
    /// The class it was written in, for `super`, and whether it's static.
    pub class: Option<(u32, bool)>,
    /// How many arguments it says it expects, and what kind of function it prints as (`abi::FN_PLAIN`...).
    pub expects: u16,
    pub sort: u32,
    /// Its name is only known when the program runs.
    pub nameless: bool,
    /// It looks at `new.target`.
    pub target: bool,
    /// Part of the library written in JavaScript. Such a function only uses positions where an array has elements,
    /// unless a callback changed the array. That is checked when it runs.
    pub ours: bool,
    /// What a method calls itself that belongs to one of the language's own classes written in JavaScript.
    pub native: Option<Atom>,
    /// The scope it was written as, whether it runs at most once, and the scope of a function that has run once this
    /// one returns.
    pub scope: u32,
    pub once: bool,
    pub after: Option<u32>,
    /// How the program writes what a call calls or a loop goes over, for the error if it can't.
    pub said: FxHashMap<V, Atom>,
    /// Calls whose result is waited for at once, with what this function was told about going on.
    pub direct: FxHashMap<V, V>,
    pub blocks: Vec<Block>,
    pub insts: Vec<Inst>,
    pub nparams: u16,
    pub nslots: u16,
    /// Machine-level signature, set by lowering.
    pub params: Vec<Rep>,
    pub ret: Rep,
    pub pos: u32,
    /// What is known about integer and reference values, inclusive.
    pub range: FxHashMap<V, (i64, i64)>,
    /// Can be running more than once at a time, so it checks the stack.
    pub recursive: bool,
    /// A double can be a NaN that looks like a tagged value, as long as only calculations see it, which give the
    /// ordinary one. So `x - 0` isn't always as good as `x`.
    pub odd_nans: bool,
}

impl Func {
    /// Without a prototype, unlike what is written as `function` and isn't async, and unlike generators.
    pub fn bare(&self) -> bool {
        matches!(self.sort, ibex4_abi::FN_ASYNC | ibex4_abi::FN_BOUND) || self.sort == ibex4_abi::FN_PLAIN && matches!(self.kind, FnKind::Arrow | FnKind::Method)
    }
    pub fn new(name: String, kind: FnKind) -> Func {
        Func {
            name,
            kind,
            steps: Steps::One,
            halves: None,
            class: None,
            expects: 0,
            sort: 0,
            nameless: false,
            target: false,
            scope: u32::MAX,
            once: false,
            after: None,
            ours: false,
            native: None,
            said: Default::default(),
            direct: Default::default(),
            blocks: vec![Block { insts: vec![], preds: smallvec![], term: Term::None, handler: None, cold: false }],
            insts: vec![],
            nparams: 0,
            nslots: 0,
            params: vec![],
            ret: Rep::None,
            pos: 0,
            range: Default::default(),
            recursive: false,
            odd_nans: false,
        }
    }
    pub fn block(&mut self) -> B {
        self.blocks.push(Block { insts: vec![], preds: smallvec![], term: Term::None, handler: None, cold: false });
        self.blocks.len() as B - 1
    }
    pub fn inst(&mut self, op: Op, a: Args, rep: Rep, pos: u32) -> V {
        self.insts.push(Inst { op, a, rep, pos });
        self.insts.len() as V - 1
    }
    pub fn push(&mut self, b: B, op: Op, a: &[V], rep: Rep, pos: u32) -> V {
        let v = self.inst(op, a.into(), rep, pos);
        self.blocks[b as usize].insts.push(v);
        v
    }
    pub fn op(&self, v: V) -> &Op {
        &self.insts[v as usize].op
    }
    pub fn args(&self, v: V) -> &[V] {
        &self.insts[v as usize].a
    }
    pub fn rep(&self, v: V) -> Rep {
        self.insts[v as usize].rep
    }
    pub fn b(&self, b: B) -> &Block {
        &self.blocks[b as usize]
    }
    pub fn bm(&mut self, b: B) -> &mut Block {
        &mut self.blocks[b as usize]
    }
    pub fn int(&self, v: V) -> Option<i64> {
        if let Op::I(n) = self.op(v) { Some(*n) } else { None }
    }

    /// Reachable blocks in reverse postorder.
    pub fn rpo(&self) -> Vec<B> {
        let next = |b: B| {
            let mut s = self.b(b).term.succs();
            if self.odds(b).is_some_and(|x| x < 0.5) {
                s.swap(0, 1);
            }
            s
        };
        let mut seen = vec![false; self.blocks.len()];
        let mut out = vec![];
        let mut stack: Vec<(B, SmallVec<[B; 2]>, usize)> = vec![(0, next(0), 0)];
        seen[0] = true;
        while let Some((b, succs, i)) = stack.last_mut() {
            // The last successor is visited first, so that the likely one follows its block in the result.
            if *i < succs.len() {
                let s = succs[succs.len() - 1 - *i];
                *i += 1;
                if !seen[s as usize] {
                    seen[s as usize] = true;
                    stack.push((s, next(s), 0));
                }
            } else {
                out.push(*b);
                stack.pop();
            }
        }
        out.reverse();
        out
    }

    /// How likely the first way out of a block with two is, if there's anything to go by: a value is seldom the one
    /// constant or the one object that it's compared with, and not often in one short range.
    pub fn odds(&self, b: B) -> Option<f64> {
        let (c, r, x) = match self.b(b).term {
            Term::Br(c, ..) => match *self.op(c) {
                Op::Cmp(k, r) | Op::CmpK(k, r, _) => (k, r, self.args(c)[0]),
                _ => return None,
            },
            Term::BrCmp(c, r, x, ..) => (c, r, x),
            _ => return None,
        };
        // Some have only a few values to choose from.
        let equal = match *self.op(x) {
            _ if r == Rep::Bool => return None,
            Op::AK(Alu::And, m) => 0.5f64.powi(m.count_ones() as i32),
            Op::AK(Alu::Rem, m) => 1.0 / m.unsigned_abs().max(2) as f64,
            _ => 0.2,
        };
        match c {
            _ if equal >= 0.5 => None,
            Cc::Eq => Some(equal.max(0.2)),
            Cc::Ne => Some(1.0 - equal.max(0.2)),
            Cc::Ls => Some(0.4),
            Cc::Hi => Some(0.6),
            _ => None,
        }
    }

    /// Drops unreachable blocks, rebuilds predecessor lists and keeps phi arguments in step with them.
    pub fn cleanup(&mut self) {
        let order = self.rpo();
        let mut live = vec![false; self.blocks.len()];
        order.iter().for_each(|&b| live[b as usize] = true);
        let mut preds: Vec<SmallVec<[B; 2]>> = vec![smallvec![]; self.blocks.len()];
        for &b in &order {
            for s in self.b(b).term.succs() {
                preds[s as usize].push(b);
            }
        }
        for i in 0..self.blocks.len() {
            if !live[i] {
                self.blocks[i].insts.clear();
                self.blocks[i].term = Term::Dead;
                self.blocks[i].preds.clear();
                continue;
            }
            let old = std::mem::take(&mut self.blocks[i].preds);
            let new = &preds[i];
            if old != *new {
                // Same predecessor twice means two edges; match them up in order.
                let mut used = vec![false; old.len()];
                let map: Vec<Option<usize>> = new
                    .iter()
                    .map(|p| {
                        let k = (0..old.len()).find(|&k| old[k] == *p && !used[k]);
                        if let Some(k) = k {
                            used[k] = true;
                        }
                        k
                    })
                    .collect();
                for &v in &self.blocks[i].insts {
                    if self.insts[v as usize].op != Op::Phi {
                        continue;
                    }
                    let a = std::mem::take(&mut self.insts[v as usize].a);
                    self.insts[v as usize].a =
                        map.iter().map(|k| a[k.unwrap_or_else(|| panic!("{}: phi v{v} in b{i} has no value for a new edge", self.name))]).collect();
                }
            }
            self.blocks[i].preds = preds[i].clone();
        }
    }

    /// Could a load reach outside the cage if it ran before the tests that guard it? A place counted from an address by
    /// something that was read or computed can be anywhere, one at a known distance can't.
    pub fn wild(&self, v: V) -> bool {
        let Op::Ld(..) = self.op(v) else { return matches!(self.op(v), Op::LdX(..)) };
        let mut p = self.args(v)[0];
        while matches!(self.op(p), Op::A(Alu::Add) | Op::AK(Alu::Add, _)) {
            p = self.args(p)[0];
        }
        matches!(self.op(p), Op::AShl(..))
    }
    /// Moves instructions to the end of a block where they may run although the program didn't get to them. What was
    /// known about their values held only where they were.
    pub fn early(&mut self, b: B, list: Vec<V>) {
        list.iter().for_each(|v| { self.range.remove(v); });
        self.bm(b).insts.extend(list);
    }
    /// How many instructions copying parts of the function may add.
    pub fn room(&self) -> usize {
        400.max(2 * self.blocks.iter().map(|b| b.insts.len()).sum::<usize>())
    }
    /// Follows a replacement map to its end and rewrites every use.
    pub fn replace(&mut self, map: &FxHashMap<V, V>) {
        if map.is_empty() {
            return;
        }
        let find = |mut v: V| {
            while let Some(&w) = map.get(&v) {
                v = w;
            }
            v
        };
        for i in &mut self.insts {
            i.a.iter_mut().for_each(|x| *x = find(*x));
        }
        for b in &mut self.blocks {
            b.insts.retain(|v| !map.contains_key(v));
            b.term.map_uses(find);
        }
    }

    /// Removes phis whose arguments are all one value, or themselves.
    /// Numbers blocks and values in the order they run, leaving out those that are gone. What's kept for each number,
    /// for each block, then takes no more room than it has to.
    pub fn compact(&mut self) {
        let order = self.rpo();
        let mut blocks = vec![NO_BLOCK; self.blocks.len()];
        order.iter().enumerate().for_each(|(i, &b)| blocks[b as usize] = i as B);
        let list: Vec<V> = order.iter().flat_map(|&b| self.b(b).insts.iter().copied()).collect();
        let mut vals = vec![V::MAX; self.insts.len()];
        list.iter().enumerate().for_each(|(i, &v)| vals[v as usize] = i as V);
        self.insts = list.iter().map(|&v| self.insts[v as usize].clone()).collect();
        self.insts.iter_mut().for_each(|i| i.a.iter_mut().for_each(|x| *x = vals[*x as usize]));
        self.blocks = order.iter().map(|&b| self.b(b).clone()).collect();
        for b in &mut self.blocks {
            b.insts.iter_mut().for_each(|v| *v = vals[*v as usize]);
            b.preds.iter_mut().for_each(|p| *p = blocks[*p as usize]);
            b.handler = b.handler.map(|h| blocks[h as usize]).filter(|&h| h != NO_BLOCK);
            b.term.map_uses(|v| vals[v as usize]);
            b.term.map_succs(|s| blocks[s as usize]);
        }
        let there = |v: V| Some(vals[v as usize]).filter(|&v| v != V::MAX);
        self.range = self.range.iter().filter_map(|(&v, &r)| Some((there(v)?, r))).collect();
        self.said = self.said.iter().filter_map(|(&v, &a)| Some((there(v)?, a))).collect();
        self.direct = self.direct.iter().filter_map(|(&v, &x)| Some((there(v)?, there(x)?))).collect();
    }
    pub fn trivial_phis(&mut self) {
        loop {
            let mut map = FxHashMap::default();
            let find = |map: &FxHashMap<V, V>, mut v: V| {
                while let Some(&w) = map.get(&v) {
                    v = w;
                }
                v
            };
            for b in 0..self.blocks.len() {
                for &v in &self.blocks[b].insts {
                    if self.insts[v as usize].op != Op::Phi {
                        continue;
                    }
                    let mut one = None;
                    let mut many = false;
                    for &x in &self.insts[v as usize].a {
                        let x = find(&map, x);
                        if x == v || Some(x) == one {
                            continue;
                        }
                        many |= one.is_some();
                        one = Some(x);
                    }
                    if let (Some(x), false) = (one, many) {
                        map.insert(v, x);
                    }
                }
            }
            if map.is_empty() {
                return;
            }
            self.replace(&map);
        }
    }

    pub fn add_edge(&mut self, from: B, to: B) {
        self.bm(to).preds.push(from);
    }
    /// Moves what follows the first `n` instructions of a block, and its end, to a new block. The two aren't joined.
    pub fn cut(&mut self, b: B, n: usize) -> B {
        let next = self.block();
        let rest = self.bm(b).insts.split_off(n);
        let term = std::mem::replace(&mut self.bm(b).term, Term::None);
        for s in term.succs() {
            self.bm(s).preds.iter_mut().filter(|p| **p == b).for_each(|p| *p = next);
        }
        let (cold, handler) = (self.b(b).cold, self.b(b).handler);
        let k = self.bm(next);
        (k.insts, k.term, k.cold, k.handler) = (rest, term, cold, handler);
        next
    }
    /// Do exceptions arrive at this block?
    pub fn catches(&self, b: B) -> bool {
        self.b(b).preds.iter().any(|&p| matches!(self.b(p).term, Term::Try(_, h) if h == b))
    }
    /// Puts an empty block on an edge.
    pub fn split_edge(&mut self, from: B, k: usize) -> B {
        let to = self.b(from).term.succs()[k];
        let n = self.block();
        // Only a `Try` itself can lead into one, so a block between them is part of it already.
        let enters = k == 0 && matches!(self.b(from).term, Term::Try(..));
        let (cold, handler) = (self.b(to).cold, self.b(if enters { to } else { from }).handler);
        self.bm(n).cold = cold;
        self.bm(n).handler = handler;
        self.bm(n).term = Term::Jmp(to);
        self.bm(n).preds.push(from);
        let nth = self.b(from).term.succs()[..k].iter().filter(|&&s| s == to).count();
        let mut i = 0;
        self.bm(from).term.map_succs(|s| {
            i += 1;
            if i - 1 == k { n } else { s }
        });
        let p = self.b(to).preds.iter().enumerate().filter(|x| *x.1 == from).nth(nth).unwrap().0;
        self.bm(to).preds[p] = n;
        n
    }

    pub fn dump(&self, names: &dyn Fn(Atom) -> String) -> String {
        let mut s = format!("function {} {:?} params {:?} -> {:?}\n", self.name, self.kind, self.params, self.ret);
        for b in self.rpo() {
            let k = self.b(b);
            let _ = writeln!(s, "b{b}:{}{}  <- {:?}", if k.cold { " cold" } else { "" }, k.handler.map_or(String::new(), |h| format!(" catch b{h}")), k.preds);
            for &v in &k.insts {
                let i = &self.insts[v as usize];
                let mut op = format!("{:?}", i.op);
                match &i.op {
                    Op::GetProp(a) | Op::SetProp(a) | Op::DefProp(a) | Op::Str(a) | Op::Sym(a) | Op::DelProp(a) => {
                        op = format!("{}.{}", op.split('(').next().unwrap(), names(*a));
                    }
                    _ => {}
                }
                let args: Vec<String> = i.a.iter().map(|x| format!("v{x}")).collect();
                let _ = writeln!(s, "    v{v}: {:?} = {op} {}", i.rep, args.join(" "));
            }
            let _ = writeln!(s, "    {:?}", k.term);
        }
        s
    }
}

/// How many times each value is used.
pub fn uses(f: &Func) -> Vec<u32> {
    let mut n = vec![0; f.insts.len()];
    for b in &f.blocks {
        for &v in &b.insts {
            f.args(v).iter().for_each(|&x| n[x as usize] += 1);
        }
        b.term.uses().iter().for_each(|&x| n[x as usize] += 1);
    }
    n
}
/// Has the instruction no effect besides its value?
pub fn pure(op: &Op) -> bool {
    match op {
        Op::SlotStore(_) | Op::St(..) | Op::StX(..) | Op::Barrier(_) | Op::CallFn(_) | Op::Poll | Op::Alloc(_) | Op::Enter | Op::Spill(_) | Op::Caught => false,
        Op::CallRt(r) => !r.has('w') && !r.has('t') && (r.has('p') || r.has('r')),
        _ => true,
    }
}
/// Can the instruction go if nothing uses its value? What it gives may depend on when it runs.
fn idle(op: &Op) -> bool {
    match op {
        Op::CallRt(Rt::text_done | Rt::put_int | Rt::put_num) => false,
        Op::CallRt(r) => r.sig().ret != Rep::None && !r.has('w') && !r.has('t'),
        _ => pure(op),
    }
}
/// Removes instructions whose values nothing uses.
pub fn sweep(f: &mut Func) {
    let mut live = vec![false; f.insts.len()];
    let mut work: Vec<V> = f.blocks.iter().flat_map(|b| b.insts.iter().copied().filter(|&v| !idle(f.op(v))).chain(b.term.uses())).collect();
    while let Some(v) = work.pop() {
        if !std::mem::replace(&mut live[v as usize], true) {
            work.extend_from_slice(f.args(v));
        }
    }
    f.blocks.iter_mut().for_each(|b| b.insts.retain(|&v| live[v as usize]));
}

/// Immediate dominators and preorder numbers, over reachable blocks.
pub struct Dom {
    pub order: Vec<B>,
    pub pos: Vec<u32>,
    pub idom: Vec<B>,
    pre: Vec<u32>,
    last: Vec<u32>,
}
impl Dom {
    pub fn new(f: &Func) -> Dom {
        let order = f.rpo();
        let n = f.blocks.len();
        let mut pos = vec![u32::MAX; n];
        order.iter().enumerate().for_each(|(i, &b)| pos[b as usize] = i as u32);
        let mut idom = vec![NO_BLOCK; n];
        idom[0] = 0;
        let mut changed = true;
        while changed {
            changed = false;
            for &b in &order[1..] {
                let mut d = NO_BLOCK;
                for &p in &f.b(b).preds {
                    if pos[p as usize] == u32::MAX || idom[p as usize] == NO_BLOCK {
                        continue;
                    }
                    if d == NO_BLOCK {
                        d = p;
                        continue;
                    }
                    let (mut x, mut y) = (p, d);
                    while x != y {
                        while pos[x as usize] > pos[y as usize] {
                            x = idom[x as usize];
                        }
                        while pos[y as usize] > pos[x as usize] {
                            y = idom[y as usize];
                        }
                    }
                    d = x;
                }
                if idom[b as usize] != d {
                    idom[b as usize] = d;
                    changed = true;
                }
            }
        }
        // Number the tree so that ancestry is two comparisons.
        let mut kids: Vec<Vec<B>> = vec![vec![]; n];
        for &b in &order[1..] {
            kids[idom[b as usize] as usize].push(b);
        }
        let (mut pre, mut last) = (vec![0; n], vec![0; n]);
        let mut t = 0;
        let mut stack = vec![(0u32, 0usize)];
        while let Some((b, i)) = stack.last_mut() {
            if *i == 0 {
                pre[*b as usize] = t;
                t += 1;
            }
            if let Some(&k) = kids[*b as usize].get(*i) {
                *i += 1;
                stack.push((k, 0));
            } else {
                last[*b as usize] = t;
                stack.pop();
            }
        }
        Dom { order, pos, idom, pre, last }
    }
    pub fn dominates(&self, a: B, b: B) -> bool {
        let (a, b) = (a as usize, b as usize);
        self.pre[a] <= self.pre[b] && self.pre[b] < self.last[a]
    }
    pub fn reachable(&self, b: B) -> bool {
        self.pos[b as usize] != u32::MAX
    }
}

/// Natural loops, innermost last. Loops that share a header are one loop.
pub struct Loops {
    pub header: Vec<B>,
    pub parent: Vec<Option<usize>>,
    pub blocks: Vec<Vec<B>>,
    /// The innermost loop each block is in.
    pub of: Vec<Option<usize>>,
    pub depth: Vec<u32>,
}
impl Loops {
    pub fn new(f: &Func, d: &Dom) -> Loops {
        let mut l = Loops { header: vec![], parent: vec![], blocks: vec![], of: vec![None; f.blocks.len()], depth: vec![0; f.blocks.len()] };
        // An exception that a loop catches goes on with the loop, so what raises it is part of the loop.
        let mut thrown: FxHashMap<B, Vec<B>> = Default::default();
        for &b in &d.order {
            f.b(b).handler.into_iter().for_each(|h| thrown.entry(h).or_default().push(b));
        }
        for &h in &d.order {
            let mut work: Vec<B> = f.b(h).preds.iter().copied().filter(|&p| d.reachable(p) && d.dominates(h, p)).collect();
            if work.is_empty() {
                continue;
            }
            let id = l.header.len();
            let mut body = vec![h];
            let mut seen = vec![false; f.blocks.len()];
            seen[h as usize] = true;
            while let Some(b) = work.pop() {
                if std::mem::replace(&mut seen[b as usize], true) {
                    continue;
                }
                body.push(b);
                work.extend(f.b(b).preds.iter().filter(|&&p| d.reachable(p)));
                work.extend(thrown.get(&b).into_iter().flatten());
            }
            body.sort_by_key(|&b| d.pos[b as usize]);
            l.header.push(h);
            l.parent.push(l.of[h as usize]);
            for &b in &body {
                l.of[b as usize] = Some(id);
                l.depth[b as usize] += 1;
            }
            l.blocks.push(body);
        }
        l
    }
    pub fn contains(&self, l: usize, b: B) -> bool {
        let mut x = self.of[b as usize];
        while let Some(y) = x {
            if y == l {
                return true;
            }
            x = self.parent[y];
        }
        false
    }
}

/// How often each block runs, relative to the function's entry.
pub fn frequencies(f: &Func, d: &Dom, l: &Loops) -> Vec<f64> {
    let mut q = vec![0.0; f.blocks.len()];
    q[0] = 1.0;
    let mut out = q.clone();
    for &b in &d.order {
        let k = f.b(b);
        // What flows in from outside a loop, times how often the loop runs.
        let header = l.of[b as usize].is_some_and(|i| l.header[i] == b);
        let x = q[b as usize] * if header { 8.0 } else { 1.0 };
        out[b as usize] = x;
        let s = k.term.succs();
        let warm = s.iter().filter(|&&s| !f.b(s).cold).count();
        let odds = f.odds(b).filter(|_| warm == 2);
        for (n, &t) in s.iter().enumerate() {
            if d.pos[t as usize] <= d.pos[b as usize] {
                continue;
            }
            // Leaving a loop happens once per visit to it, however many exits there are.
            let mut x = x;
            let mut at = l.of[b as usize];
            while let Some(i) = at {
                if l.contains(i, t) {
                    break;
                }
                x /= 8.0;
                at = l.parent[i];
            }
            let share = if let Some(x) = odds { if n == 0 { x } else { 1.0 - x } } else if warm == 0 { 1.0 / s.len() as f64 } else if f.b(t).cold { 0.001 } else { 1.0 / warm as f64 };
            q[t as usize] += if x < out[b as usize] { x } else { x * share };
        }
    }
    out
}

/// Gives each use of a variable the definition that reaches it, adding phis where several meet.
pub struct Repair {
    /// Definitions that reach the end of a block.
    pub ends: FxHashMap<B, V>,
    starts: FxHashMap<B, V>,
    pub rep: Rep,
}
impl Repair {
    pub fn new(rep: Rep) -> Repair {
        Repair { ends: Default::default(), starts: Default::default(), rep }
    }
    /// Every name the value has somewhere.
    pub fn names(&self) -> impl Iterator<Item = V> {
        self.ends.values().chain(self.starts.values()).copied()
    }
    pub fn at_end(&mut self, f: &mut Func, b: B) -> V {
        match self.ends.get(&b) {
            Some(&v) => v,
            None => self.at_start(f, b),
        }
    }
    pub fn at_start(&mut self, f: &mut Func, b: B) -> V {
        if let Some(&v) = self.starts.get(&b) {
            return v;
        }
        let preds = f.b(b).preds.clone();
        assert!(!preds.is_empty(), "{}: no definition reaches b{b}", f.name);
        if let [p] = preds[..] {
            let v = self.at_end(f, p);
            self.starts.insert(b, v);
            return v;
        }
        let v = f.inst(Op::Phi, smallvec![], self.rep, 0);
        self.starts.insert(b, v);
        let a: Args = preds.iter().map(|&p| self.at_end(f, p)).collect();
        f.insts[v as usize].a = a;
        f.bm(b).insts.insert(0, v);
        v
    }
}

/// Checks that the graph is well formed: edges agree, phis match their predecessors, and every use is dominated
/// by its definition. Runs after each pass in checked builds.
///
/// @ref LLP 0038#72-rules-for-the-optimizer — the compiler checks its own work
pub fn verify(f: &Func, after: &str) {
    let d = Dom::new(f);
    let mut def: Vec<Option<(B, usize)>> = vec![None; f.insts.len()];
    let die = |m: String| -> ! { panic!("{} is malformed after {after}: {m}\n{}", f.name, f.dump(&|a| a.to_string())) };
    for &b in &d.order {
        for (i, &v) in f.b(b).insts.iter().enumerate() {
            if def[v as usize].replace((b, i)).is_some() {
                die(format!("v{v} is defined twice"));
            }
        }
    }
    let ok = |v: V, b: B, i: usize| match def[v as usize] {
        Some((db, di)) => (db == b && di < i) || (db != b && d.dominates(db, b)),
        None => false,
    };
    let mut preds: Vec<SmallVec<[B; 2]>> = vec![smallvec![]; f.blocks.len()];
    for &b in &d.order {
        for s in f.b(b).term.succs() {
            preds[s as usize].push(b);
        }
    }
    for &b in &d.order {
        let k = f.b(b);
        let (mut x, mut y) = (k.preds.clone(), preds[b as usize].clone());
        x.sort();
        y.sort();
        if x != y {
            die(format!("b{b} lists predecessors {x:?} but has {y:?}"));
        }
        if k.term == Term::None {
            die(format!("b{b} has no end"));
        }
        if let Some(h) = k.handler.filter(|&h| !d.reachable(h)) {
            die(format!("exceptions in b{b} go to b{h}, which nothing leads to"));
        }
        // An edge goes on under the same handler, into a `try`, or out of one or more.
        for s in k.term.succs() {
            let to = f.b(s).handler;
            let enters = matches!(k.term, Term::Try(t, h) if t == s && to == Some(h) && f.b(h).handler == k.handler);
            let around = std::iter::successors(k.handler, |&h| f.b(h).handler).take(f.blocks.len()).any(|h| to == Some(h));
            if !enters && !around && to.is_some() {
                die(format!("b{b} leads to b{s}, whose exceptions go elsewhere"));
            }
        }
        let mut head = true;
        for (i, &v) in k.insts.iter().enumerate() {
            let inst = &f.insts[v as usize];
            if inst.op == Op::Phi {
                if !head {
                    die(format!("phi v{v} isn't at the start of b{b}"));
                }
                if inst.a.len() != k.preds.len() {
                    die(format!("phi v{v} has {} values for {} edges", inst.a.len(), k.preds.len()));
                }
                for (&x, &p) in inst.a.iter().zip(&k.preds) {
                    if !ok(x, p, usize::MAX) {
                        die(format!("phi v{v} uses v{x}, which doesn't reach b{p}"));
                    }
                    // In registers, the upper half of anything smaller is zero.
                    let same = if matches!(after, "preparing for registers" | "spilling") { (f.rep(x) == Rep::F64) == (f.rep(v) == Rep::F64) } else { f.rep(x) == f.rep(v) };
                    if !same {
                        die(format!("phi v{v} is {:?}, but v{x} is {:?}", f.rep(v), f.rep(x)));
                    }
                }
            } else {
                head = false;
                if let Some(x) = inst.a.iter().find(|&&x| !ok(x, b, i)) {
                    die(format!("v{v} in b{b} uses v{x} = {:?} {:?}, which doesn't reach it", f.op(*x), f.args(*x)));
                }
            }
        }
        if let Some(x) = k.term.uses().iter().find(|&&x| !ok(x, b, usize::MAX)) {
            die(format!("the end of b{b} uses v{x}, which doesn't reach it"));
        }
    }
}
