//! Memory layouts shared by compiled code and the runtime.
//!
//! @ref LLP 0038#4-values-and-objects — the value, object and home layouts
#![no_std]

// A reference is a 32-bit offset into a 4 GB cage. These five need only a header, so they sit at its start,
// where a header load on any of them is safe.
pub const NULL: u32 = 0;
pub const UNDEF: u32 = 8;
pub const FALSE: u32 = 16;
pub const TRUE: u32 = 24;
/// A hole in an array, a variable before its declaration, or the end of an iteration.
pub const EMPTY: u32 = 32;

// A value of unknown type: a plain double, or 32 bits of payload under one of these tags. Arithmetic runs in
// default-NaN mode, so no computed double can look like a tag.
pub const TAG_INT: u64 = 0xFFFF_FFFE_0000_0000;
pub const TAG_REF: u64 = 0xFFFF_FFFF_0000_0000;
/// Not a value: the number of a character, among the parts of a text that is written in place.
pub const TAG_CODE: u64 = 0xFFFF_FFFD_0000_0000;

/// Fields of the VM, which begins at the cage's base.
pub mod vm {
    pub const ALLOC: u32 = 64;
    pub const LIMIT: u32 = 72;
    pub const JS_SP: u32 = 80;
    pub const JS_LR: u32 = 88;
    pub const STACK_LIMIT: u32 = 96;
    pub const POLL: u32 = 104;
    pub const EXC: u32 = 112;
    /// How many jobs are waiting for the running code to return.
    pub const JOBS: u32 = 120;
    /// Set for the call of an async function whose caller waits for the promise and does nothing else before that.
    /// Then that function may go on where it would have to stop so that its caller can. It's 3 for the first such call
    /// and one more for each inside it, up to `DEEPEST`.
    pub const MAY: u32 = 124;
    pub const DEEPEST: u32 = 500;
    /// Arguments beyond those that fit in registers, and argument lists for calls through the runtime.
    pub const ARGS: u32 = 128;
    pub const NARGS: u32 = 64;
    /// Where text that has just been added to goes on, and where its room ends.
    pub const TEXT: u32 = ARGS + 8 * NARGS;
    pub const END: u32 = TEXT + 16;
}

pub const GLOBALS: u32 = 1024;
pub const SHAPES: u32 = 1 << 20;
pub const SHAPE_SHIFT: u32 = 8;
pub const MAX_SHAPES: u32 = 1 << 15;
/// How many steps from one shape to another each place in the program remembers. The first shape's number says where.
pub const STEPS: u32 = 4;
/// The strings of one byte, in order, and then the empty one. No others with the same text are ever made, so that
/// comparing with one of these is comparing addresses.
pub const CHARS: u32 = SHAPES + (MAX_SHAPES << SHAPE_SHIFT);
pub const CHAR_SHIFT: u32 = 5;
pub const BLANK: u32 = CHARS + (256 << CHAR_SHIFT);
/// The table that all empty objects share. It is full, so that the first name to be added gets a table of its own.
pub const NO_TABLE: u32 = BLANK + (1 << CHAR_SHIFT);
/// An object that is a table from the start has nothing but its header, which says where the table is.
pub const DICT_SIZE: u32 = 8;
/// The digits of all numbers below 1000, each three times one byte, the first one lowest, and in the fourth byte how many
/// bits of them are zeros that nobody writes.
pub const DIGITS: u32 = NO_TABLE + 32;
pub const IMAGE: u32 = DIGITS + 4 * 1000;
pub const HEAP: u32 = 64 << 20;

// Object header: shape number, then the reference to storage for properties away from home, whose low three
// bits hold the collector's flags.
pub const H_SHAPE: u32 = 0;
pub const H_META: u32 = 4;
/// Survived a collection, so a store into it must be remembered. Cleared while it is in the remembered set.
pub const META_NEEDS_BARRIER: u32 = 1;
pub const META_OLD: u32 = 2;

/// Shapes the runtime depends on. The compiler numbers its own from `FIRST`.
pub mod shape {
    pub const FREE: u32 = 0;
    pub const NULL: u32 = 1;
    pub const UNDEF: u32 = 2;
    pub const FALSE: u32 = 3;
    pub const TRUE: u32 = 4;
    pub const EMPTY: u32 = 5;
    pub const STR1: u32 = 6;
    pub const STR2: u32 = 7;
    pub const ROPE: u32 = 8;
    pub const SYMBOL: u32 = 9;
    pub const BIGINT: u32 = 10;
    /// What `then` adds to a promise.
    pub const REACTION: u32 = 11;
    /// Array objects, by how elements are stored.
    pub const ARR_I32: u32 = 12;
    pub const ARR_F64: u32 = 13;
    pub const ARR_REF: u32 = 14;
    pub const ARR_ANY: u32 = 15;
    /// Their storage.
    pub const ELEM_RAW4: u32 = 16;
    pub const ELEM_RAW8: u32 = 17;
    pub const ELEM_REF: u32 = 18;
    pub const ELEM_ANY: u32 = 19;
    pub const CELL_REF: u32 = 20;
    pub const CELL_ANY: u32 = 21;
    pub const CELL_RAW: u32 = 22;
    /// An object that is a table from the start, and whose properties have no attributes.
    pub const DICT: u32 = 23;
    /// Eight bytes that nothing uses.
    pub const HOLE: u32 = 28;
    /// Four bytes that nothing uses, in front of an array's storage that starts in the middle of a word.
    pub const HALF: u32 = 47;
    pub const TABLE: u32 = 24;
    pub const MAP: u32 = 25;
    pub const SET: u32 = 26;
    pub const REGEX: u32 = 27;
    pub const ITER: u32 = 29;
    pub const BUILTIN: u32 = 30;
    pub const PROMISE: u32 = 31;
    pub const EXTRA: u32 = 32;
    /// Untyped elements whose numbers are tagged integers.
    pub const ARR_ANYI: u32 = 33;
    pub const TYPED: u32 = 34; // one per element type, in the order of `Typed`
    pub const TYPED_END: u32 = 46;
    /// A plain object with no properties.
    pub const PLAIN: u32 = 48;
    /// An error without properties, one per kind in the order of `ERRORS`.
    pub const ERROR: u32 = 49;
    pub const FIRST: u32 = 64;
}

