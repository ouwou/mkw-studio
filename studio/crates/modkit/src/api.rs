//! The list of everything mods can call, made from the library's own sources so it can't fall behind.
use crate::names;
use crate::project::SDK;

/// The modules in the order someone gets to know them.
const MODULES: [(&str, &str); 20] = [
    ("events", "The Mod trait: what a mod can react to and decide"), ("lib", "Macros"), ("race", "race"), ("racer", "racer: the karts and bikes"), ("items", "items on the track"),
    ("objects", "objects of the track"), ("track", "track: the way around it, and its files"), ("ground", "ground: what is solid"), ("draw", "draw: words, pictures, shapes, things in the world"), ("camera", "camera"),
    ("light", "light"), ("sound", "sound"), ("input", "input"), ("time", "time"), ("task", "task: things that take their time"), ("tune", "tune: numbers to turn while the game runs"),
    ("save", "save"), ("rng", "rng: chance"), ("math", "math"), ("raw", "raw and mem: anywhere in the game"),
];
const TYPES: [&str; 8] = ["Item", "Character", "Vehicle", "Course", "Surface", "Sound", "Song", "Kind"];
fn source(module: &str) -> &'static str { SDK.iter().find(|f| f.0 == format!("mkw/src/{module}.rs")).map_or("", |f| f.1) }

/// The type an `impl` line is for; nothing if it gives the type somebody's trait, which says nothing new.
fn owner(line: &str) -> Option<&str> {
    let l = line.split(" {").next()?;
    if l.contains(" for ") { return None; }
    let l = l.strip_prefix("impl")?;
    let l = if l.starts_with('<') { l.split_once("> ")?.1 } else { l.trim_start() };
    Some(l.split(['<', ' ']).next().unwrap_or(l))
}
/// The end of a declaration: before its body or value, however many brackets come first.
fn head(t: &str) -> &str {
    let mut depth = 0i32;
    for (i, c) in t.char_indices() {
        match c { '(' | '[' | '<' => depth += 1, ')' | ']' => depth -= 1, '>' if !t[..i].ends_with('-') && !t[..i].ends_with('=') => depth -= 1, _ => {} }
        if depth <= 0 && (t[i..].starts_with(" {") || t[i..].starts_with(" = ") || c == ';') { return &t[..i]; }
    }
    t
}
fn module(name: &str, out: &mut String) {
    let (mut doc, mut done, mut hidden) = (String::new(), false, false);
    // the type whose functions these are; "" outside, nothing inside something that isn't for mods
    let mut of = Some("");
    let mut skip = false;
    // the struct whose fields these are
    let mut fields = None;
    for line in source(name).lines() {
        let t = line.trim();
        if line == "}" { (of, skip, fields) = (Some(""), false, None); }
        if skip { continue; }
        if let Some(d) = t.strip_prefix("///") {
            // up to the first empty line or example; a title isn't about what follows
            let d = d.trim();
            if d.is_empty() || d.starts_with("```") { done = !doc.is_empty(); } else if !done && !d.starts_with('#') { doc += if doc.is_empty() { "" } else { " " }; doc += d; }
            continue;
        }
        if t.starts_with("#[doc(hidden)]") { hidden = true; continue; }
        if t.starts_with("#[") || t.starts_with("//") { continue; }
        if let Some(s) = line.strip_prefix("pub struct ").and_then(|l| l.strip_suffix(" {")).filter(|_| !hidden) { fields = Some(s); }
        if let (Some(s), Some(f)) = (fields, line.strip_prefix("    pub ")) { *out += &format!("- `{s}.{}`{}{doc}\n", f.trim_end_matches(','), if doc.is_empty() { "" } else { " – " }); (doc, done, hidden) = (String::new(), false, false); continue; }
        if line.starts_with("impl") { of = if hidden { None } else { owner(line) }; }
        if line.starts_with("pub trait ") && line.ends_with('{') && !hidden { of = owner(&line.replace("pub trait", "impl")).map(|o| if o.starts_with("Mod") { "Mod" } else { "Float" }); }
        if line.starts_with("mod tests") || (line.starts_with("macro_rules!") || line.starts_with("impl")) && hidden { skip = !line.ends_with("}"); (doc, done, hidden) = (String::new(), false, false); continue; }
        // several in one line, as for short types
        let parts: Vec<&str> = if line.starts_with("impl") && line.ends_with('}') { t.split_once('{').map_or(vec![], |x| vec![x.1.trim()]) } else { vec![t] };
        for t in parts {
            let in_trait = matches!(of, Some("Mod" | "Float")) && t.starts_with("fn ");
            let public = ["pub fn ", "pub const fn ", "pub unsafe fn ", "pub async fn ", "pub const ", "pub static ", "pub struct ", "pub enum ", "pub trait "].iter().any(|p| t.starts_with(p));
            if !(public || in_trait) || hidden || of.is_none() { continue; }
            // an enum or a struct in one line is worth seeing whole
            let whole = (t.starts_with("pub enum ") || t.starts_with("pub struct ")) && t.ends_with('}');
            let said = if whole { t } else { head(t) };
            // fields nobody can reach aren't worth a word
            let said = if said.contains("struct ") && let Some(i) = said.find(" {").or_else(|| said.find('(')).filter(|i| !said[*i..].contains("pub ")) { &said[..i] } else { said };
            let said = said.trim_end_matches(';').trim_start_matches("pub ").replace("/** ", "/* ");
            let of = of.unwrap_or("");
            // the names a mod's own function will have, not that the library ignores them
            let clean = said.replace("(_", "(").replace(", _", ", ");
            let said = if of == "Mod" { &clean } else { &said };
            let said = if of.is_empty() || of == "Mod" { said.to_owned() } else if let Some(i) = said.find("fn ") { format!("{}{of}::{}", &said[..i + 3], &said[i + 3..]) } else if let Some(c) = said.strip_prefix("const ") { format!("const {of}::{c}") } else { said.to_owned() };
            *out += &format!("- `{said}`{}{doc}\n", if doc.is_empty() { "" } else { " – " });
        }
        if let Some(m) = t.strip_prefix("macro_rules! ").filter(|_| !hidden && name == "lib") { *out += &format!("- `{}!` – {doc}\n", m.trim_end_matches(" {")); }
        (doc, done, hidden) = (String::new(), false, false);
    }
}
/// One line per public thing: its declaration and what it does.
pub fn list() -> String {
    let mut out = String::from("# Everything in `mkw`\n\nMade from the sources by `cargo test -p mkw-modkit`; don't edit. `use mkw::prelude::*;` brings nearly all of it into scope.\n");
    for (name, title) in MODULES {
        out += &format!("\n## {title}\n\n");
        module(name, &mut out);
        if name == "raw" { module("mem", &mut out); }
    }
    out += "\n## Names\n\nEach is a number of the game in a type of its own. `{}` writes its name, `.0` is the number, and `Item(23)` makes one that has no name here.\n";
    for t in TYPES { out += &format!("\n### {t}\n\n{}\n", names::all(t).iter().map(|x| format!("`{}`", x.1)).collect::<Vec<_>>().join(", ")); }
    out
}
#[cfg(test)]
mod tests {
    #[test]
    fn api_list_is_current() {
        let to = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modkit/API.md");
        let new = super::list();
        for must in ["fn Racer::position(self) -> Vec3", "fn allow_hit(", "`tune!`", "GREEN_SHELL"] { assert!(new.contains(must), "{must}"); }
        if std::fs::read_to_string(&to).is_ok_and(|old| old.replace('\r', "") == new) { return; }
        std::fs::write(&to, new).unwrap();
    }
}
