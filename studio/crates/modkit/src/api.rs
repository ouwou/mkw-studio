//! The list of everything mods can call, made from the library's own sources so it can't fall behind.

const SOURCES: &[(&str, &str)] = &[
    ("mkw", include_str!("../../../modkit/mkw/src/lib.rs")),
    ("mkw: the Mod trait (events)", include_str!("../../../modkit/mkw/src/events.rs")),
    ("mkw::race", include_str!("../../../modkit/mkw/src/race.rs")),
    ("mkw::racer", include_str!("../../../modkit/mkw/src/racer.rs")),
    ("mkw::camera", include_str!("../../../modkit/mkw/src/camera.rs")),
    ("mkw::collision", include_str!("../../../modkit/mkw/src/collision.rs")),
    ("mkw::items", include_str!("../../../modkit/mkw/src/items.rs")),
    ("mkw::light", include_str!("../../../modkit/mkw/src/light.rs")),
    ("mkw::sound", include_str!("../../../modkit/mkw/src/sound.rs")),
    ("mkw::time", include_str!("../../../modkit/mkw/src/time.rs")),
    ("mkw::track", include_str!("../../../modkit/mkw/src/track.rs")),
    ("mkw::objects", include_str!("../../../modkit/mkw/src/objects.rs")),
    ("mkw::draw", include_str!("../../../modkit/mkw/src/draw.rs")),
    ("mkw::input", include_str!("../../../modkit/mkw/src/input.rs")),
    ("mkw::rng", include_str!("../../../modkit/mkw/src/rng.rs")),
    ("mkw::math", include_str!("../../../modkit/mkw/src/math.rs")),
    ("mkw::mem", include_str!("../../../modkit/mkw/src/mem.rs")),
    ("mkw::raw", include_str!("../../../modkit/mkw/src/raw.rs")),
];
/// One line per public thing: its declaration and the first sentence about it.
pub fn list() -> String {
    let mut out = String::from("# Everything in `mkw`\n\nMade from the sources by `cargo test -p mkw-modkit`; don't edit.\n");
    for (title, source) in SOURCES {
        out += &format!("\n## {title}\n\n");
        let (mut doc, mut hidden, mut in_trait) = (String::new(), false, false);
        for line in source.lines() {
            let t = line.trim();
            if let Some(d) = t.strip_prefix("///") { if doc.is_empty() { doc = d.trim().to_owned(); } continue; }
            if t.starts_with("#[doc(hidden)]") { hidden = true; continue; }
            if t.starts_with("#[") { continue; }
            if t.starts_with("pub trait Mod") { in_trait = true; } else if in_trait && line == "}" { in_trait = false; }
            let public = ["pub fn ", "pub const fn ", "pub unsafe fn ", "pub const ", "pub struct ", "pub enum ", "pub trait ", "macro_rules! "].iter().any(|p| t.starts_with(p)) || in_trait && t.starts_with("fn ");
            if public && !hidden {
                let end = t.find(" {").or_else(|| t.find(" = ")).unwrap_or(t.len());
                let name = t[..end].trim_end_matches(';').trim_start_matches("pub ");
                out += &format!("- `{name}`{}{doc}\n", if doc.is_empty() { "" } else { " – " });
            }
            (doc, hidden) = (String::new(), false);
        }
    }
    out
}
#[cfg(test)]
mod tests {
    #[test]
    fn api_list_is_current() {
        let to = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modkit/API.md");
        let new = super::list();
        if std::fs::read_to_string(&to).is_ok_and(|old| old.replace('\r', "") == new) { return; }
        std::fs::write(&to, new).unwrap();
    }
}