/// What a shape's objects are, for the collector and for `typeof`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    Free,
    Oddball,
    Str1,
    Str2,
    Rope,
    Symbol,
    BigInt,
    Arr,
    Elem,
    Object,
    Function,
    Cell,
    Dict,
    Table,
    Map,
    Set,
    Regex,
    Iter,
    Builtin,
    Promise,
    Extra,
    Typed,
    Generator,
    Reaction,
}

/// How a property, element or variable is stored.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Store {
    I32,
    F64,
    Ref,
    Any,
}
impl Store {
    pub fn size(self) -> u32 {
        if matches!(self, Store::I32 | Store::Ref) { 4 } else { 8 }
    }
    pub fn from_u8(n: u8) -> Store {
        [Store::I32, Store::F64, Store::Ref, Store::Any][n as usize & 3]
    }
}

/// Shape record: 256 bytes, so a shape's address is a shift and an add.
pub mod sh {
    pub const KIND: u32 = 0;
    /// 1 for an ordinary object whose properties can all be written, and that can get more.
    pub const FLAGS: u32 = 1;
    pub const SIZE: u32 = 2; // bytes in the object itself
    pub const PROTO: u32 = 4;
    pub const REFS: u32 = 8; // bitmap of 4-byte words that hold references
    pub const ANYS: u32 = 16; // bitmap of 4-byte words where an untyped value starts
    pub const AUX: u32 = 24; // function number, or class number
    pub const NPROPS: u32 = 28;
    pub const PROPS: u32 = 32; // runtime pointer to the property list
    pub const NEXT: u32 = 40; // runtime pointer to transitions
    /// What a closure captured: first this many references, then as many untyped values as the upper half says.
    pub const CAPS: u32 = 48;
    /// 1 if the home row says everything that an object of this shape has of its own.
    pub const WHOLE: u32 = 52;
    /// The name that `typeof` gives. Shape 0, which nothing has, stands for numbers.
    pub const TYPE: u32 = 56;
    /// The home row: for each 4-byte word of the object, the name whose home is there.
    pub const ROW: u32 = 64;
    pub const MAX_SIZE: u32 = 192;
}

// Arrays: header, length, and the offset of element 0. The storage object that holds the elements starts
// `ELEM_DATA` bytes before it: header, capacity, padding, elements. Typed arrays are the same.
pub const ARR_LEN: u32 = 8;
pub const ARR_STORE: u32 = 12;
pub const ARR_SIZE: u32 = 16;
pub const ELEM_CAP: u32 = 8;
pub const ELEM_DATA: u32 = 16;
/// Element 0 of the storage that every empty array shares.
pub const NO_STORE: u32 = vm::END + ELEM_DATA;
const _: () = assert!(NO_STORE <= GLOBALS);
pub const MAX_LEN: u32 = 1 << 28;

// Strings: header, length, hash, home, and where the characters are. They follow right away, padded with zeros to eight.
// A long string can also be the end of another one and share its characters. Then it says which one in their place.
pub const STR_LEN: u32 = 8;
pub const STR_HASH: u32 = 12;
/// For a property name: `home | store << 16 | IS_ATOM`. Zero for other strings.
pub const STR_HOME: u32 = 16;
/// The address of the first character, from the start of the cage.
pub const STR_FROM: u32 = 20;
pub const STR_DATA: u32 = 24;
pub const STR_OF: u32 = STR_DATA;
/// The second word of its characters.
pub const STR_LAST: u32 = STR_DATA + 8;
pub const STR_SHARED: u32 = 32;
/// From this many bytes on, strings can share, and end with eight zeros, so that whoever reads whole words from any
/// character on finds zeros behind the last. Shorter ones end with one zero.
pub const STR_LONG: u32 = 128;
/// The size of a string with so many bytes of its own.
pub const fn str_size(bytes: u32) -> u32 {
    (STR_DATA + bytes + if bytes < STR_LONG { 1 } else { 8 }).next_multiple_of(8)
}
pub const IS_ATOM: u32 = 1 << 31;
/// The private name of a class: of a field, or else a method or an accessor, and whether it's static.
pub const PRIVATE: u32 = 1 << 19;
pub const PRIVATE_METHOD: u32 = 1 << 20;
pub const PRIVATE_STATIC: u32 = 1 << 21;
/// In a list of homes, which byte a name consists of, or 256 for the empty one.
pub const CHAR_HOME: u32 = 20;
/// The name has no home: every object keeps it in its extra storage.
pub const NO_HOME: u32 = 0xFFFF;
// Ropes: header, length, hash, left, right. When flattened, right is zero and left is the flat string.
pub const ROPE_LEFT: u32 = 16;
pub const ROPE_RIGHT: u32 = 20;
pub const ROPE_SIZE: u32 = 24;

