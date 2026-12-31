//! The numbers of `tune!`: found in the compiled mods, read and turned in the running game, written back into the source.
use crate::elf::{Elf, u32be};
use std::path::Path;

/// What the bits mean. The numbers are those of `mkw::tune::Number`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind { Float, Whole, Signed, Switch, Color, Item, Sound }
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Tune {
    /// The mod it belongs to.
    pub owner: String,
    pub name: String,
    pub about: String,
    pub kind: Kind,
    /// The bits it starts with, and how far it goes.
    pub start: u32,
    pub range: Option<(u32, u32)>,
    /// Where it is in the game's memory.
    pub(crate) at: u32,
}
const SIZE: usize = 48;
pub(crate) fn find(elf: &[u8], image: &[u8], base: u32) -> Result<Vec<Tune>, String> {
    let e = Elf::parse(elf)?;
    let l = e.symbols_and_labels();
    let place = |n: &str| l.iter().find(|s| s.name == n).map(|s| s.address);
    let (Some(from), Some(to)) = (place("mkw_tunes"), place("mkw_tunes_end")) else { return Ok(vec![]) };
    let word = |at: u32| u32be(image, at.wrapping_sub(base) as usize);
    let text = |at: u32| { let (p, n) = (word(at).wrapping_sub(base) as usize, word(at + 4) as usize); String::from_utf8_lossy(image.get(p..p + n).unwrap_or(&[])).trim().to_owned() };
    Ok((from..to).step_by(SIZE).map(|at| Tune {
        owner: text(at), name: text(at + 8), about: text(at + 16),
        kind: [Kind::Float, Kind::Whole, Kind::Signed, Kind::Switch, Kind::Color, Kind::Item, Kind::Sound][(word(at + 24) as usize).min(6)],
        start: word(at + 28), range: (word(at + 40) != 0).then(|| (word(at + 32), word(at + 36))), at: at + 44,
    }).collect())
}
fn number(v: f32) -> String { let s = format!("{v}"); if s.contains('.') { s } else { format!("{s}.") } }
impl Tune {
    /// The way its value is written in Rust.
    pub fn code(&self, bits: u32) -> String {
        let named = |of: &str| crate::names::all(of).into_iter().find(|x| x.0 == bits).map_or(format!("{of}({bits})"), |x| format!("{of}::{}", x.1));
        match self.kind {
            Kind::Float => number(f32::from_bits(bits)),
            Kind::Whole => bits.to_string(),
            Kind::Signed => (bits as i32).to_string(),
            Kind::Switch => (bits != 0).to_string(),
            Kind::Color => format!("Color(0x{:04X}_{:04X})", bits >> 16, bits & 0xFFFF),
            Kind::Item => named("Item"),
            Kind::Sound => named("Sound"),
        }
    }
    /// The bits for a value from a test or an assistant.
    pub fn bits(&self, v: &serde_json::Value) -> Result<u32, String> {
        let bad = || format!("{} can't be {v}.", self.name);
        let text = v.as_str();
        let bits = match self.kind {
            Kind::Float => (v.as_f64().ok_or_else(bad)? as f32).to_bits(),
            Kind::Whole => u32::try_from(v.as_i64().ok_or_else(bad)?).map_err(|_| bad())?,
            Kind::Signed => i32::try_from(v.as_i64().ok_or_else(bad)?).map_err(|_| bad())? as u32,
            Kind::Switch => v.as_bool().ok_or_else(bad)? as u32,
            Kind::Color => match text { Some(t) => { let t = t.trim_start_matches(['#']).trim_start_matches("0x").replace('_', ""); let n = u32::from_str_radix(&t, 16).map_err(|_| bad())?; match t.len() { 6 => n << 8 | 0xFF, 8 => n, _ => return Err(bad()) } } None => v.as_u64().and_then(|n| n.try_into().ok()).ok_or_else(bad)? },
            Kind::Item | Kind::Sound => match text { Some(t) => crate::names::number(if self.kind == Kind::Item { "Item" } else { "Sound" }, t).ok_or_else(bad)?, None => v.as_u64().and_then(|n| n.try_into().ok()).ok_or_else(bad)? },
        };
        Ok(bits)
    }
    /// The source with this as the value it starts with. Nothing if the place can't be found.
    pub fn write_into(&self, source: &str, bits: u32) -> Option<String> {
        let place = self.place(source)?;
        Some(format!("{} {}{}", &source[..place.start], self.code(bits), &source[place.end..]))
    }
    /// Where its value stands in the source.
    fn place(&self, source: &str) -> Option<std::ops::Range<usize>> {
        let mut from = 0;
        while let Some(i) = source[from..].find(&self.name).map(|i| from + i) {
            from = i + self.name.len();
            let whole = !source[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_');
            let line = source[..i].rsplit('\n').next().unwrap_or("");
            let Some(rest) = source[from..].trim_start().strip_prefix(':').filter(|_| whole && !line.contains("//")) else { continue };
            // up to the end of the entry: the value, and maybe a range behind a comma outside any brackets
            let Some(eq) = rest.find('=').filter(|e| !rest[..*e].contains([';', '\n'])) else { continue };
            let value = &rest[eq + 1..];
            let mut depth = 0;
            let end = value.char_indices().find(|(_, c)| { match c { '(' | '[' | '{' => depth += 1, ')' | ']' | '}' => depth -= 1, _ => {} } depth <= 0 && matches!(c, ',' | ';') })?.0;
            let at = source.len() - value.len();
            return Some(at..at + end);
        }
        None
    }
}
/// The compiler puts them in any order; here they get the one they're written in.
pub(crate) fn as_written(tunes: &mut [Tune], folder: &Path, mods: &[String]) {
    fn sources(folder: &Path, out: &mut Vec<String>) {
        let mut inside: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
        inside.sort();
        for p in inside {
            if p.is_dir() { sources(&p, out); }
            else if p.extension().is_some_and(|e| e == "rs") { out.extend(std::fs::read_to_string(&p)); }
        }
    }
    let texts: Vec<Vec<String>> = mods.iter().map(|m| { let mut l = vec![]; sources(&folder.join(m).join("src"), &mut l); l }).collect();
    tunes.sort_by_cached_key(|t| {
        let owner = mods.iter().position(|m| *m == t.owner);
        let place = owner.and_then(|o| texts[o].iter().enumerate().find_map(|(n, s)| Some((n, t.place(s)?.start))));
        (owner.unwrap_or(usize::MAX), place.unwrap_or((usize::MAX, 0)))
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_value_goes_back_into_the_source() {
        let t = |name: &str, kind| Tune { owner: String::new(), name: name.into(), about: String::new(), kind, start: 0, range: None, at: 0 };
        let s = "// PULL is how hard\ntune! {\n    /// How PULL: strong\n    PULL: f32 = 0.25, 0. ..=1.;\n    BLUE: Color = Color::rgb(1, 2, 3);\n    MY_PULL: u32 = 4;\n    PRIZE: Item = Item::STAR;\n}\n";
        assert!(t("PULL", Kind::Float).write_into(s, 2f32.to_bits()).unwrap().contains("    PULL: f32 = 2., 0. ..=1.;\n"));
        assert!(t("BLUE", Kind::Color).write_into(s, 0x11223344).unwrap().contains("BLUE: Color = Color(0x1122_3344);\n    MY_PULL: u32 = 4;"));
        assert!(t("MY_PULL", Kind::Whole).write_into(s, 9).unwrap().contains("MY_PULL: u32 = 9;"));
        assert!(t("PRIZE", Kind::Item).write_into(s, 15).unwrap().contains("PRIZE: Item = Item::BULLET_BILL;"));
        assert!(t("NONE", Kind::Whole).write_into(s, 9).is_none());
        let (a, b, c) = (t("PULL", Kind::Float).place(s).unwrap(), t("BLUE", Kind::Color).place(s).unwrap(), t("PRIZE", Kind::Item).place(s).unwrap());
        assert!(a.end < b.start && b.end < c.start);
        assert_eq!(t("PRIZE", Kind::Item).bits(&"red shell".into()), Ok(1));
        assert_eq!(t("BLUE", Kind::Color).bits(&"#FF0080".into()), Ok(0xFF0080FF));
    }
}
