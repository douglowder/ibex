//! What the functions behind the class `Date` give.

use super::*;

/// No time is further from the start of 1970, in milliseconds.
pub(super) const LAST: f64 = 8.64e15;

impl Infer {
    pub(super) fn date(&mut self, name: &str, args: &[Ty]) -> Ty {
        let whole = |lo: f64, hi: f64| Ty::num(Num { lo, hi, int: true, nan: true, nz: false });
        match name {
            "%dateText" => Ty::string(),
            "%dateOf" | "%dateWith" => Ty::number(),
            // The clocks of no place are a day ahead.
            "%dateLocal" => whole(-LAST - 86_400_000.0, LAST + 86_400_000.0),
            "%datePart" => {
                // Year, month, day, hours, minutes, seconds, milliseconds, and the day of the week.
                const PARTS: [(f64, f64); 8] = [(-271_822.0, 275_761.0), (0.0, 11.0), (1.0, 31.0), (0.0, 23.0), (0.0, 59.0), (0.0, 59.0), (0.0, 999.0), (0.0, 6.0)];
                let (lo, hi) = PARTS[args[1].num.lo as usize & 7];
                whole(lo, hi)
            }
            _ => whole(-LAST, LAST),
        }
    }
}