/// Methods and properties that JavaScript has and Ibex4 doesn't have yet, by class.
pub const STANDARD: [(&str, &str); 8] = [
    ("Typed", "buffer byteOffset byteLength BYTES_PER_ELEMENT"),
    ("String", "isWellFormed normalize toLocaleLowerCase toLocaleUpperCase toWellFormed trimLeft trimRight"),
    ("Map", "getOrInsert getOrInsertComputed"),
    ("Set", "union intersection difference symmetricDifference isSubsetOf isSupersetOf isDisjointFrom"),
    ("RegExp", "compile"),
    ("Iterator", "return throw map filter take drop flatMap reduce toArray forEach some every find"),
    ("Function", "bind name length prototype caller arguments"),
    ("Object", "constructor isPrototypeOf propertyIsEnumerable toLocaleString __proto__ __defineGetter__ __defineSetter__"),
];

/// The classes of errors. The runtime makes them by position in this list.
pub const ERRORS: [&str; 7] = ["Error", "TypeError", "RangeError", "ReferenceError", "SyntaxError", "EvalError", "URIError"];
pub const TYPED_NAMES: [&str; 11] = [
    "Int8Array", "Uint8Array", "Uint8ClampedArray", "Int16Array", "Uint16Array", "Int32Array", "Uint32Array",
    "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array",
];
pub const TYPED_SIZES: [u8; 11] = [1, 1, 1, 2, 2, 4, 4, 4, 8, 8, 8];
/// Methods of arrays that typed arrays don't have.
pub const NOT_TYPED: [&str; 9] = ["push", "pop", "shift", "unshift", "splice", "concat", "flat", "flatMap", "toSpliced"];
/// Those that change an array. Compiled code and the runtime know them by position in this list.
pub const CHANGES: [&str; 9] = ["push", "pop", "shift", "unshift", "splice", "reverse", "sort", "fill", "copyWithin"];
/// Functions of built-in classes that don't exist yet.
pub const STATICS: [(&str, &str); 5] = [
    ("Array", "fromAsync"), ("String", "fromCodePoint raw"), ("Promise", "any try"), ("Error", "captureStackTrace isError stackTraceLimit"),
    ("Object", "getPrototypeOf setPrototypeOf getOwnPropertyNames getOwnPropertyDescriptor getOwnPropertyDescriptors getOwnPropertySymbols defineProperties seal preventExtensions"),
];
/// Constants that belong to a class or an object.
pub const CONSTANTS: [(&str, f64); 14] = [
    ("Math.PI", core::f64::consts::PI),
    ("Math.E", core::f64::consts::E),
    ("Math.SQRT2", core::f64::consts::SQRT_2),
    ("Math.SQRT1_2", core::f64::consts::FRAC_1_SQRT_2),
    ("Math.LN2", core::f64::consts::LN_2),
    ("Math.LN10", core::f64::consts::LN_10),
    ("Math.LOG2E", core::f64::consts::LOG2_E),
    ("Math.LOG10E", core::f64::consts::LOG10_E),
    ("Number.MAX_SAFE_INTEGER", 9007199254740991.0),
    ("Number.MIN_SAFE_INTEGER", -9007199254740991.0),
    ("Number.MAX_VALUE", f64::MAX),
    ("Number.MIN_VALUE", 5e-324),
    ("Number.EPSILON", f64::EPSILON),
    ("Number.NaN", f64::NAN),
];

/// In a shape's list of names: the property isn't to be listed.
pub const NAME_HIDDEN: u32 = 1;
/// It isn't the object's own, but inherited. Only errors have such.
pub const NAME_LENT: u32 = 2;

