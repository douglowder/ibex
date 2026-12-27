//! What dates need: the calendar, the clocks of this place, and the texts that V8 reads and writes.
//!
//! A time is in milliseconds since the start of 1970, a whole number or NaN. Where it says "local", it's what the clocks
//! here show at some time, as if that were in UTC.

use crate::num::{is_space, trunc};
use crate::sys;
use crate::text::{Out, Text};
use crate::vm::*;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

const DAY: i64 = 86_400_000;
/// No time is further from the start.
const LAST: f64 = 8.64e15;

// ----- the calendar -----

/// The day on which a month begins, counted from the start of 1970. Months count from 0 and can be any number.
fn first_day(y: i64, m: i64) -> i64 {
    // Years that begin in March end with the day that some don't have.
    let months = y * 12 + m - 2;
    let (y, m) = (months.div_euclid(12), months.rem_euclid(12));
    let (era, y) = (y.div_euclid(400), y.rem_euclid(400));
    era * 146_097 + y * 365 + y / 4 - y / 100 + (153 * m + 2) / 5 - 719_468
}
/// The year, month and day of the month.
fn date_of(day: i64) -> [i64; 3] {
    let day = day + 719_468;
    let (era, n) = (day.div_euclid(146_097), day.rem_euclid(146_097));
    let y = (n - n / 1460 + n / 36_524 - n / 146_096) / 365;
    let n = n - (365 * y + y / 4 - y / 100);
    let m = (5 * n + 2) / 153;
    let late = (m >= 10) as i64;
    [era * 400 + y + late, m + 2 - 12 * late, n - (153 * m + 2) / 5 + 1]
}
/// The parts of a time: year, month, day, hours, minutes, seconds, milliseconds, and the day of the week.
fn parts(t: f64) -> [i64; 8] {
    let (day, ms) = ((t as i64).div_euclid(DAY), (t as i64).rem_euclid(DAY));
    let [y, m, d] = date_of(day);
    [y, m, d, ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000, (day + 4).rem_euclid(7)]
}
pub fn part(t: f64, k: i32) -> f64 {
    if t.is_nan() { t } else { parts(t)[k as usize] as f64 }
}
/// The time that the first seven parts say, which can all be out of their usual range.
fn made(p: [f64; 7]) -> f64 {
    if p.iter().any(|x| !x.is_finite()) || !(-1e6..=1e6).contains(&p[0]) || !(-1e7..=1e7).contains(&p[1]) {
        return f64::NAN;
    }
    let [y, m, d, h, min, s, ms] = p.map(trunc);
    let day = (first_day(y as i64, m as i64) - 1) as f64 + d;
    h * 3_600_000.0 + min * 60_000.0 + s * 1000.0 + ms + day * DAY as f64
}
/// The same as a program gives them, where years below 100 are in the last century.
pub fn from_parts(mut p: [f64; 7]) -> f64 {
    let y = trunc(p[0]);
    if (0.0..=99.0).contains(&y) {
        p[0] = 1900.0 + y;
    }
    made(p)
}
/// A time with `n` of its parts replaced, from the one numbered `k` on. A date and a time of day don't mix.
pub fn with(t: f64, k: i32, n: i32, new: [f64; 4]) -> f64 {
    if t.is_nan() {
        return t;
    }
    let (k, all) = (k as usize, parts(t));
    let n = (n.max(1) as usize).min(if k < 3 { 3 } else { 7 } - k);
    let mut p: [f64; 7] = core::array::from_fn(|i| all[i] as f64);
    p[k..k + n].copy_from_slice(&new[..n]);
    made(p)
}
/// A time, if there is one that far away.
pub fn clip(t: f64) -> f64 {
    if t >= -LAST && t <= LAST { trunc(t) + 0.0 } else { f64::NAN }
}

// ----- the clocks of this place -----

/// Clocks don't change twice in as many seconds, except where that made no difference to whoever looks at them.
const SPAN: i64 = 8 * 86_400;

