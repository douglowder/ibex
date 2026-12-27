//! Unicode properties in patterns. The compiler writes them out as the characters that have them, so that programs need
//! no tables. The tables here are of the same version as those of the Node that the tests compare with.

use ibex4_regex::Flags;
use unicode_properties::{GeneralCategory as Gc, UnicodeEmoji, UnicodeGeneralCategory, emoji::EmojiStatus};

/// Every name of a general category, and which of the smallest ones it consists of.
const CATEGORIES: [(&str, &str); 38] = [
    ("L Letter", "Lu Ll Lt Lm Lo"), ("LC Cased_Letter", "Lu Ll Lt"), ("Lu Uppercase_Letter", "Lu"), ("Ll Lowercase_Letter", "Ll"),
    ("Lt Titlecase_Letter", "Lt"), ("Lm Modifier_Letter", "Lm"), ("Lo Other_Letter", "Lo"), ("M Mark Combining_Mark", "Mn Mc Me"),
    ("Mn Nonspacing_Mark", "Mn"), ("Mc Spacing_Mark", "Mc"), ("Me Enclosing_Mark", "Me"), ("N Number", "Nd Nl No"),
    ("Nd Decimal_Number digit", "Nd"), ("Nl Letter_Number", "Nl"), ("No Other_Number", "No"), ("P Punctuation punct", "Pc Pd Ps Pe Pi Pf Po"),
    ("Pc Connector_Punctuation", "Pc"), ("Pd Dash_Punctuation", "Pd"), ("Ps Open_Punctuation", "Ps"), ("Pe Close_Punctuation", "Pe"),
    ("Pi Initial_Punctuation", "Pi"), ("Pf Final_Punctuation", "Pf"), ("Po Other_Punctuation", "Po"), ("S Symbol", "Sm Sc Sk So"),
    ("Sm Math_Symbol", "Sm"), ("Sc Currency_Symbol", "Sc"), ("Sk Modifier_Symbol", "Sk"), ("So Other_Symbol", "So"),
    ("Z Separator", "Zs Zl Zp"), ("Zs Space_Separator", "Zs"), ("Zl Line_Separator", "Zl"), ("Zp Paragraph_Separator", "Zp"),
    ("C Other", "Cc Cf Cs Co Cn"), ("Cc Control cntrl", "Cc"), ("Cf Format", "Cf"), ("Cs Surrogate", "Cs"), ("Co Private_Use", "Co"),
    ("Cn Unassigned", "Cn"),
];

fn category(c: u32) -> &'static str {
    let Some(c) = char::from_u32(c) else { return "Cs" };
    match c.general_category() {
        Gc::UppercaseLetter => "Lu",
        Gc::LowercaseLetter => "Ll",
        Gc::TitlecaseLetter => "Lt",
        Gc::ModifierLetter => "Lm",
        Gc::OtherLetter => "Lo",
        Gc::NonspacingMark => "Mn",
        Gc::SpacingMark => "Mc",
        Gc::EnclosingMark => "Me",
        Gc::DecimalNumber => "Nd",
        Gc::LetterNumber => "Nl",
        Gc::OtherNumber => "No",
        Gc::ConnectorPunctuation => "Pc",
        Gc::DashPunctuation => "Pd",
        Gc::OpenPunctuation => "Ps",
        Gc::ClosePunctuation => "Pe",
        Gc::InitialPunctuation => "Pi",
        Gc::FinalPunctuation => "Pf",
        Gc::OtherPunctuation => "Po",
        Gc::MathSymbol => "Sm",
        Gc::CurrencySymbol => "Sc",
        Gc::ModifierSymbol => "Sk",
        Gc::OtherSymbol => "So",
        Gc::SpaceSeparator => "Zs",
        Gc::LineSeparator => "Zl",
        Gc::ParagraphSeparator => "Zp",
        Gc::Control => "Cc",
        Gc::Format => "Cf",
        Gc::Surrogate => "Cs",
        Gc::PrivateUse => "Co",
        Gc::Unassigned => "Cn",
    }
}
/// What starts or goes on with an identifier although its category doesn't say so, and what doesn't although it does.
const STARTS: [u32; 8] = [0x1885, 0x1886, 0x2118, 0x212E, 0x309B, 0x309C, 0x30FB, 0xFF65];
const GOES_ON: [u32; 14] = [0xB7, 0x387, 0x1369, 0x136A, 0x136B, 0x136C, 0x136D, 0x136E, 0x136F, 0x1370, 0x1371, 0x19DA, 0x200C, 0x200D];
const SYNTAX: [u32; 1] = [0x2E2F];

fn starts(c: u32) -> bool {
    matches!(category(c), "Lu" | "Ll" | "Lt" | "Lm" | "Lo" | "Nl") && !SYNTAX.contains(&c) || STARTS[..6].contains(&c)
}
fn emoji(c: u32) -> EmojiStatus {
    char::from_u32(c).map_or(EmojiStatus::NonEmoji, |c| c.emoji_status())
}