/// What the compiler hands the runtime, under the symbol `ibex4_program`. Positions in code are in bytes from
/// `code`, and references are offsets in the cage.
#[repr(C)]
pub struct Program {
    pub code: *const u8,
    /// Objects that exist before the program starts, to be copied to `IMAGE`.
    pub image: *const u8,
    pub shapes: *const ShapeRec,
    /// The names of each shape's properties, one list after another, with `NAME_HIDDEN` and `NAME_LENT`.
    pub names: *const u32,
    /// Every string in the image.
    pub atoms: *const u32,
    /// The homes of properties whose name is one byte or none, and that byte from bit `CHAR_HOME` on.
    pub homes: *const u32,
    /// Where each function starts, and the size of its frame.
    pub frames: *const [u32; 2],
    /// Where each call inside a `try` returns to, and its handler.
    pub handlers: *const [u32; 2],
    /// By function number: the code the runtime calls, or `NO_CODE`.
    pub calls: *const u32,
    /// By function number: its name, or 0 if only the program could know it, and `expects | kind << 16`.
    pub about: *const [u32; 2],
    /// Offset of each global variable, and its `Store`, plus `EARLY` or `MISSING`.
    pub globals: *const [u32; 2],
    /// Prototype objects (the object, the one it inherits from, its class's name, 3), then the methods of prototypes
    /// and classes (object, name, function, and 0, 1 for a getter, or 2 for a setter).
    pub methods: *const [u32; 4],
    /// Patterns with machine code: the source, the flags as `Flags::bits` gives them, and where the code is.
    pub patterns: *const [u32; 3],
    /// By number: each built-in function that the program can name, as the runtime calls it, or null, and the object for
    /// it in the image, or 0.
    pub builtins: *const [usize; 2],
    pub image_len: u32,
    /// The name that `Symbol.iterator` is, or 0 if the program doesn't mention it.
    pub iterator: u32,
    pub nshapes: u32,
    pub natoms: u32,
    pub nhomes: u32,
    pub nframes: u32,
    pub nhandlers: u32,
    pub ncalls: u32,
    pub nglobals: u32,
    pub nmethods: u32,
    pub npatterns: u32,
    pub main: u32,
}
/// Added to the kind of a class: a function whose object holds properties, not captured variables.
pub const KIND_CLASS: u32 = 1 << 8;
/// The same for a function that has no prototype, like an arrow function or a method.
pub const KIND_BARE: u32 = 1 << 9;
#[repr(C)]
pub struct ShapeRec {
    pub kind: u32,
    pub size: u32,
    pub proto: u32,
    pub aux: u32,
    /// How many properties it has.
    pub names: u32,
    /// For a class, the prototype of its instances.
    pub made: u32,
    /// Made by a class that extends `Error`, so a few of its properties aren't listed.
    pub error: u32,
    /// For closures, see `sh::CAPS`.
    pub caps: u32,
}
pub const NO_CODE: u32 = u32::MAX;
/// Who takes a function, for the error if it's something else. The last can be added: it may also be undefined.
pub const NEED_CALLBACK: u32 = 0;
pub const NEED_RESOLVER: u32 = 1;
pub const NEED_ORDER: u32 = 2 | NEED_MAYBE;
/// Like the first, but the error only gives the value, without its type.
pub const NEED_VALUE: u32 = 3;
pub const NEED_MAYBE: u32 = 4;
/// Kinds of functions, as they print.
pub const FN_PLAIN: u32 = 0;
pub const FN_ASYNC: u32 = 1;
pub const FN_GENERATOR: u32 = 2;
pub const FN_CLASS: u32 = 3;
/// Not a function: the generator behind `matchAll`, which has a name of its own.
pub const FN_MATCHES: u32 = 4;
/// The global starts out unreadable, because its declaration hasn't run.
pub const EARLY: u32 = 8;
/// The global starts out undefined.
pub const MISSING: u32 = 16;

pub const CELL_VALUE: u32 = 8;
/// How many entries a `Map` or `Set` has, and where it keeps its table.
pub const MAP_SIZE: u32 = 8;
pub const MAP_TABLE: u32 = 12;
// Tables: header, the number of buckets less one, where the next entry goes, how many entries are still there, the
// table that took this one's place, the buckets, and the entries. Places in a table count from its start, so that no
// entry is at 0, which an empty bucket holds. There are two buckets for each entry that fits.
pub const TABLE_MASK: u32 = 8;
pub const TABLE_END: u32 = 12;
pub const TABLE_LIVE: u32 = 16;
pub const TABLE_MOVED: u32 = 20;
pub const TABLE_BUCKETS: u32 = 24;
// Entries: key, value, the next entry in the same bucket, and the key's hash.
pub const ENTRY_VALUE: u32 = 8;
pub const ENTRY_NEXT: u32 = 16;
pub const ENTRY_HASH: u32 = 20;
pub const ENTRY_SIZE: u32 = 24;
/// Functions of one number, which compiled code asks for by their position here.
pub const MATH1: [&str; 21] = [
    "sin", "cos", "tan", "atan", "exp", "log", "log2", "log10", "cbrt", "acos", "acosh", "asin", "asinh", "atanh", "cosh", "expm1", "log1p", "sinh", "tanh",
    "clz32", "fround",
];
/// The hash of a key that isn't a string. Whole numbers and objects differ in their lower halves, and other numbers
/// often only in the upper ones. The factor spreads numbers that follow each other evenly.
#[inline(always)]
pub const fn hash_key(k: u64) -> u32 {
    ((k ^ k >> 32).wrapping_mul(HASH) >> 32) as u32
}
pub const HASH: u64 = 0x9E37_79B9_7F4A_7C15;
/// Both halves of a product, one laid over the other. Each bit of the result depends on bits from all over the factors,
/// where the lower half alone says nothing about the upper bits: names that differ only in their last characters would
/// look nearly the same.
#[inline(always)]
const fn fold(a: u64, b: u64) -> u64 {
    let p = a as u128 * b as u128;
    p as u64 ^ (p >> 64) as u64
}
// Iterators over collections: header, what they give, how far they are, and what they go over, which is an array or a
// table. What they give is 0 for values, 1 for keys and 2 for pairs, 4 more for a `Set`, and 256 times the shape of
// the arrays that hold pairs. How far they are is a position in an array or a place in a table.
pub const ITER_WHAT: u32 = 8;
pub const ITER_AT: u32 = 12;
pub const ITER_OVER: u32 = 16;
pub const ITER_SIZE: u32 = 24;
/// Where an iterator is when it's done.
pub const ITER_DONE: u32 = u32::MAX;
// Regular expressions: header, source, flags as they were given, the value of `lastIndex`, and the number of the
// program, which is made when it's first needed.
pub const REGEX_SOURCE: u32 = 8;
pub const REGEX_FLAGS: u32 = 12;
pub const REGEX_LAST: u32 = 16;
pub const REGEX_PROGRAM: u32 = 24;
pub const REGEX_SIZE: u32 = 32;
// Promises: header, the last thing that started to wait for it, its state, and its answer or error.
pub const PROMISE_NEXT: u32 = 8;
pub const PROMISE_STATE: u32 = 12;
pub const PROMISE_VALUE: u32 = 16;
pub const PROMISE_SIZE: u32 = 24;
/// Bits of the state. An async function that goes on is told which it was.
pub const FULFILLED: u32 = 1;
pub const REJECTED: u32 = 2;
/// First captured variable of a function object.
pub const FN_CAPS: u32 = 8;

