//! Lists the sources the studio carries (the library, the loader, the examples), so a new file can't be forgotten.
use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("studio/modkit is missing").flatten() {
        let p = e.path();
        if p.is_dir() { if e.file_name() != "target" { files(&p, out); } }
        else if p.extension().is_some_and(|x| x == "rs" || x == "toml" || x == "ld") { out.push(p); }
    }
}
fn main() {
    let home = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../modkit");
    let slash = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let mut out = String::from("pub const SDK: &[(&str, &str)] = &[\n");
    for folder in ["mkw", "runtime", "stub", "link"] {
        println!("cargo:rerun-if-changed={}", slash(&home.join(folder)));
        let mut all = vec![];
        files(&home.join(folder), &mut all);
        all.sort();
        for p in all { out += &format!("    ({:?}, include_str!({:?})),\n", slash(p.strip_prefix(&home).unwrap()), slash(&p)); }
    }
    out += "];\n/// Mods to start from: name, what it does (its first line), source.\npub const TEMPLATES: &[(&str, &str, &str)] = &[\n";
    let examples = home.join("examples");
    println!("cargo:rerun-if-changed={}", slash(&examples));
    let mut names: Vec<String> = std::fs::read_dir(&examples).expect("studio/modkit/examples is missing").flatten().filter(|e| e.path().join("src/lib.rs").is_file()).filter_map(|e| e.file_name().into_string().ok()).collect();
    // the empty one is offered first
    names.sort_by_key(|n| (n != "template", n.clone()));
    for n in names {
        let source = examples.join(&n).join("src/lib.rs");
        let text = std::fs::read_to_string(&source).unwrap();
        let about = text.lines().next().and_then(|l| l.strip_prefix("//! ")).unwrap_or(&n).trim_end_matches('.').to_owned();
        out += &format!("    ({n:?}, {about:?}, include_str!({:?})),\n", slash(&source));
    }
    out += "];\n";
    std::fs::write(PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("sources.rs"), out).unwrap();
}