/// How far the clocks here were ahead, lately asked for. Each entry has the number of a stretch of time, and how far they
/// were ahead at its start and its end, in seconds.
#[derive(Default)]
pub struct Zone {
    spans: [(i64, i32, i32); 32],
    ready: bool,
}
#[repr(C)]
#[derive(Default)]
struct Clock {
    parts: [i32; 9],
    ahead: i64,
    name: usize,
}
unsafe extern "C" {
    fn localtime_r(t: *const i64, to: *mut Clock) -> *mut Clock;
    fn tzset();
}

fn ahead_at(s: i64) -> i32 {
    let mut c = Clock::default();
    unsafe { localtime_r(&s, &mut c) };
    c.ahead as i32
}
/// How far the clocks are ahead at some time, in milliseconds.
fn ahead(vm: Vm, t: f64) -> f64 {
    let s = (t as i64).div_euclid(1000);
    let span = s.div_euclid(SPAN);
    let z = &mut vm.s().zone;
    if !z.ready {
        unsafe { tzset() };
        z.spans.fill((i64::MIN, 0, 0));
        z.ready = true;
    }
    let e = &mut z.spans[span as usize & 31];
    if e.0 != span {
        *e = (span, ahead_at(span * SPAN), ahead_at((span + 1) * SPAN));
    }
    1000.0 * if e.1 == e.2 { e.1 } else { ahead_at(s) } as f64
}
pub fn local(vm: Vm, t: f64) -> f64 {
    if t.is_nan() { t } else { t + ahead(vm, t) }
}
/// The time at which the clocks here show this. If they do so twice, it's the first. If they skip it, it's when they would
/// if they hadn't.
pub fn from_local(vm: Vm, t: f64) -> f64 {
    let day = DAY as f64;
    if !(t.abs() <= LAST + 30.0 * day) {
        return f64::NAN;
    }
    let t = trunc(t);
    let (before, after) = (ahead(vm, t - day), ahead(vm, t + day));
    let stays = before == after || ahead(vm, t - before) == before || ahead(vm, t - after) != after;
    clip(t - if stays { before } else { after })
}

/// V8 takes the name of what the clocks follow from a year that is much the same, for a time that 32 bits have no room for.
fn like(t: f64) -> f64 {
    if (0.0..=2_147_483_647_000.0).contains(&t) {
        return t;
    }
    let [y, m, d, ..] = parts(t);
    let leaps = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let first = (first_day(y, 0) + 4).rem_euclid(7);
    let recent = if leaps { 1956 } else { 1967 };
    let y = 2008 + (recent + first * 12 % 28 + 3 * 28 - 2008) % 28;
    ((first_day(y, m) + d - 1) * DAY + (t as i64).rem_euclid(DAY)) as f64
}
/// Adds what the clocks here follow at some time, as in "Central European Summer Time".
fn zone_name(o: &mut Out, t: f64) {
    type Open = extern "C" fn(*const u16, i32, *const core::ffi::c_char, i32, &mut i32) -> usize;
    type Set = extern "C" fn(usize, f64, &mut i32);
    type Get = extern "C" fn(usize, i32, &mut i32) -> i32;
    type Name = extern "C" fn(usize, i32, *const core::ffi::c_char, *mut u16, i32, &mut i32) -> i32;
    static READY: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];
    let mut e = 0;
    if READY[0].load(Relaxed) == 0 {
        let [open, set, get, name] = crate::locale::find([c"ucal_open", c"ucal_setMillis", c"ucal_get", c"ucal_getTimeZoneDisplayName"]);
        if [open, set, get, name].contains(&0) {
            sys::unsupported("naming the time zone on this system");
        }
        // The last number asks for the Gregorian calendar.
        let calendar = unsafe { core::mem::transmute::<usize, Open>(open) }(core::ptr::null(), 0, c"en_US".as_ptr(), 1, &mut e);
        READY.iter().zip([calendar, set, get, name]).for_each(|(r, x)| r.store(x, Relaxed));
    }
    let [calendar, set, get, name] = [0, 1, 2, 3].map(|i| READY[i].load(Relaxed));
    let mut to = [0; 128];
    let n = unsafe {
        core::mem::transmute::<usize, Set>(set)(calendar, like(t), &mut e);
        // How far summer time is ahead of the usual one, and the long names of each.
        let summer = core::mem::transmute::<usize, Get>(get)(calendar, 16, &mut e) != 0;
        core::mem::transmute::<usize, Name>(name)(calendar, if summer { 2 } else { 0 }, c"en_US".as_ptr(), to.as_mut_ptr(), 128, &mut e)
    };
    if e > 0 {
        sys::unsupported("naming this time zone");
    }
    let name = &to[..n as usize];
    // Apple's tables don't say what London's winter time is called, though they have the name for other places.
    if name.iter().copied().eq("GMT+00:00".bytes().map(u16::from)) {
        return o.ascii(b"Greenwich Mean Time");
    }
    name.iter().for_each(|&c| o.push(c));
}