/// The characters with a property, or nothing if it isn't one of these.
fn property(name: &str) -> Option<Vec<(u32, u32)>> {
    use EmojiStatus::*;
    let value = name.strip_prefix("General_Category=").or_else(|| name.strip_prefix("gc="));
    let parts = CATEGORIES.iter().find(|c| c.0.split(' ').any(|n| n == value.unwrap_or(name))).map(|c| c.1);
    let has: Box<dyn Fn(u32) -> bool> = match name {
        _ if let Some(p) = parts => Box::new(move |c| p.contains(category(c))),
        "Assigned" => Box::new(|c| category(c) != "Cn"),
        "ID_Start" | "IDS" => Box::new(starts),
        "ID_Continue" | "IDC" => Box::new(|c| starts(c) || matches!(category(c), "Mn" | "Mc" | "Nd" | "Pc") || STARTS.contains(&c) || GOES_ON.contains(&c)),
        "Emoji" => Box::new(|c| !matches!(emoji(c), NonEmoji | NonEmojiButEmojiComponent)),
        "Emoji_Presentation" | "EPres" => {
            Box::new(|c| matches!(emoji(c), EmojiPresentation | EmojiPresentationAndModifierBase | EmojiPresentationAndEmojiComponent | EmojiPresentationAndModifierAndEmojiComponent))
        }
        "Emoji_Modifier" | "EMod" => Box::new(|c| emoji(c) == EmojiPresentationAndModifierAndEmojiComponent),
        "Emoji_Modifier_Base" | "EBase" => Box::new(|c| matches!(emoji(c), EmojiModifierBase | EmojiPresentationAndModifierBase)),
        "Emoji_Component" | "EComp" => {
            Box::new(|c| matches!(emoji(c), NonEmojiButEmojiComponent | EmojiPresentationAndEmojiComponent | EmojiPresentationAndModifierAndEmojiComponent | EmojiOtherAndEmojiComponent))
        }
        _ => return None,
    };
    Some(ranges(has))
}
fn ranges(has: impl Fn(u32) -> bool) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = vec![];
    for c in (0..=0x10FFFF).filter(|&c| has(c)) {
        match out.last_mut() {
            Some(r) if r.1 + 1 == c => r.1 = c,
            _ => out.push((c, c)),
        }
    }
    out
}

/// What takes the place of the properties in a pattern: once `ASCII`, for finding mistakes in the pattern, and once the
/// characters themselves. Nothing if there are none or one isn't known.
pub fn spell(source: &str, flags: Flags) -> Option<(String, String)> {
    let s: Vec<char> = source.chars().collect();
    // With `v`, sets can be combined in more ways, and upper and lower case are the same before that.
    if !flags.points() || flags.sets && (flags.ignore_case || source.contains("--") || source.contains("&&")) {
        return None;
    }
    let (mut short, mut long, mut i, mut class, mut some) = (String::new(), String::new(), 0, false, false);
    while i < s.len() {
        let n = match s[i] {
            '\\' if matches!(s.get(i + 1..i + 3), Some(['p' | 'P', '{'])) => {
                let end = i + s[i..].iter().position(|&c| c == '}')?;
                let not = s[i + 1] == 'P';
                let mut all = property(&s[i + 3..end].iter().collect::<String>());
                if all.is_none() {
                    // Any other that patterns can have anyway stays.
                    let text: String = s[i..=end].iter().collect();
                    short += &text;
                    long += &text;
                } else if let Some(all) = &mut all {
                    if not {
                        let mut from = 0;
                        let mut rest: Vec<(u32, u32)> = vec![];
                        for &(a, b) in all.iter() {
                            if a > from {
                                rest.push((from, a - 1));
                            }
                            from = b + 1;
                        }
                        if from <= 0x10FFFF {
                            rest.push((from, 0x10FFFF));
                        }
                        *all = rest;
                    }
                    some = true;
                    short += "\\p{ASCII}";
                    long += if class { "" } else { "[" };
                    for &(a, b) in all.iter() {
                        write(&mut long, a);
                        if b > a {
                            long += if b > a + 1 { "-" } else { "" };
                            write(&mut long, b);
                        }
                    }
                    long += if class { "" } else { "]" };
                }
                end + 1 - i
            }
            '\\' => 2,
            '[' if class => return None,
            '[' => {
                class = true;
                1
            }
            ']' => {
                class = false;
                1
            }
            _ => 1,
        };
        if n < 3 {
            let text: String = s[i..s.len().min(i + n)].iter().collect();
            short += &text;
            long += &text;
        }
        i += n;
    }
    some.then_some((short, long))
}
fn write(out: &mut String, c: u32) {
    match char::from_u32(c) {
        Some(c) if c.is_ascii_alphanumeric() || !c.is_ascii() && !c.is_control() => out.push(c),
        _ => *out += &format!("\\u{{{c:x}}}"),
    }
}