pub const fn is_int(v: u64) -> bool {
    (v >> 32) as u32 == 0xFFFF_FFFE
}
pub const fn is_ref(v: u64) -> bool {
    (v >> 32) as u32 == 0xFFFF_FFFF
}
pub const fn int(n: i32) -> u64 {
    TAG_INT | n as u32 as u64
}
pub const fn reference(r: u32) -> u64 {
    TAG_REF | r as u64
}

/// Every built-in function: its name in the runtime, then its name in JavaScript (`#` for prototype methods, and `%`
/// for what only the library written in JavaScript can use, as `$$` and the name).
#[macro_export]
macro_rules! builtins {
    ($m:ident) => {
        $m! {
            math_floor "Math.floor", math_ceil "Math.ceil", math_round "Math.round", math_trunc "Math.trunc",
            math_abs "Math.abs", math_sqrt "Math.sqrt", math_min "Math.min", math_max "Math.max",
            math_imul "Math.imul", math_sin "Math.sin", math_cos "Math.cos", math_tan "Math.tan",
            math_atan "Math.atan", math_atan2 "Math.atan2", math_exp "Math.exp", math_log "Math.log",
            math_log2 "Math.log2", math_log10 "Math.log10", math_pow "Math.pow", math_sign "Math.sign",
            math_hypot "Math.hypot", math_random "Math.random", math_clz32 "Math.clz32", math_fround "Math.fround",
            math_cbrt "Math.cbrt", math_acos "Math.acos", math_acosh "Math.acosh", math_asin "Math.asin",
            math_asinh "Math.asinh", math_atanh "Math.atanh", math_cosh "Math.cosh", math_expm1 "Math.expm1",
            math_log1p "Math.log1p", math_sinh "Math.sinh", math_tanh "Math.tanh",
            json_stringify "JSON.stringify", json_parse "JSON.parse",
            object_assign "Object.assign", object_keys "Object.keys", object_values "Object.values",
            object_entries "Object.entries", object_define_property "Object.defineProperty",
            object_freeze "Object.freeze", object_from_entries "Object.fromEntries", object_is "Object.is",
            array "Array", array_is_array "Array.isArray", array_from "Array.from", array_of_items "Array.of",
            string "String", string_from_char_code "String.fromCharCode",
            number "Number", boolean "Boolean", parse_int "parseInt", parse_float "parseFloat",
            is_nan "isNaN", is_finite "isFinite", number_is_integer "Number.isInteger",
            number_is_nan "Number.isNaN", number_is_finite "Number.isFinite",
            number_is_safe_integer "Number.isSafeInteger",
            map "Map", set "Set", error "Error", type_error "TypeError", range_error "RangeError",
            reference_error "ReferenceError", syntax_error "SyntaxError", eval_error "EvalError", uri_error "URIError",
            int8_array "Int8Array", uint8_array "Uint8Array", uint8_clamped_array "Uint8ClampedArray",
            int16_array "Int16Array", uint16_array "Uint16Array", int32_array "Int32Array",
            uint32_array "Uint32Array", float32_array "Float32Array", float64_array "Float64Array",
            performance_now "performance.now", date_now "Date.now", console_log "console.log",
            console_error "console.error", structured_clone "structuredClone",
            array_push "Array#push", array_pop "Array#pop", array_shift "Array#shift", array_unshift "Array#unshift",
            array_slice "Array#slice", array_splice "Array#splice", array_concat "Array#concat",
            array_join "Array#join", array_reverse "Array#reverse", array_index_of "Array#indexOf",
            array_last_index_of "Array#lastIndexOf", array_includes "Array#includes", array_fill "Array#fill",
            array_at "Array#at", array_map "Array#map", array_filter "Array#filter", array_reduce "Array#reduce",
            array_for_each "Array#forEach", array_some "Array#some", array_every "Array#every",
            array_find "Array#find", array_find_index "Array#findIndex", array_flat "Array#flat",
            array_flat_map "Array#flatMap", array_reduce_right "Array#reduceRight", array_find_last "Array#findLast",
            array_find_last_index "Array#findLastIndex", array_to_reversed "Array#toReversed",
            array_to_sorted "Array#toSorted", array_to_spliced "Array#toSpliced", array_with "Array#with",
            array_sort "Array#sort", array_copy_within "Array#copyWithin", array_keys "Array#keys",
            array_entries "Array#entries", array_values "Array#values",
            string_char_code_at "String#charCodeAt", string_code_point_at "String#codePointAt",
            string_char_at "String#charAt", string_at "String#at", string_slice "String#slice",
            string_substring "String#substring", string_substr "String#substr", string_index_of "String#indexOf",
            string_last_index_of "String#lastIndexOf", string_includes "String#includes",
            string_starts_with "String#startsWith", string_ends_with "String#endsWith", string_split "String#split",
            string_repeat "String#repeat", string_trim "String#trim", string_trim_start "String#trimStart",
            string_trim_end "String#trimEnd", string_pad_start "String#padStart", string_pad_end "String#padEnd",
            string_to_upper "String#toUpperCase", string_to_lower "String#toLowerCase",
            string_replace "String#replace", string_replace_all "String#replaceAll", string_concat "String#concat",
            string_locale_compare "String#localeCompare",
            map_get "Map#get", map_set "Map#set", map_has "Map#has", map_delete "Map#delete", map_clear "Map#clear",
            map_keys "Map#keys", map_values "Map#values", map_entries "Map#entries", map_for_each "Map#forEach",
            set_has "Set#has", set_add "Set#add", set_delete "Set#delete", set_clear "Set#clear",
            set_values "Set#values", set_entries "Set#entries", set_for_each "Set#forEach",
            number_to_string "Number#toString", number_to_fixed "Number#toFixed",
            number_to_precision "Number#toPrecision", number_to_exponential "Number#toExponential",
            number_value_of "Number#valueOf", string_value_of "String#valueOf", object_value_of "Object#valueOf",
            object_to_string "Object#toString", object_has_own "Object#hasOwnProperty", object_has_own_of "Object.hasOwn",
            function_call "Function#call", function_apply "Function#apply", iterator_next "Iterator#next",
            iterator_throw "Iterator#throw", iterator_return "Iterator#return",
            promise "Promise", promise_resolve "Promise.resolve", promise_reject "Promise.reject",
            promise_all "Promise.all", promise_all_settled "Promise.allSettled", promise_race "Promise.race",
            promise_with_resolvers "Promise.withResolvers", promise_then "Promise#then",
            promise_catch "Promise#catch", promise_finally "Promise#finally",
            pending "%pending", fulfill "%fulfill", reject "%reject", settled "%settled", fulfilled "%fulfilled",
            filled "%filled", like "%like", call "%call", count "%count", entries_map "%entriesMap",
            entries_for_each "%entriesForEach", entries_some "%entriesSome", entries_every "%entriesEvery",
            entries_filter "%entriesFilter", entries_find "%entriesFind", entries_flat_map "%entriesFlatMap",
            entries_reduce "%entriesReduce",
            queue_microtask "queueMicrotask", set_timeout "setTimeout", clear_timeout "clearTimeout",
            set_interval "setInterval", clear_interval "clearInterval",
            regex "RegExp", regex_test "RegExp#test", regex_exec "RegExp#exec",
            regex_find "%find", regex_start "%start", regex_end "%end",
            string_match "String#match", string_match_all "String#matchAll", string_search "String#search",
            typed_fill "Typed#fill", typed_set "Typed#set", typed_subarray "Typed#subarray", typed_slice "Typed#slice",
            typed_map "Typed#map", typed_filter "Typed#filter", typed_to_sorted "Typed#toSorted",
            typed_to_reversed "Typed#toReversed", typed_with "Typed#with",
            typed_array_from "TypedArray#from", typed_array_of "TypedArray#of",
            object_create "Object.create", bare "%bare", object_group_by "Object.groupBy", map_group_by "Map.groupBy",
            iterable "%iterable", iterator "%iterator", own "%own", plain "%plain", itself "%itself", points "%points",
            object_is_frozen "Object.isFrozen", object_is_sealed "Object.isSealed", object_is_extensible "Object.isExtensible", class "%class",
            object "Object", function "Function",
        }
    };
}

