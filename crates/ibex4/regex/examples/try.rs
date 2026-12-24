//! Matches what the fuzzer sends: a pattern, flags, a text (in hexadecimal UTF-16) and a position on each line.
use ibex4_regex::{Flags, Matcher, Regex};
use std::io::{BufRead, Write};

fn main() {
    let units = |s: &str| -> Vec<u16> { s.as_bytes().chunks_exact(4).map(|c| u16::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap()).collect() };
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut m = Matcher::default();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let p: Vec<&str> = line.split(' ').collect();
        let (text, at) = (units(p[2]), p[3].parse().unwrap());
        let flags: Vec<u16> = p[1].encode_utf16().filter(|c| *c != '-' as u16).collect();
        let r = match Regex::new(&units(p[0]), Flags::new(&flags).unwrap()) {
            Ok(r) => r,
            Err(e) => {
                writeln!(out, "error {e:?}").unwrap();
                continue;
            }
        };
        let narrow: Option<Vec<u8>> = text.iter().map(|&c| u8::try_from(c).ok()).collect();
        let here = r.flags.sticky;
        let found = r.wide(&mut m, &text, at, here);
        if found {
            assert!((0..r.groups).all(|i| !r.sure[i] || m.group(i).is_some()), "a group that should be there isn't: {line}");
        }
        let show = |m: &Matcher| (0..r.groups).map(|i| m.group(i).map_or("-".into(), |g| format!("{},{}", g.0, g.1))).collect::<Vec<_>>().join(";");
        let a = if found { show(&m) } else { "none".into() };
        if let Some(t) = narrow {
            let b = if r.narrow(&mut m, &t, at, here) { show(&m) } else { "none".into() };
            assert_eq!(a, b, "one byte and two disagree: {line}");
        }
        writeln!(out, "{a}").unwrap();
    }
}
