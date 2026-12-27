//! The functions behind the class `Date`. Most are the runtime's.

use super::*;

impl Low<'_> {
    pub(super) fn date(&mut self, name: &str, a: &[V]) -> V {
        let rt = match name {
            "%dateParse" => {
                let s = self.flat_str(a[0]);
                return self.rt(Rt::date_parse, &[s]);
            }
            "%dateClip" => {
                let x = self.to_f64(a[0]);
                let size = self.e(Op::F1(Fun::Abs), &[x], Rep::F64);
                let last = self.f(8.64e15);
                let ok = self.cmp(Cc::Le, size, last);
                // Adding zero leaves only one of the two zeros.
                let (whole, zero) = (self.e(Op::F1(Fun::Trunc), &[x], Rep::F64), self.f(0.0));
                let whole = self.fpu(Fpu::Add, whole, zero);
                let none = self.f(f64::NAN);
                return self.sel(ok, whole, none);
            }
            "%dateLocal" => Rt::date_local,
            "%dateUTC" => Rt::date_utc,
            "%datePart" => Rt::date_part,
            "%dateText" => Rt::date_text,
            "%dateOf" => Rt::date_of,
            _ => Rt::date_with,
        };
        // Which part, how many, and what kind of text are whole numbers.
        let whole = |i: usize| i == 1 && rt != Rt::date_of || i == 2 && rt == Rt::date_with;
        let args: Vec<V> = a.iter().enumerate().map(|(i, &x)| if whole(i) { self.get(x, Rep::I32) } else { self.to_f64(x) }).collect();
        self.rt(rt, &args)
    }
}