/// Every runtime function that compiled code calls directly: name, argument and result formats, then flags.
/// `g` may allocate, `t` may throw, `w` may change any memory, `p` depends on its arguments alone, `r` also on which
/// keys are in a `Map` or `Set`, `x` never returns. Compiled code tells only `g` and `t` functions how far it has
/// allocated, so the others must not: checked builds of the runtime stop if one does. That is why none of them takes
/// a rope.
#[macro_export]
macro_rules! runtime {
    ($m:ident) => {
        $m! {
            throw_value(Loose) -> None "gtwx",
            throw_nullish(Loose, Loose, I32) -> None "gtwx",
            throw_destructure(Loose, Loose, Ref) -> None "gtwx",
            throw_not_function(Loose, Ref) -> None "gtwx",
            throw_not_callable(Loose, I32) -> None "gtwx",
            need_function(Loose, I32) -> None "gt",
            throw_undeclared(Ref) -> None "gtwx",
            throw_dead_zone(Ref) -> None "gtwx",
            throw_not_iterable(Loose, Ref) -> None "gtwx",
            throw_overflow() -> None "gtwx",
            throw_running() -> None "gtwx",
            throw_no_throw() -> None "gtwx",
            check_type(Loose, I32, F64, F64, I32, I32, I32) -> None "g",
            no_gaps() -> None "x",
            arr_changed() -> None "x",
            arr_guard_at(Loose, Loose) -> None "gt",
            arr_guard(I32, Loose, I32, I32) -> None "gtw",
            arr_put(Ref, Loose, Loose) -> None "gw",
            to_number(Loose) -> F64 "gtw",
            to_str(Loose) -> Ref "gtw",
            plus_str(Loose) -> Ref "gtw",
            num_to_str(F64) -> Ref "gp",
            int_to_str(I32) -> Ref "gp",
            truthy(Loose) -> Bool "p",
            fmod(F64, F64) -> F64 "p",
            pow(F64, F64) -> F64 "p",
            math1(F64, I32) -> F64 "p",
            atan2(F64, F64) -> F64 "p",
            hypot(F64, F64) -> F64 "p",
            add(Loose, Loose) -> Loose "gtw",
            compare(Loose, Loose, I32) -> Bool "gtw",
            loose_eq(Loose, Loose) -> Bool "gtw",
            strict_eq(Loose, Loose) -> Bool "gp",
            str_eq(Ref, Ref) -> Bool "p",
            str_cmp(Ref, Ref) -> I32 "p",
            str_find(Ref, Ref, I32) -> I32 "p",
            str_has(Ref, Ref, I32) -> Bool "gp",
            instance_of(Loose, Loose) -> Bool "gt",
            has(Loose, Loose) -> Bool "gt",
            concat(Ref, Ref) -> Ref "gtp",
            join(I32) -> Ref "gt",
            text_add(Ref, Ptr, I32) -> Ref "gt",
            text_done(Ref, Ptr) -> Ref "g",
            put_int(Ptr, I32) -> Ptr "",
            put_num(Ptr, F64) -> Ptr "",
            flat(Ref) -> Ref "gp",
            str_slice(Ref, I32, I32) -> Ref "gp",
            // The same for something that only becomes a part of another text.
            str_piece(Ref, I32, I32) -> Ref "gp",
            // Both take strings in one piece. The second puts the text before the string if the last argument isn't 0.
            str_same(Ref, I32, I32, Ref) -> Bool "p",
            str_at(Ref, I32, Ref) -> Bool "p",
            str_put(Ref, Ref, Ref, I32) -> Ref "gt",
            str_case(Ref, I32) -> Ref "gp",
            str_trim(Ref, I32, I32) -> Ref "gp",
            str_last(Ref, Ref) -> I32 "p",
            str_order(Ref, Ref) -> I32 "p",
            str_code(Ref, I32) -> I32 "p",
            str_unit(Ref, I32) -> I32 "gp",
            parse_int(Ref, I32) -> F64 "p",
            parse_num(Ref) -> F64 "p",
            parse_float(Ref) -> F64 "p",
            num_based(F64, I32) -> Ref "gp",
            regex_first(Ref, Ref) -> I32 "gt",
            str_repeat(Ref, I32) -> Ref "gtp",
            str_pad(Ref, I32, Ref, I32) -> Ref "gtp",
            str_chars(Ref, I32) -> Ref "g",
            // What a loop over a string that isn't a rope goes over, and one of its characters.
            str_points(Ref) -> Ref "g",
            str_point(Ref, I32) -> Ref "g",
            get_prop(Loose, Ref) -> Loose "gtw",
            set_prop(Loose, Ref, Loose) -> None "gtw",
            def_prop(Loose, Ref, Loose) -> None "gtw",
            // One of these, for a place in the program that remembers which shapes became which others when the property was added.
            grow_prop(Loose, Ref, Loose, I32, Ref) -> None "gtw",
            // Private names. The last argument is what the class calls itself.
            get_private(Loose, Ref, Ref) -> Loose "gtw",
            set_private(Loose, Ref, Loose, Ref) -> None "gtw",
            def_private(Loose, Ref, Loose) -> None "gtw",
            def_accessor(Ref, Ref, Loose, I32) -> None "gtw",
            get_elem(Loose, Loose) -> Loose "gtw",
            get_any(Loose, Loose) -> Loose "gtw",
            set_elem(Loose, Loose, Loose) -> None "gtw",
            def_elem(Loose, Loose, Loose) -> None "gtw",
            delete(Loose, Loose) -> Bool "gtw",
            // What `for (k in v)` visits, and `Object.keys`, `values` or `entries` by number, with the array's storage.
            keys(Loose) -> Ref "gt",
            list(Loose, I32, I32) -> Ref "gt",
            count(Loose) -> I32 "gt",
            copy_props(Ref, Loose, Ref) -> None "gtw",
            copy_rest(Ref, Loose, Ref, Ref) -> None "gtw",
            arr_new(I32, I32) -> Ref "g",
            // An array's shape, its length, and where in the image its elements are.
            arr_copy(I32, I32, I32) -> Ref "g",
            arr_args(Ptr, I32, I32, I32) -> Ref "g",
            arr_grow(Ref, I32) -> Ref "gtw",
            arr_push_all(Ref, Loose, I32, Ref) -> None "gtw",
            arr_slice(Ref, I32, I32, I32) -> Ref "g",
            // Where an element is, from a position on, or -1. The first two compare words, the next numbers (and its last
            // argument says whether NaN is like itself), and the fourth looks for a string in one piece.
            arr_find_int(Ref, I32, I32) -> I32 "",
            arr_find_ref(Ref, Ref, I32) -> I32 "",
            arr_find_num(Ref, F64, I32, I32) -> I32 "",
            arr_find_text(Ref, Ref, I32) -> I32 "g",
            arr_find(Ref, Loose, I32, I32) -> I32 "g",
            // Removes the first element of an array that has one.
            arr_shift(Ref) -> None "w",
            // Takes out elements and leaves room for others, and gives where. Before that, what it will take out.
            arr_splice(Ref, I32, I32, I32) -> I32 "gtw",
            arr_cut(Ref, I32, I32, I32) -> Ref "g",
            // One array, or two, with room for more elements, and adding another: missing ones stay so. The last for
            // `...x`, which makes them `undefined`, and with room for as many more as follow.
            arr_concat(Ref, Ref, I32, I32) -> Ref "g",
            arr_add(Ref, Ref) -> None "gtw",
            arr_append(Ref, Ref, I32) -> None "gtw",
            arr_spread(Ref, I32, I32) -> Ref "g",
            arr_reverse(Ref) -> None "w",
            arr_join(Ref, Ref) -> Ref "gtw",
            arr_trim(Ref, I32) -> None "gw",
            arr_most(Ref, I32) -> F64 "",
            arr_sort(Ref, I32) -> Bool "w",
            typed_set(Ref, Ref, I32) -> None "gtw",
            // The same between arrays of one kind where it fits.
            typed_move(Ref, Ref, I32) -> None "w",
            typed_new(I32, I32) -> Ref "gt",
            typed_from(I32, Loose) -> Ref "gtw",
            map_new(I32) -> Ref "g",
            map_key(Loose) -> Loose "gp",
            // A table, its mask, and a key with its hash. The back end has code of its own for these two.
            map_find(Ptr, I32, I32, Loose) -> Ref "r",
            map_find_text(Ptr, I32, I32, Loose) -> Ref "r",
            map_find_any(Ref, Loose) -> Ref "r",
            // An object that is a table from the start, and a string in one piece or a whole number.
            dict_miss(Ref, Loose) -> Loose "g",
            // The last argument says whether what every object inherits counts as well.
            dict_has(Ref, Loose, I32) -> Bool "g",
            has_own(Loose, Loose) -> Bool "gtw",
            dict_put(Ref, Loose, Loose) -> None "g",
            map_add(Ref, Loose, Loose) -> None "gtw",
            map_now(Ref) -> Ref "",
            map_spot(Ref, I32) -> I32 "",
            map_skip(Ref, I32) -> I32 "",
            map_items(Ref, I32, I32, I32, I32) -> Ref "g",
            iter_new(Loose, I32, Ref) -> Ref "gt",
            iter_step(Ref, Loose, I32) -> Bool "gtw",
            iter_value(Ref, I32) -> Loose "g",
            // These three change promises and the queue of jobs, but run none of the program's code.
            resolve(Ref, Loose) -> None "g",
            settle(Ref, Loose, I32) -> None "g",
            park(Ref, Loose) -> None "g",
            is_ready(Loose) -> Bool "",
            settled(Loose) -> Loose "",
            regex_new(Ref, Ref) -> Ref "gt",
            regex_test(Ref, Ref) -> Bool "gt",
            regex_spots(Ref, Ref, I32) -> Bool "gt",
            // `replace`, or else `replaceAll`, of a pattern by text. Both strings are in one piece.
            regex_put(Ref, Ref, Ref, I32) -> Ref "gt",
            // The first place from a position on with a character of a set, or -1. The text has one byte for each.
            regex_scan(Ref, Ref, I32) -> I32 "p",
            new_error(I32, Loose) -> Ref "gtw",
            error_init(Ref, I32, Loose) -> None "gtw",
            builtin(I32, Loose, I32, I32) -> Loose "gtw",
            builtin_items(I32, Loose, Ref, I32) -> Loose "gtw",
            call(Loose, Loose, I32, Ref) -> Loose "gtw",
            now() -> F64 "w",
            // This may end the program, but never throws something that the program can catch.
            interrupt() -> None "gw",
        }
    };
}

