//! Names of the built-in functions. Their types are in `infer/builtins.rs` and their code in `lower/builtins.rs`.

use ibex4_abi::{CONSTANTS, TYPED_NAMES, TYPED_SIZES};

/// A number that belongs to a built-in class or object, such as `Math.PI`.
pub fn constant_of(class: &str, name: &str) -> Option<f64> {
    if name == "BYTES_PER_ELEMENT" {
        return TYPED_NAMES.iter().position(|t| *t == class).map(|k| TYPED_SIZES[k] as f64);
    }
    match (class, name) {
        ("Number", "POSITIVE_INFINITY") => Some(f64::INFINITY),
        ("Number", "NEGATIVE_INFINITY") => Some(f64::NEG_INFINITY),
        _ => CONSTANTS.iter().find(|c| c.0.split_once('.') == Some((class, name))).map(|c| c.1),
    }
}

macro_rules! names {
    ($($id:ident $name:literal,)*) => {
        pub const NAMES: &[(&str, &str)] = &[$((stringify!($id), $name),)*];
    };
}
ibex4_abi::builtins!(names);

/// A built-in function, numbered as in the shared list.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bi(pub u16);
impl Bi {
    pub fn find(name: &str) -> Option<Bi> {
        thread_local!(static MAP: rustc_hash::FxHashMap<&'static str, u16> = NAMES.iter().enumerate().map(|(i, n)| (n.1, i as u16)).collect());
        // Some have two names.
        let name = match name {
            "Set#keys" => "Set#values",
            "Number.parseInt" => "parseInt",
            "Number.parseFloat" => "parseFloat",
            "Array#\0iterator" | "Typed#\0iterator" => "Array#values",
            "Map#\0iterator" => "Map#entries",
            "Set#\0iterator" => "Set#values",
            "Iterator#\0iterator" => "%itself",
            "AsyncGenerator#\0asyncIterator" => "%asyncItself",
            "String#\0iterator" => "%points",
            _ => name,
        };
        MAP.with(|m| m.get(name).map(|&i| Bi(i)))
    }
    /// The method that every value of a class has, without those of plain objects.
    /// What all of a family are called, such as `Object#`.
    pub fn all(family: &str) -> impl Iterator<Item = &'static str> {
        NAMES.iter().filter_map(move |n| n.1.strip_prefix(family))
    }
    pub fn method(class: &str, name: &str) -> Option<Bi> {
        let typed = class == "Typed" && !ibex4_abi::NOT_TYPED.contains(&name);
        Bi::find(&format!("{class}#{name}")).or_else(|| typed.then(|| Bi::find(&format!("Array#{name}")))?)
    }
    /// What a built-in class has under a name, such as `from` in `Array.from`.
    pub fn of_class(class: &str, name: &str) -> Option<Bi> {
        let typed = TYPED_NAMES.contains(&class) && matches!(name, "from" | "of");
        if typed { Bi::find(&format!("TypedArray#{name}")) } else { Bi::find(&format!("{class}.{name}")) }
    }
    /// Its place among the classes of typed arrays.
    pub fn typed(self) -> Option<usize> {
        TYPED_NAMES.iter().position(|n| *n == self.name())
    }
    pub fn name(self) -> &'static str {
        NAMES[self.0 as usize].1
    }
    /// The class whose instances inherit from this, if it isn't a function.
    pub fn standard(self) -> Option<&'static str> {
        ibex4_abi::standard(self.name())
    }
    /// What the instances of a built-in class inherit from.
    pub fn prototype(class: &str) -> Option<Bi> {
        Bi::find(&format!("{class}.prototype"))
    }
    /// What the function itself says it's called.
    pub fn label(self) -> &'static str {
        if self.name() == "Function.prototype" {
            return "";
        }
        self.name().rsplit(['.', '#']).next().unwrap()
    }
}
impl std::fmt::Debug for Bi {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.name())
    }
}
