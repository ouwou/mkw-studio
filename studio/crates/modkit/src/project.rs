//! The folder of mods: one Rust package per mod, plus `.modkit` with what the studio writes (the library, the
//! loader and the program that joins the mods). A workspace file at the top lets editors understand the mods.
use std::path::{Path, PathBuf};

use crate::toolchain::TARGET;
use mkw_formats::tex::{self, Image};

pub const INSIDE: &str = ".modkit";

// `SDK` and `TEMPLATES`: the sources that are compiled on this computer, carried inside the studio
include!(concat!(env!("OUT_DIR"), "/sources.rs"));

/// The templates of earlier versions of the studio, whose library was another one. A mod that is still exactly one of them
/// gets the present text instead: there is nothing of its own in it that could be lost.
const OLD: [(u64, &str); 10] = [
    (0x4DD8BAB64A11A040, "black-hole"),
    (0xB5E4EDB09A230AEA, "coin-hunt"),
    (0xA77BA76441FC5BE2, "elimination"),
    (0x370EB69AB474A7AF, "hud"),
    (0xCE5366B99D200F91, "laps"),
    (0xD7D11309FE5C5FD9, "low-gravity"),
    (0xACBC89C0210B458C, "moving-obstacle"),
    (0xB286E6434BC229B8, "new-item"),
    (0xD76678383ACA87DD, "sunset"),
    (0xDF7172243062C280, "template"),
];
fn hash(t: &str) -> u64 { t.bytes().filter(|b| *b != b'\r').fold(0xCBF2_9CE4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01B3)) }
fn renew(home: &Path, name: &str) -> Result<(), String> {
    let f = home.join("src/lib.rs");
    let Some(old) = std::fs::read_to_string(&f).ok().map(|t| hash(&t)).and_then(|h| OLD.iter().find(|o| o.0 == h)) else { return Ok(()) };
    let Some(t) = TEMPLATES.iter().find(|t| t.0 == old.1) else { return Ok(()) };
    write(&f, t.2)?;
    write(&home.join("Cargo.toml"), &manifest(name))
}
/// The library's version as a mod names it.
const LIBRARY: &str = "0.2";
/// Whether a mod was written for the library as it is now.
pub(crate) fn is_current(folder: &Path, name: &str) -> bool { std::fs::read_to_string(folder.join(name).join("Cargo.toml")).is_ok_and(|t| t.contains(&format!("version = \"{LIBRARY}\""))) }
fn manifest(name: &str) -> String { format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nmkw = {{ path = \"../{INSIDE}/sdk/mkw\", version = \"{LIBRARY}\" }}\n") }

/// The pictures of a mod, by the name `picture!` takes.
pub fn pictures(folder: &Path, name: &str) -> Vec<(String, PathBuf)> {
    let from = folder.join(name).join("pictures");
    let (mut out, mut todo) = (vec![], vec![from.clone()]);
    while let Some(d) = todo.pop() {
        for f in std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()) {
            if f.is_dir() { todo.push(f); }
            else if f.extension().is_some_and(|e| ["png", "jpg", "jpeg", "gif"].iter().any(|x| e.eq_ignore_ascii_case(x))) { out.push((f.strip_prefix(&from).unwrap_or(&f).with_extension("").to_string_lossy().replace('\\', "/"), f)); }
        }
    }
    out.sort();
    out
}
/// Turns them into what the console draws, where `picture!` looks for them.
fn make_pictures(folder: &Path, name: &str) -> Result<(), String> {
    for (called, f) in pictures(folder, name) {
        let out = folder.join(INSIDE).join("pictures").join(name).join(format!("{called}.bin"));
        let time = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
        if time(&out).is_some() && time(&out) >= time(&f) { continue; }
        let bad = |e: String| format!("The picture \"{called}\" of {name} can't be used: {e}");
        let i = image::open(&f).map_err(|e| bad(e.to_string()))?.to_rgba8();
        if i.width() > 1024 || i.height() > 1024 { return Err(bad(format!("it is {} by {} dots, and the console draws 1024 by 1024 at most.", i.width(), i.height()))); }
        let i = Image { w: i.width(), h: i.height(), rgba: i.into_raw() };
        // small ones with all their colours, large ones packed four times as tight unless they have soft edges
        let format = if i.w * i.h <= 128 * 128 || i.clearness() == 2 { 5 } else { 14 };
        let mut b = vec![0u8; 32];
        for (k, v) in [i.w, i.h, format].into_iter().enumerate() { b[2 * k..2 * k + 2].copy_from_slice(&(v as u16).to_be_bytes()); }
        b.extend(tex::encode(format, &i).map_err(bad)?);
        let fail = |e: std::io::Error| format!("Couldn't write {}: {e}", out.display());
        if let Some(p) = out.parent() { std::fs::create_dir_all(p).map_err(fail)?; }
        std::fs::write(&out, b).map_err(fail)?;
    }
    Ok(())
}