/// How many arguments a built-in function says it expects.
pub fn expects(name: &str) -> i32 {
    const LISTS: [(i32, &str); 3] = [
        (0, "Array.of Typed#toReversed TypedArray#of Math.random Map Set performance.now Date.now console.log console.error Array#pop Array#shift Array#reverse Array#flat Array#toReversed Array#keys Array#entries Array#values String#trim String#trimStart String#trimEnd String#toUpperCase String#toLowerCase Map#clear Map#keys Map#values Map#entries Set#clear Set#values Set#entries Object#toString Number#valueOf String#valueOf Object#valueOf Iterator#next Promise.withResolvers"),
        (2, "Array#copyWithin Typed#with Math.min Math.max Math.imul Math.atan2 Math.pow Math.hypot JSON.parse Object.assign Object.is parseInt structuredClone Array#slice Array#splice Array#toSpliced Array#with String#slice String#substring String#substr String#split String#replace String#replaceAll Map#set Object.hasOwn Function#apply Promise#then setTimeout setInterval RegExp Typed#subarray Typed#slice"),
        (3, "JSON.stringify Object.defineProperty Int8Array Uint8Array Uint8ClampedArray Int16Array Uint16Array Int32Array Uint32Array Float32Array Float64Array"),
    ];
    LISTS.iter().find(|l| l.1.split(' ').any(|n| n == name)).map_or(1, |l| l.0)
}

/// The hash of a string's contents, for tables of names and for `Map`.
pub fn hash(bytes: &[u8], wide: bool) -> u32 {
    let mut h = hash_start(bytes.len(), wide);
    for c in bytes.chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h = hash_step(h, u64::from_le_bytes(w));
    }
    hash_end(h)
}
pub const HASH_START: u64 = 0x9E37_79B9_7F4A_7C15;
pub const HASH_STEP: u64 = 0x9FB2_1C65_1E98_DF25;
/// The same, one piece at a time, for text that already lies in whole words padded with zeros.
#[inline(always)]
pub const fn hash_start(bytes: usize, wide: bool) -> u64 {
    HASH_START ^ (bytes as u64) << 1 ^ wide as u64
}
/// Never zero, which stands for a hash that hasn't been worked out. The low bits choose a bucket, so they are left alone.
#[inline(always)]
pub const fn hash_end(h: u64) -> u32 {
    h as u32 | 1 << 31
}
#[inline(always)]
pub const fn hash_step(h: u64, w: u64) -> u64 {
    fold(h ^ w, HASH_STEP)
}