// ----- texts -----

fn digits(o: &mut Out, n: i64, places: u32) {
    (0..places).rev().for_each(|i| o.push(b'0' as u16 + (n / 10i64.pow(i) % 10) as u16));
}
fn name(o: &mut Out, all: &[u8], i: i64) {
    o.ascii(&all[3 * i as usize..][..3]);
}
/// Adds a time: 0 in full, 1 only the date, 2 only the time of day, 3 in UTC, 4 the way ISO 8601 has it.
pub fn write(vm: Vm, o: &mut Out, t: f64, how: i32) {
    if t.is_nan() {
        return o.ascii(b"Invalid Date");
    }
    let shown = if how < 3 { local(vm, t) } else { t };
    let [y, m, d, h, min, s, ms, weekday] = parts(shown);
    let time = |o: &mut Out| {
        for (n, end) in [(h, b":"), (min, b":")] {
            digits(o, n, 2);
            o.ascii(end);
        }
        digits(o, s, 2);
    };
    if how == 4 {
        let long = !(0..=9999).contains(&y);
        if long {
            o.ascii(if y < 0 { b"-" } else { b"+" });
        }
        for (n, places, end) in [(y.abs(), if long { 6 } else { 4 }, b"-"), (m + 1, 2, b"-"), (d, 2, b"T")] {
            digits(o, n, places);
            o.ascii(end);
        }
        time(o);
        o.ascii(b".");
        digits(o, ms, 3);
        return o.ascii(b"Z");
    }
    if how != 2 {
        const MONTHS: &[u8] = b"JanFebMarAprMayJunJulAugSepOctNovDec";
        name(o, b"SunMonTueWedThuFriSat", weekday);
        o.ascii(if how == 3 { b", " } else { b" " });
        if how == 3 {
            digits(o, d, 2);
            o.ascii(b" ");
        }
        name(o, MONTHS, m);
        o.ascii(b" ");
        if how != 3 {
            digits(o, d, 2);
            o.ascii(b" ");
        }
        if y < 0 {
            o.ascii(b"-");
        }
        digits(o, y.abs(), if y.abs() > 99_999 { 6 } else if y.abs() > 9999 { 5 } else { 4 });
        if how == 1 {
            return;
        }
        o.ascii(b" ");
    }
    time(o);
    o.ascii(b" GMT");
    if how == 3 {
        return;
    }
    let minutes = (shown - t) as i64 / 60_000;
    o.ascii(if minutes < 0 { b"-" } else { b"+" });
    digits(o, minutes.abs() / 60, 2);
    digits(o, minutes.abs() % 60, 2);
    o.ascii(b" (");
    zone_name(o, t);
    o.ascii(b")");
}
pub fn text(vm: Vm, t: f64, how: i32) -> R {
    let mut o = Out::new(vm);
    write(vm, &mut o, t, how);
    o.done(vm)
}

