//! `encodeURIComponent` and its relatives.

use crate::builtin::{arg, builtins, number_arg, string_of};
use crate::fail::{self, Say};
use crate::ops::to_str;
use crate::text::{self, Out, Text};
use crate::vm::*;
use alloc::vec::Vec;

/// What `encodeURI` leaves alone although it means something in an address, and `decodeURI` leaves encoded.
const RESERVED: &[u8] = b";/?:@&=+$,#";

fn malformed<T>(vm: Vm) -> Res<T> {
    fail::fail(vm, fail::URI, &[Say::Text("URI malformed")])
}

fn encode(vm: Vm, v: V, keep: &[u8]) -> Res<V> {
    let s = to_str(vm, v)?;
    let s = text::flat(vm, s);
    let stays = |c: u8| c.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&c) || keep.contains(&c);
    let t = text::text(vm, s);
    if let Text::One(b) = t {
        if b.iter().all(|&c| stays(c)) {
            return string_of(s);
        }
    }
    let mut o = Out::new(vm);
    let units: Vec<u16> = t.iter().collect();
    for c in char::decode_utf16(units) {
        let Ok(c) = c else { return malformed(vm) };
        if c.is_ascii() && stays(c as u8) {
            o.ascii(&[c as u8]);
            continue;
        }
        for &b in c.encode_utf8(&mut [0; 4]).as_bytes() {
            let digit = |n: u8| b"0123456789ABCDEF"[n as usize];
            o.ascii(&[b'%', digit(b >> 4), digit(b & 15)]);
        }
    }
    string_of(o.done(vm))
}

fn decode(vm: Vm, v: V, keep: &[u8]) -> Res<V> {
    let s = to_str(vm, v)?;
    let s = text::flat(vm, s);
    let t = text::text(vm, s);
    if t.iter().all(|c| c != b'%' as u16) {
        return string_of(s);
    }
    let units: Vec<u16> = t.iter().collect();
    // The byte that three characters stand for.
    let byte = |at: usize| -> Option<u8> {
        let digit = |i: usize| units.get(at + i).and_then(|&c| (c as u8 as char).to_digit(16).filter(|_| c < 128));
        (units.get(at) == Some(&(b'%' as u16))).then(|| Some((digit(1)? * 16 + digit(2)?) as u8))?
    };
    let (mut o, mut at) = (Out::new(vm), 0);
    while at < units.len() {
        if units[at] != b'%' as u16 {
            o.push(units[at]);
            at += 1;
            continue;
        }
        let Some(first) = byte(at) else { return malformed(vm) };
        let n = match first.leading_ones() {
            0 => 1,
            n @ 2..=4 => n as usize,
            _ => return malformed(vm),
        };
        let mut b = [first, 0, 0, 0];
        for i in 1..n {
            let Some(x) = byte(at + 3 * i) else { return malformed(vm) };
            b[i] = x;
        }
        let Ok(c) = core::str::from_utf8(&b[..n]) else { return malformed(vm) };
        if n == 1 && keep.contains(&first) {
            o.text(Text::One(&[b'%']));
            o.push(units[at + 1]);
            o.push(units[at + 2]);
        } else {
            c.encode_utf16().for_each(|c| o.push(c));
        }
        at += 3 * n;
    }
    string_of(o.done(vm))
}

builtins! {
    fn encode_uri(vm, this, a, made) { encode(vm, arg(a, 0), RESERVED) }
    fn encode_uri_component(vm, this, a, made) { encode(vm, arg(a, 0), b"") }
    fn decode_uri(vm, this, a, made) { decode(vm, arg(a, 0), RESERVED) }
    fn decode_uri_component(vm, this, a, made) { decode(vm, arg(a, 0), b"") }
    fn string_from_code_point(vm, this, a, made) {
        let mut o = Out::new(vm);
        for i in 0..a.len() {
            let x = number_arg(vm, a, i)?;
            if !(0.0..=1114111.0).contains(&x) || x as u32 as f64 != x {
                return fail::fail(vm, fail::RANGE, &[Say::Text("Invalid code point "), Say::Value(num(x))]);
            }
            match x as u32 {
                c @ ..0x10000 => o.push(c as u16),
                c => [0xD7C0 + (c >> 10), 0xDC00 + (c & 1023)].iter().for_each(|&c| o.push(c as u16)),
            }
        }
        string_of(o.done(vm))
    }
}