/// Writes a file only when its contents change, so the compiler doesn't start over.
fn write(path: &Path, text: &str) -> Result<(), String> {
    if std::fs::read_to_string(path).is_ok_and(|old| old == text) { return Ok(()); }
    let fail = |e: std::io::Error| format!("Couldn't write {}: {e}", path.display());
    if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(fail)?; }
    std::fs::write(path, text).map_err(fail)
}
/// Whether a name will do for a mod: a Rust package name that stays a file name.
pub fn check_name(name: &str) -> Result<(), String> {
    let ok = name.len() <= 40 && name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !ok || matches!(name, "mkw" | "core" | "std" | "alloc" | "test") { return Err(format!("\"{name}\" can't be a mod's name. Use small letters, digits and dashes, starting with a letter.")); }
    Ok(())
}
/// The mods in the folder.
pub fn list(folder: &Path) -> Vec<String> {
    let mut l: Vec<String> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter(|e| e.path().join("Cargo.toml").is_file()).filter_map(|e| e.file_name().into_string().ok()).filter(|n| check_name(n).is_ok()).collect();
    l.sort();
    l
}
/// Makes a new mod from a template and answers with its source file.
pub fn create(folder: &Path, name: &str, template: &str) -> Result<PathBuf, String> {
    check_name(name)?;
    let source = TEMPLATES.iter().find(|t| t.0 == template).ok_or_else(|| format!("There's no template \"{template}\"."))?.2;
    let home = folder.join(name);
    if home.exists() { return Err(format!("There's already something called {name} in the folder of mods.")); }
    write(&home.join("Cargo.toml"), &manifest(name))?;
    write(&home.join("src/lib.rs"), source)?;
    prepare(folder, &list(folder))?;
    Ok(home.join("src/lib.rs"))
}
/// Writes everything a build of these mods needs, apart from the mods themselves.
pub fn prepare(folder: &Path, mods: &[String]) -> Result<(), String> {
    let inside = folder.join(INSIDE);
    for (path, text) in SDK {
        // inside the folder of mods the library is a plain package, not a workspace of its own
        let text = if *path == "mkw/Cargo.toml" { text.replace("[workspace]\n", "") } else { (*text).to_owned() };
        write(&inside.join("sdk").join(path), &text)?;
    }
    let members: String = list(folder).iter().map(|n| format!("\"{n}\", ")).collect();
    write(&folder.join("Cargo.toml"), &format!("# Written by the studio.\n[workspace]\nresolver = \"3\"\nmembers = [{members}]\nexclude = [\"{INSIDE}\"]\n"))?;
    write(&folder.join(".gitignore"), "/.modkit\n/target\n")?;
    // so that an editor, or `cargo check` typed there, looks at the mods as what they are
    let settings = folder.join(".cargo/config.toml");
    if !settings.is_file() { write(&settings, &format!("# Written by the studio.\n[build]\ntarget = \"{TARGET}\"\ntarget-dir = \"{INSIDE}/check\"\n"))?; }
    for n in list(folder) { renew(&folder.join(&n), &n)?; make_pictures(folder, &n)?; }
    let mut deps = String::new();
    let mut names = vec![];
    for m in mods {
        check_name(m)?;
        if !folder.join(m).join("Cargo.toml").is_file() { return Err(format!("There's no mod called {m}.")); }
        deps += &format!("{m} = {{ path = \"../../{m}\" }}\n");
        names.push(m.replace('-', "_"));
    }
    write(&inside.join("image/Cargo.toml"), &format!("[package]\nname = \"mkw-image\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lib]\ncrate-type = [\"staticlib\"]\n\n[dependencies]\nmkw = {{ path = \"../sdk/mkw\" }}\n{deps}\n[profile.release]\npanic = \"abort\"\nopt-level = 2\nlto = true\ncodegen-units = 1\ndebug = \"line-tables-only\"\noverflow-checks = true\n\n[workspace]\n"))?;
    write(&inside.join("image/src/lib.rs"), &format!("#![no_std]\nmkw::image!({});\n", names.join(", ")))?;
    Ok(())
}
pub(crate) fn sdk_link_script(folder: &Path, name: &str) -> PathBuf {
    let sdk = folder.join(INSIDE).join("sdk");
    sdk.join(match name { "mkw_stub" => "stub/link.ld", "mkw_runtime" => "runtime/link.ld", _ => "link/image.ld" })
}