/// A piece of a text that may be a date.
#[derive(Clone, Copy, PartialEq)]
enum Piece {
    End,
    /// The value of its first digits other than zeros at the start, and how many it has.
    Number(i32, usize),
    Mark(u8),
    /// From 1.
    Month(i32),
    /// Hours to add.
    Half(i32),
    /// Hours that a zone is ahead, and whether that was just `Z`.
    Zone(i32, bool),
    /// What stands between a date and a time.
    Between,
    Word,
    Space,
    Other,
}
/// The words that mean something. Only months can be longer than what is written here.
fn word(w: [u16; 3], n: usize) -> Piece {
    let w = w.map(|c| if c < 128 { c as u8 } else { 1 });
    let at = |all: &[u8]| all.chunks(3).position(|x| x == w).map(|i| i as i32);
    if let Some(i) = at(b"janfebmaraprmayjunjulaugsepoctnovdec") {
        return Piece::Month(i + 1);
    }
    let zones = at(b"cdtcstedtestmdtmstpdtpst").map(|i| [-5, -6, -4, -5, -6, -7, -7, -8][i as usize]);
    match &w {
        _ if n > 3 => Piece::Word,
        b"am\0" => Piece::Half(0),
        b"pm\0" => Piece::Half(12),
        b"ut\0" | b"utc" | b"z\0\0" | b"gmt" => Piece::Zone(0, n == 1),
        b"t\0\0" => Piece::Between,
        _ => zones.map_or(Piece::Word, |h| Piece::Zone(h, false)),
    }
}

struct Reader {
    t: Text,
    at: usize,
    next: Piece,
}
impl Reader {
    /// A character without a meaning ends the text.
    fn char(&self) -> u16 {
        if self.at < self.t.len() { self.t.at(self.at) } else { 0 }
    }
    fn digit(&self) -> Option<i32> {
        let c = self.char();
        (b'0' as u16..=b'9' as u16).contains(&c).then(|| c as i32 - b'0' as i32)
    }
    fn in_word(&self) -> bool {
        self.char() >= b'A' as u16 && !is_space(self.char())
    }
    fn read(&mut self) -> Piece {
        let (from, c) = (self.at, self.char());
        if c == 0 {
            return Piece::End;
        }
        if self.digit().is_some() {
            while self.digit() == Some(0) {
                self.at += 1;
            }
            let (mut n, mut places) = (0, 0);
            while let Some(d) = self.digit() {
                if places < 9 {
                    n = n * 10 + d;
                }
                places += 1;
                self.at += 1;
            }
            return Piece::Number(n, self.at - from);
        }
        if self.in_word() {
            let (mut w, mut n) = ([0; 3], 0);
            while self.in_word() {
                if n < 3 {
                    w[n] = self.char() | 32;
                }
                n += 1;
                self.at += 1;
            }
            return word(w, n);
        }
        self.at += 1;
        match c {
            c if is_space(c) => Piece::Space,
            c if c < 128 && b":-+.)".contains(&(c as u8)) => Piece::Mark(c as u8),
            c if c == b'(' as u16 => {
                // Everything up to the end of what's in parentheses.
                let mut depth = 1;
                while depth > 0 && self.char() != 0 {
                    depth += (self.char() == b'(' as u16) as i32 - (self.char() == b')' as u16) as i32;
                    self.at += 1;
                }
                Piece::Other
            }
            _ => Piece::Other,
        }
    }
    fn take(&mut self) -> Piece {
        let new = self.read();
        core::mem::replace(&mut self.next, new)
    }
    fn skip(&mut self, c: u8) -> bool {
        let is = self.next == Piece::Mark(c);
        if is {
            self.take();
        }
        is
    }
    fn sign(&self) -> Option<i32> {
        match self.next {
            Piece::Mark(b'+') => Some(1),
            Piece::Mark(b'-') => Some(-1),
            _ => None,
        }
    }
    /// A number with so many digits and in this range, which is taken if it's there.
    fn number(&mut self, places: usize, from: i32, to: i32) -> Option<i32> {
        match self.next {
            Piece::Number(n, k) if k == places && (from..=to).contains(&n) => {
                self.take();
                Some(n)
            }
            _ => None,
        }
    }
}
/// The first three digits behind the point. A number doesn't tell how many zeros it began with once it has more than nine.
fn thousandths(n: i32, places: usize) -> i32 {
    match places {
        1 => n * 100,
        2 => n * 10,
        _ => n / 10i32.pow(places.min(9) as u32 - 3),
    }
}

