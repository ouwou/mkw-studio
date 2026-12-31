//! The folder of mods: one Rust package per mod, plus `.modkit` with what the studio writes (the library, the
//! loader and the program that joins the mods). A workspace file at the top lets editors understand the mods.
use std::path::{Path, PathBuf};

pub const INSIDE: &str = ".modkit";

// `SDK` and `TEMPLATES`: the sources that are compiled on this computer, carried inside the studio
include!(concat!(env!("OUT_DIR"), "/sources.rs"));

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
    write(&home.join("Cargo.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nmkw = {{ path = \"../{INSIDE}/sdk/mkw\" }}\n"))?;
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
