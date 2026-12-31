//! Finds the tracks in a folder, and their real names, whatever kind of pack it came from.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mkw_formats::{archive::Archive, bmg::{Bmg, plain}};

#[derive(Clone, Debug, PartialEq)]
pub struct Track { pub path: PathBuf, pub name: String, pub by: String, pub pack: usize, /// The course it stands in for, if the pack says so.
    pub slot: Option<u8> }

const KINDS: [&str; 4] = ["szs", "wu8", "wbz", "wlz"];
/// Folders of packs that hold menus, sounds and the like.
const SKIP: [&str; 18] = ["kart", "driver", "loader", "ghosts", "scene", "ui", "assets", "binaries", "sound", "auto-add", "models", "demo", "boot", "thp", "rel", "sys", "previews", "my stuff"];

fn stem(p: &Path) -> String { p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() }
fn walk(d: &Path, deep: usize, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if deep > 0 && !SKIP.contains(&e.file_name().to_string_lossy().to_lowercase().as_str()) { walk(&p, deep - 1, out); }
        } else if track(&p) || p.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) { out.push(p); }
    }
}
fn track(p: &Path) -> bool { p.extension().is_some_and(|x| KINDS.iter().any(|k| x.eq_ignore_ascii_case(k))) && !stem(p).ends_with("_d") && !stem(p).ends_with("_demo") }
/// The tracks in a zip, folder by folder.
fn zipped(z: &Path) -> std::collections::BTreeMap<PathBuf, Vec<PathBuf>> {
    let mut o: std::collections::BTreeMap<PathBuf, Vec<PathBuf>> = Default::default();
    for p in crate::vfs::names(z) { if track(&p) && !p.strip_prefix(z).unwrap().parent().is_some_and(|d| d.iter().any(|x| SKIP.contains(&x.to_string_lossy().to_lowercase().as_str()))) { o.entry(p.parent().unwrap().into()).or_default().push(p); } } o
}
/// "Title v1.2 (Author,,Editor) [r32,clan]" as a title and authors.
fn split(s: &str) -> (String, String) {
    let s = s.trim_end_matches(".szs");
    let s = s.split(" [").next().unwrap_or(s).trim();
    match s.rfind(" (") { Some(i) if s.ends_with(')') => (s[..i].trim().into(), s[i + 2..s.len() - 1].split(',').filter(|x| !x.trim().is_empty()).map(str::trim).collect::<Vec<_>>().join(", ")), _ => (s.into(), String::new()) }
}
type Names = HashMap<String, (String, String, Option<u8>)>;
/// Name tables that packs keep in or beside the folder, by lower-case file name without its ending.
fn tables(root: &Path) -> Names {
    let mut n = Names::new();
    let around: Vec<PathBuf> = [Some(root), root.parent()].into_iter().flatten().map(Path::to_path_buf).collect();
    for d in &around {
        for d in [d.clone(), d.join("Binaries")] {
            for p in crate::vfs::files(&d) {
                if p.extension().is_none_or(|x| x != "pul") { continue; }
                let Ok(b) = crate::vfs::read(&p) else { continue };
                let Some(t) = b.starts_with(b"PULS").then(|| b.windows(8).position(|w| w == b"MESGbmg1")).flatten().and_then(|i| Bmg::parse(&b[i..]).ok()) else { continue };
                let by: HashMap<u32, &str> = t.list.iter().filter(|m| m.id >> 16 == 3).filter_map(|m| Some((m.id & 0xFFFF, m.text.as_deref()?.split('\n').next()?))).collect();
                // the cup list holds each track's course slot; its rows grew by two bytes in version 3
                let cups = b.windows(4).position(|w| w == b"CUPS").map(|i| &b[i..]);
                let slot = |i: u32| { let c = cups?; let (at, step) = match c.get(7)? { 2 => (24, 6), 3 => (28, 8), _ => return None }; c.get(at + i as usize * step).copied().filter(|s| *s < 32) };
                for m in t.list.iter().filter(|m| m.id >> 16 == 2) { if let Some(x) = &m.text { let i = m.id & 0xFFFF; n.entry(i.to_string()).or_insert((plain(x).trim_end_matches(" @").into(), by.get(&i).map(|s| plain(s)).unwrap_or_default(), slot(i))); } }
            }
        }
        for l in String::from_utf8_lossy(&crate::vfs::read(&d.join("wu8.list")).unwrap_or_default()).lines() {
            let f: Vec<&str> = l.split('|').collect();
            if let [_, file, _, _, name, ..] = f[..] && let Some((k, _)) = file.rsplit_once('.') { let (a, b) = split(name); n.entry(k.to_lowercase()).or_insert((a, b, None)); }
        }
        // three-digit course files are named in the menus' text from 0x7000 on
        let ui = d.join("Scene/UI");
        let menu = ["MenuOther_U", "MenuOther_E", "Race_U", "Race_E", "MenuSingle_U", "MenuSingle_E"].iter().find_map(|f| crate::vfs::read(&ui.join(f).with_extension("szs")).ok()).and_then(|b| Archive::parse(&b).ok()).and_then(|a| Bmg::parse(a.get("message/Common.bmg")?).ok());
        for m in menu.iter().flat_map(|m| &m.list).filter(|m| (0x7000..0x8000).contains(&m.id)) { if let Some(x) = m.text.as_ref().map(|t| plain(t)).filter(|x| !x.is_empty()) { let (a, b) = split(&x); n.entry(format!("{:03x}", m.id - 0x7000)).or_insert((a, b, None)); } }
    }
    n
}
/// Every track of one folder.
pub fn read(root: &Path, pack: usize) -> Vec<Track> {
    let mut files = vec![];
    // LE-CODE packs keep each track twice; the packed one has the real name
    let wu8 = root.join("wu8-files");
    if crate::vfs::is_zip(root) { files.push(root.into()); } else { walk(if root.join("wu8.list").is_file() && wu8.is_dir() { &wu8 } else { root }, 5, &mut files); }
    let (zips, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|p| !track(p));
    let mut all = named(files, &tables(root), pack);
    for (d, l) in zips.iter().flat_map(|z| zipped(z)) { all.extend(named(l, &tables(&d), pack)); }
    all
}
fn named(files: Vec<PathBuf>, names: &Names, pack: usize) -> Vec<Track> {
    files.into_iter().map(|path| {
        let s = stem(&path);
        let info = crate::vfs::read(&path.with_extension("json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| Some((v["title"].as_str()?.to_owned(), v["credit"].as_str().unwrap_or("").to_owned(), v["values"]["Property Slot"].as_str().and_then(|s| crate::play::SLOTS.iter().position(|x| s.trim().ends_with(x.0)).map(|i| i as u8)))));
        // arenas and missions have numbers of their own, which the list of tracks says nothing about
        let other = path.parent().and_then(|d| d.file_name()).map(|d| d.to_string_lossy().into_owned()).filter(|d| s.bytes().all(|c| c.is_ascii_digit()) && ["battle", "missionmode"].contains(&d.to_lowercase().as_str()));
        let info = info.or_else(|| Some((format!("{} {s}", if other?.eq_ignore_ascii_case("battle") { "Arena" } else { "Mission" }), String::new(), None)));
        let (name, by, slot) = info.or_else(|| names.get(&s.to_lowercase()).cloned()).unwrap_or_else(|| { let (a, b) = split(&s); (a, b, None) });
        Track { path, name, by, pack, slot }
    }).collect()
}
#[cfg(test)]
mod tests {
    #[test]
    fn titles_split() {
        assert_eq!(super::split("3DS Bowser's Castle v1.1 (ZPL,,Atlas) [r43,clan].szs"), ("3DS Bowser's Castle v1.1".into(), "ZPL, Atlas".into()));
        assert_eq!(super::split("Aquadrom Stage v3.3.mkd (SpyKid)"), ("Aquadrom Stage v3.3.mkd".into(), "SpyKid".into()));
        assert_eq!(super::split("beginner_course"), ("beginner_course".into(), String::new()));
    }
}