/// What a text has said so far.
#[derive(Default)]
struct Said {
    date: [i32; 3],
    /// How many of them.
    dates: usize,
    month: Option<i32>,
    iso: bool,
    time: [i32; 4],
    times: usize,
    half: Option<i32>,
    sign: Option<i32>,
    hours: Option<i32>,
    minutes: Option<i32>,
}
impl Said {
    fn date(&mut self, n: i32) -> bool {
        let room = self.dates < 3;
        if room {
            self.date[self.dates] = n;
            self.dates += 1;
        }
        room
    }
    fn time(&mut self, n: i32) -> bool {
        let room = self.times < 4;
        if room {
            self.time[self.times] = n;
            self.times += 1;
        }
        room
    }
    /// Can this be the next part of a time of day?
    fn fits(&self, n: i32) -> bool {
        matches!(self.times, 1 | 2) && n < 60 || self.times == 3 && n < 1000
    }
    fn last_time(&mut self, n: i32) {
        self.time(n);
        self.times = 4;
    }
    /// Reads as much as follows the standard. `None` if what comes then can't be anything, else the next piece.
    fn standard(&mut self, r: &mut Reader) -> Option<Piece> {
        if let Some(sign) = r.sign() {
            let mark = r.take();
            let Piece::Number(n, 6) = r.next else { return Some(mark) };
            r.take();
            if sign < 0 && n == 0 {
                return Some(mark);
            }
            self.date(sign * n);
        } else {
            let Some(n) = r.number(4, 0, 9999) else { return Some(r.take()) };
            self.date(n);
        }
        for last in [12, 31] {
            if !r.skip(b'-') {
                break;
            }
            let Some(n) = r.number(2, 1, last) else { return Some(r.take()) };
            self.date(n);
        }
        if r.next == Piece::Between {
            r.take();
            let hour = r.number(2, 0, 24)?;
            // The end of a day is a time too.
            let last = if hour == 24 { 0 } else { 59 };
            self.time(hour);
            r.skip(b':').then_some(())?;
            let n = r.number(2, 0, last)?;
            self.time(n);
            if r.skip(b':') {
                let n = r.number(2, 0, last)?;
                self.time(n);
                if r.skip(b'.') {
                    let Piece::Number(n, places) = r.next else { return None };
                    if hour == 24 && n > 0 {
                        return None;
                    }
                    r.take();
                    self.time(thousandths(n, places));
                }
            }
            if r.next == Piece::Zone(0, true) {
                r.take();
                self.zone(0);
            } else if let Some(sign) = r.sign() {
                r.take();
                self.sign = Some(sign);
                if let Piece::Number(n, 4) = r.next {
                    r.take();
                    (self.hours, self.minutes) = (Some(n / 100), Some(n % 100));
                    if n / 100 > 23 || n % 100 > 59 {
                        return None;
                    }
                } else {
                    self.hours = Some(r.number(2, 0, 23)?);
                    r.skip(b':').then_some(())?;
                    self.minutes = Some(r.number(2, 0, 59)?);
                }
            }
            if r.next != Piece::End {
                return None;
            }
        } else if r.next != Piece::End {
            return Some(r.take());
        }
        // Without a time it's a day in UTC, and with one it's here.
        if self.times == 0 {
            self.zone(0);
        }
        self.iso = true;
        Some(Piece::End)
    }
    fn zone(&mut self, hours: i32) {
        (self.sign, self.hours, self.minutes) = (Some(if hours < 0 { -1 } else { 1 }), Some(hours.abs()), Some(0));
    }
    /// Goes on with whatever people have written in dates over the years.
    fn anything(&mut self, r: &mut Reader, mut p: Piece) -> bool {
        let mut any = self.dates > 0;
        while p != Piece::End {
            match p {
                Piece::Number(n, _) => {
                    any = true;
                    if r.skip(b':') {
                        if r.skip(b':') {
                            if self.times > 0 {
                                return false;
                            }
                            self.time(n);
                            self.time(0);
                        } else {
                            if !self.time(n) {
                                return false;
                            }
                            r.skip(b'.');
                        }
                    } else if r.skip(b'.') && self.fits(n) {
                        self.time(n);
                        let Piece::Number(n, places) = r.take() else { return false };
                        self.last_time(thousandths(n, places));
                    } else if self.hours.is_some() && self.minutes.is_none() && n < 60 {
                        self.minutes = Some(n);
                    } else if self.fits(n) {
                        self.last_time(n);
                        if !matches!(r.next, Piece::End | Piece::Space | Piece::Zone(0, true)) && r.sign().is_none() {
                            return false;
                        }
                    } else {
                        if !self.date(n) {
                            return false;
                        }
                        r.skip(b'-');
                    }
                }
                Piece::Half(h) if self.times > 0 => self.half = Some(h),
                Piece::Month(m) => {
                    self.month = Some(m);
                    r.skip(b'-');
                }
                Piece::Zone(h, _) if any => self.zone(h),
                // Other words can only come before the first number, and not right before it.
                Piece::Half(_) | Piece::Zone(..) | Piece::Between | Piece::Word => {
                    if any || matches!(r.next, Piece::Number(..)) {
                        return false;
                    }
                }
                Piece::Mark(c @ (b'+' | b'-')) if self.times > 0 || self.hours == Some(0) && self.minutes == Some(0) => {
                    self.sign = Some(if c == b'+' { 1 } else { -1 });
                    let (mut n, mut places) = (0, 0);
                    if let Piece::Number(x, k) = r.next {
                        (n, places) = (x, k);
                        r.take();
                    }
                    any = true;
                    (self.hours, self.minutes) = match places {
                        _ if r.next == Piece::Mark(b':') => (Some(n), None),
                        1 | 2 => (Some(n), Some(0)),
                        3 | 4 => (Some(n / 100), Some(n % 100)),
                        _ => return false,
                    };
                }
                Piece::Mark(b'+' | b'-' | b')') if any => return false,
                _ => {}
            }
            p = r.take();
        }
        true
    }
    /// The seven parts, and how many seconds the zone is ahead if the text says that.
    fn done(mut self) -> Option<([f64; 7], Option<i64>)> {
        if self.dates == 0 {
            return None;
        }
        (self.dates..3).for_each(|i| self.date[i] = 1);
        let is_day = |n: i32| (1..=31).contains(&n);
        let [a, b, c] = self.date;
        let (mut y, m, d) = match self.month {
            None if self.iso || !is_day(a) => (a, b, c),
            None => (c, a, b),
            Some(m) if !is_day(a) => (a, m, b),
            Some(m) => (b, m, a),
        };
        if !self.iso && (0..100).contains(&y) {
            y += if y < 50 { 2000 } else { 1900 };
        }
        let [mut h, min, s, ms] = self.time;
        if let Some(half) = self.half {
            if h > 12 {
                return None;
            }
            h = h % 12 + half;
        }
        let end = h == 24 && min == 0 && s == 0 && ms == 0;
        if !(1..=12).contains(&m) || !is_day(d) || !(end || h < 24 && min < 60 && s < 60 && ms < 1000) {
            return None;
        }
        // V8 works this out in 32 bits, whatever the text says.
        let ahead = (self.hours.unwrap_or(0) as u32).wrapping_mul(3600).wrapping_add(self.minutes.unwrap_or(0) as u32 * 60);
        if self.sign.is_some() && ahead > i32::MAX as u32 {
            return None;
        }
        let zone = self.sign.map(|x| x as i64 * ahead as i64);
        Some(([y, m - 1, d, h, min, s, ms].map(|x| x as f64), zone))
    }
}
/// The time that a text means.
pub fn parse(vm: Vm, t: Text) -> f64 {
    let mut r = Reader { t, at: 0, next: Piece::End };
    r.take();
    let mut said = Said::default();
    let read = said.standard(&mut r).is_some_and(|p| said.anything(&mut r, p));
    match if read { said.done() } else { None } {
        Some((p, Some(zone))) => clip(made(p) - zone as f64 * 1000.0),
        Some((p, None)) => from_local(vm, made(p)),
        None => f64::NAN,
    }
}
/// What an object holds that is a date.
pub fn time_of(vm: Vm, r: R) -> f64 {
    number(crate::object::inner(vm, r))
}
/// Is it one? A class that extends `Date` makes them too.
pub fn is(vm: Vm, r: R) -> bool {
    crate::object::native(vm, r) == Some("Date")
}
/// The same for any value.
pub fn is_date(vm: Vm, v: V) -> bool {
    is_ref(v) && is(vm, v as R)
}
