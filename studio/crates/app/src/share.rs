//! Finished mods: opens somebody's (a folder, a .zip, anything made for Riivolution) as a distribution that can be changed
//! like any other, and packs up one's own so that a friend only has to start it.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

use mkw_formats::{archive::{Archive, yaz0_pack}, bmg::Bmg, kmp::Kmp};
use rayon::prelude::*;

use crate::compare::{rules_back, words_differ};
use crate::dist::{self, AUTO, Cup, Dist, Entry, Progress, Start};
type Res<T> = Result<T, String>;
fn why(p: &Path) -> impl Fn(std::io::Error) -> String + '_ { move |e| format!("{}: {e}", p.display()) }

/// What came out of opening a mod.
pub struct Opened { pub file: PathBuf, pub name: String, pub tracks: usize, pub files: usize, /** What couldn't be taken over, in plain words. */ pub notes: Vec<String> }
pub fn is_package(p: &Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) }
/// Is this folder a mod, rather than a folder of tracks?
/// Whether a .zip holds a mod, going by the names in it, and not only tracks.
pub fn is_mod_package(p: &Path) -> bool { let Ok(f) = std::fs::File::open(p) else { return true }; zip::ZipArchive::new(std::io::BufReader::new(f)).map_or(true, |z| z.file_names().any(|n| { let n = n.to_lowercase(); n.ends_with(".xml") || n.ends_with("config.pul") || n.ends_with("main.dol") || n.ends_with("staticr.rel") })) }
pub fn is_mod(p: &Path) -> bool { p.is_dir() && find(p).is_some() }
/// The folder of a build made by the studio, or the list for Riivolution.
enum Found { Studio(PathBuf), List(Vec<PathBuf>) }
fn find(p: &Path) -> Option<Found> {
    let (mut studio, mut lists) = (None, vec![]);
    fn walk(d: &Path, deep: usize, studio: &mut Option<PathBuf>, lists: &mut Vec<PathBuf>) {
        if deep > 5 || studio.is_some() { return; } if d.join("pack.bin").is_file() && d.join("engine.bin").is_file() && d.join("mod.xml").is_file() { *studio = Some(d.into()); return; }
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, deep + 1, studio, lists); } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("xml")) && p.metadata().is_ok_and(|m| m.len() < 8 << 20) && std::fs::read_to_string(&p).is_ok_and(|s| s.contains("<wiidisc")) { lists.push(p); } }
    }
    walk(p, 0, &mut studio, &mut lists); studio.map(Found::Studio).or((!lists.is_empty()).then_some(Found::List(lists)))
}
fn unpack(zip: &Path, to: &Path, p: &Progress) -> Res<()> {
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(zip).map_err(why(zip))?)).map_err(|e| format!("This .zip can't be read: {e}"))?; p.all.store(z.len(), Relaxed); p.done.store(0, Relaxed); let mut left = 12u64 << 30;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| format!("This .zip is damaged: {e}"))?; p.done.store(i, Relaxed); let Some(n) = f.enclosed_name() else { continue }; if f.is_dir() { continue; }
        // a game that was packed along isn't needed
        if n.extension().is_some_and(|e| ["iso", "wbfs", "rvz", "wia", "ciso", "gcz", "exe", "dll"].contains(&e.to_string_lossy().to_lowercase().as_str())) { continue; }
        let at = to.join(n); std::fs::create_dir_all(at.parent().unwrap()).map_err(why(&at))?; let mut o = std::fs::File::create(&at).map_err(why(&at))?; let n = std::io::copy(&mut (&mut f).take(left), &mut o).map_err(why(&at))?; left -= n; if left == 0 { return Err("This .zip is far larger than a mod".into()); }
    } Ok(())
}
/// What stands between quotes after a name, in one tag.
pub fn value(tag: &str, name: &str) -> Option<String> { let k = tag.find(&format!(" {name}="))? + name.len() + 2; let q = tag[k..].chars().next().filter(|c| "\"'".contains(*c))?; let r = &tag[k + 1..]; Some(r[..r.find(q)?].replace("&amp;", "&").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">")) }
/// The files a Riivolution list puts on the disc: place on the disc and where it comes from.
fn listed(xml: &Path, disc: &BTreeMap<String, String>) -> Vec<(String, PathBuf)> {
    let Ok(s) = std::fs::read_to_string(xml) else { return vec![] }; let mut out = vec![]; let mut root = String::new();
    for t in s.split('<').skip(1).filter_map(|t| t.split('>').next()) {
        let kind = t.split_whitespace().next().unwrap_or(""); if matches!(kind, "wiidisc" | "patch") && let Some(r) = value(t, "root") { root = r; } if kind != "file" && kind != "folder" { continue; }
        let Some(from) = value(t, "external") else { continue }; let clean = |s: &str| s.trim_start_matches('/').trim_end_matches('/').to_owned(); let rel = if from.starts_with('/') { clean(&from) } else { format!("{}/{}", clean(&root), clean(&from)) }; if rel.contains("..") { continue; }
        // the card's top folder is somewhere above the list
        let Some(p) = xml.ancestors().skip(1).take(4).flat_map(|a| [a.join(rel.trim_start_matches('/')), a.join(clean(&from))]).find(|p| p.exists()) else { continue }; let at = value(t, "disc").map(|d| clean(&d).to_lowercase());
        if p.is_file() { let at = at.unwrap_or_else(|| p.file_name().unwrap().to_string_lossy().to_lowercase()); let l: Vec<&String> = if at.contains('/') { disc.get(&at).into_iter().collect() } else { disc.iter().filter(|d| d.0.rsplit('/').next() == Some(&at)).map(|d| d.1).collect() }; out.extend(l.into_iter().map(|d| (d.clone(), p.clone()))); }
        else { match at { Some(at) => { let mut l = vec![]; fn walk(d: &Path, l: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, l); } else { l.push(p); } } } walk(&p, &mut l);
                for f in l { let r = f.strip_prefix(&p).unwrap().to_string_lossy().replace('\\', "/").to_lowercase(); if let Some(d) = disc.get(format!("{at}/{r}").trim_start_matches('/')) { out.push((d.clone(), f)); } } }
            None => out.extend(dist::mod_files(&p, disc)) } }
    } out
}
fn w(b: &[u8], at: usize) -> Res<usize> { b.get(at..at + 4).map(|x| u32::from_be_bytes(x.try_into().unwrap()) as usize).ok_or_else(|| "The list of tracks is cut short".into()) }
fn h(b: &[u8], at: usize) -> Res<u16> { b.get(at..at + 2).map(|x| u16::from_be_bytes([x[0], x[1]])).ok_or_else(|| "The list of tracks is cut short".into()) }
struct Listed { name: String, by: String, tags: String, slot: u8, laps: u8, flags: u8, file: u16, song: u16 }
/// Reads the table of tracks back. Its texts are numbers of pictures; `signs` says which letter each one is.
fn table(b: &[u8], signs: Option<Vec<char>>) -> Res<(Vec<Listed>, Vec<(String, Vec<u16>)>, Start)> {
    if !b.starts_with(b"MKWS") || !(1..=2).contains(&w(b, 4)?) { return Err("Its list of tracks is of another version".into()); }
    let guessed = signs.is_none(); let signs = match signs { Some(s) => s, None => dist::signs_of(b)? }; let text = |at: usize| -> Res<String> { let n = h(b, at)? as usize; (0..n.min(200)).map(|i| Ok(signs.get(h(b, at + 2 + i * 2)? as usize).copied().unwrap_or('?'))).collect::<Res<String>>().map(|t| if guessed { dist::one_script(&t) } else { t }) };
    let (n, g, t, gs, m) = (w(b, 8)?, w(b, 12)?, w(b, 20)?, w(b, 24)?, w(b, 28)?); if n > 9999 || g > 60000 { return Err("Its list of tracks is damaged".into()); }
    let l = (0..n).map(|i| { let a = t + i * 24; let b4 = b.get(a + 12..a + 15).ok_or("The list of tracks is cut short")?; Ok(Listed { name: text(w(b, a)?)?, by: text(w(b, a + 4)?)?, tags: text(w(b, a + 8)?)?, slot: b4[0], laps: b4[1], flags: b4[2], file: h(b, a + 16)?, song: h(b, a + 18)? }) }).collect::<Res<Vec<_>>>()?;
    let mut cups = vec![]; for i in 0..g { let a = gs + i * 16; if w(b, a + 4)? != 0 { continue; } let (f, c) = (w(b, a + 8)?, w(b, a + 12)?.min(9999)); cups.push((text(w(b, a)?)?, (0..c).map(|k| h(b, m + (f + k) * 2)).collect::<Res<Vec<_>>>()?)); }
    Ok((l, cups, match w(b, 52)? { 1 => Start::Title, 2 => Start::Track(w(b, 56)? as u32), _ => Start::Browser }))
}
/// Makes a distribution out of a finished mod. Everything it needs is copied, so the original can go away.
pub fn open(from: &Path, library: &Path, game: &Path, p: &Progress) -> Res<Opened> {
    let dir = library.join("distributions"); std::fs::create_dir_all(&dir).map_err(why(&dir))?; let say = |s: &str| *p.what.lock().unwrap() = s.into();
    let temp = dir.join(format!(".opening {}", std::process::id())); struct Gone(Option<PathBuf>); impl Drop for Gone { fn drop(&mut self) { if let Some(p) = &self.0 { _ = std::fs::remove_dir_all(p); } } } let mut gone = Gone(None);
    let root = if is_package(from) { say("Unpacking"); gone.0 = Some(temp.clone()); unpack(from, &temp, p)?; temp.as_path() } else { from };
    let disc = dist::disc_files(game); let mut notes = vec![]; let mut d = Dist { name: from.file_stem().unwrap_or_default().to_string_lossy().into_owned(), ..Default::default() };
    let found = find(root); let mut code = None; let mut files: BTreeMap<String, PathBuf> = BTreeMap::new(); let mut rows = (vec![], vec![], Start::Title); let mut base = root.to_owned();
    match &found {
        Some(Found::Studio(s)) => {
            base = s.clone(); let xml = std::fs::read_to_string(s.join("mod.xml")).map_err(why(s))?; if let Some(n) = xml.split('<').find(|t| t.starts_with("option ")).and_then(|t| value(t, "name")) { d.name = n; }
            let signs = std::fs::read_to_string(s.join("letters.txt")).ok().map(|s| s.chars().collect()); rows = table(&std::fs::read(s.join("pack.bin")).map_err(why(s))?, signs)?; files.extend(dist::mod_files(&s.join("x"), &disc)); code = Some(s.join("StaticR.rel"));
        }
        Some(Found::List(l)) => { for x in l { files.extend(listed(x, &disc)); } if files.is_empty() { files.extend(dist::mod_files(root, &disc)); } if l.len() > 1 { notes.push(format!("It has {} lists of files; all of them were taken.", l.len())); } if let Some(p) = files.remove("rel/StaticR.rel") { code = Some(p); } }
        None => files.extend(dist::mod_files(root, &disc)),
    }
    if files.is_empty() && rows.0.is_empty() { return Err("There's nothing in it that belongs to Mario Kart Wii: no build of the studio, no Riivolution list and no files named like the game's.".into()); }
    let name = { let own = if d.name.trim().is_empty() { "Opened mod".to_owned() } else { d.name.trim().to_owned() }; let mut n = own.clone(); let mut i = 2; while dir.join(format!("{}.json", dist::folder(&n))).exists() || dir.join(format!("{}.files", dist::folder(&n))).exists() { n = format!("{own} {i}"); i += 1; } n }; d.name = name.clone();
    let file = dir.join(format!("{}.json", dist::folder(&name))); let place = |e: &str| file.with_file_name(format!("{}.{e}", dist::folder(&name))); let own = place("files"); d.own = own.clone();
    let undo = |e: String| { for x in ["files", "tracks", "songs"] { _ = std::fs::remove_dir_all(place(x)); } e };
    (|| -> Res<Opened> {
        say("Copying"); p.all.store(files.len() + rows.0.len(), Relaxed); p.done.store(0, Relaxed); let mut songs = BTreeMap::new();
        files.par_iter().map(|(at, f)| { p.done.fetch_add(1, Relaxed); let b = std::fs::read(f).map_err(why(f))?; if std::fs::metadata(game.join("files").join(at)).is_ok_and(|m| m.len() == b.len() as u64) && std::fs::read(game.join("files").join(at)).is_ok_and(|g| g == b) { return Ok(None); }
            let song = at.to_lowercase().starts_with("sound/strm/"); let to = if song { place("songs").join(at.rsplit('/').next().unwrap()) } else { own.join(at) }; std::fs::create_dir_all(to.parent().unwrap()).map_err(why(&to))?; std::fs::write(&to, &b).map_err(why(&to))?; Ok(song.then(|| (at.rsplit('/').next().unwrap().to_owned(), to))) }).collect::<Res<Vec<_>>>()?.into_iter().flatten().for_each(|(k, v)| { songs.insert(k, v); });
        d.songs = songs; let mut used = BTreeSet::new();
        // tracks get their names back as file names
        let made: Vec<Option<Entry>> = rows.0.iter().map(|r| { p.done.fetch_add(1, Relaxed); let f = base.join(format!("t/{:04}.szs", r.file)); let copy = |f: &Path, kind: &str, end: &str, used: &mut BTreeSet<String>| -> Res<PathBuf> { let mut n = dist::folder(&r.name); let mut i = 2; while !used.insert(format!("{kind}/{}", n.to_lowercase())) { n = format!("{} {i}", dist::folder(&r.name)); i += 1; } let to = place(kind).join(format!("{n}.{end}")); std::fs::create_dir_all(to.parent().unwrap()).map_err(why(&to))?; std::fs::copy(f, &to).map_err(why(f))?; Ok(to) };
            let to = match copy(&f, "tracks", "szs", &mut used) { Ok(t) => t, Err(e) => { notes.push(format!("{} is missing: {e}", r.name)); return None; } }; let k = std::fs::read(&to).ok().and_then(|b| Archive::parse(&b).ok()).and_then(|a| Kmp::parse(a.get("course.kmp")?).ok());
            let (slot, laps) = k.map_or((r.slot, r.laps), |k| (if dist::slot_for(&k) == r.slot { AUTO } else { r.slot }, if k.rows(b"STGI").first().map_or(3, |x| x[0]).clamp(1, 127) == r.laps { 0 } else { r.laps }));
            let music = if r.flags & 1 > 0 { copy(&base.join(format!("m/{:04}.brstm", r.song)), "songs", "brstm", &mut used).ok() } else { None }; if r.flags & 3 == 1 { d.steady = true; }
            Some(Entry { file: to, name: r.name.clone(), by: r.by.clone(), tags: r.tags.split(", ").filter(|t| !t.is_empty()).map(str::to_owned).collect(), slot, laps, music, coins: r.flags & 8 > 0 }) }).collect();
        d.cups = rows.1.iter().map(|(n, l)| Cup { name: n.clone(), tracks: l.iter().filter_map(|i| made.get(*i as usize)?.clone()).collect() }).collect(); d.start = rows.2.clone();
        say("Finding out what was changed"); recover(&mut d, game)?;
        if let Some(c) = code.filter(|c| c.is_file()) { let large = files.keys().filter(|a| a.to_lowercase().starts_with("race/kart/")).map(|a| dist::unpacked(&own.join(a))).max().unwrap_or(0); match dist::code_back(game, &std::fs::read(&c).map_err(why(&c))?, large) { Ok(l) => d.code = l, Err(e) => notes.push(e) } }
        d.save(&file)?; let n = d.songs.len() + count(&own); Ok(Opened { file: file.clone(), name: name.clone(), tracks: d.count(), files: n, notes: std::mem::take(&mut notes) })
    })().map_err(undo)
}
fn count(d: &Path) -> usize { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| if e.path().is_dir() { count(&e.path()) } else { 1 }).sum() }
/// Changed texts and numbers out of the copied files, so they show up in the editors for them.
fn recover(d: &mut Dist, game: &Path) -> Res<()> {
    for c in dist::tongues(&game.join("files")) { recover_words(d, game, c)?; } let read = |p: PathBuf| -> Res<Archive> { Archive::parse(&std::fs::read(&p).map_err(why(&p))?) };
    let at = "Race/Common.szs"; if d.own.join(at).is_file() && let (Ok(o), Ok(mut n)) = (read(game.join("files").join(at)), read(d.own.join(at))) && let Some(r) = rules_back(&o, &n) && !r.is_empty() { for f in ["kartParam.bin", "driverParam.bin", "ItemSlot.bin", "minigame.kmg", "kartCameraParam.bin"] { if let Some(b) = o.get(f) { n.set(f, b.to_vec()); } } settle(&d.own, at, &o, &n)?; d.rules = r; } Ok(())
}
/// The changed texts of one language.
fn recover_words(d: &mut Dist, game: &Path, c: char) -> Res<()> {
    let disc = dist::disc_files(game); let ui: Vec<String> = disc.values().filter(|a| dist::tongue_of(a) == Some(c) && d.own.join(a).is_file()).cloned().collect(); let read = |p: PathBuf| -> Res<Archive> { Archive::parse(&std::fs::read(&p).map_err(why(&p))?) };
    // the same message is in many files: only one that says the same everywhere is taken
    let l: Vec<(String, Archive, Archive)> = ui.into_par_iter().filter_map(|a| Some((a.clone(), read(game.join("files").join(&a)).ok()?, read(d.own.join(&a)).ok()?))).collect(); let mut said: HashMap<String, Option<String>> = HashMap::new();
    let all = |a: &Archive| -> Vec<(String, Bmg)> { a.entries.iter().filter(|e| e.path.ends_with(".bmg")).filter_map(|e| Some((e.path.clone(), Bmg::parse(e.data.as_ref()?).ok()?))).collect() }; let stem = |p: &str| p.rsplit('/').next().unwrap().trim_end_matches(".bmg").to_owned();
    for (_, o, n) in &l { let o: HashMap<String, Bmg> = all(o).into_iter().collect(); for (p, n) in all(n) { let Some(o) = o.get(&p) else { continue }; for (id, was, now) in words_differ(o, &n) { let v = match (was, now) { (Some(_), Some(t)) => Some(t), _ => None }; said.entry(dist::word_key(&stem(&p), id)).and_modify(|s| if *s != v { *s = None; }).or_insert(v); } } }
    // a changed word has to be changed in every copy, or the ones the mod left alone would change too
    for (a, o, n) in &l { _ = a; let n: HashMap<String, Bmg> = all(n).into_iter().collect(); for (p, o) in all(o) { let f = stem(&p); for m in &o.list { let k = dist::word_key(&f, m.id); if let Some(Some(t)) = said.get(&k) && n.get(&p).is_some_and(|n| n.get(m.id) != Some(t.as_str())) { said.insert(k, None); } } } }
    let had: BTreeSet<&String> = l.iter().map(|x| &x.0).collect(); for a in disc.values().filter(|a| dist::tongue_of(a) == Some(c) && !had.contains(a)) { let Ok(o) = read(game.join("files").join(a)) else { continue }; for (p, o) in all(&o) { let f = stem(&p); for m in &o.list { let k = dist::word_key(&f, m.id); if said.get(&k).is_some_and(|s| s.is_some() && s.as_deref() != m.text.as_deref()) { said.insert(k, None); } } } }
    l.into_par_iter().map(|(at, o, mut n)| {
        let mut hit = false; for (p, was) in all(&o) { let f = stem(&p); let Some(mut now) = n.get(&p).and_then(|b| Bmg::parse(b).ok()) else { continue }; let mut any = false; for (id, a, _) in words_differ(&was, &now) { if let (Some(Some(_)), Some(a)) = (said.get(&dist::word_key(&f, id)), a) { now.set(id, &a); any = true; } }
            if any { hit = true; let same = words_differ(&was, &now).is_empty() && now.list.len() == was.list.len(); n.set(&p, if same { o.get(&p).unwrap().to_vec() } else { now.write() }); } }
        if hit { settle(&d.own, &at, &o, &n)?; } Ok(())
    }).collect::<Res<Vec<()>>>()?;
    // only for this language, as it was in the files
    d.words.extend(said.into_iter().filter_map(|(k, v)| Some((format!("{k}@{c}"), v?)))); Ok(())
}
/// Writes a changed file, or takes it away when nothing in it differs from the game's any more.
fn settle(own: &Path, at: &str, old: &Archive, new: &Archive) -> Res<()> { let l = |a: &Archive| a.entries.iter().filter_map(|e| Some((e.path.to_lowercase(), e.data.clone()?))).collect::<BTreeMap<_, _>>(); let p = own.join(at); if l(old) == l(new) { std::fs::remove_file(&p).map_err(why(&p)) } else { crate::vfs::write_safely(&p, &yaz0_pack(&new.write(), 32)) } }

// ---- giving it to somebody
const START: &str = include_str!("../assets/start.ps1");
/// Files of a build that belong into a package, with their place in it.
fn parts(built: &Path) -> Vec<(String, PathBuf)> {
    let mut out = vec![]; for f in ["mod.xml", "pack.bin", "engine.bin", "StaticR.rel", "letters.txt", "mods.bin"] { let p = built.join(f); if p.is_file() { out.push((f.to_owned(), p)); } }
    fn walk(root: &Path, d: &Path, out: &mut Vec<(String, PathBuf)>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(root, &p, out); } else { out.push((p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), p)); } } } for d in ["t", "p", "m", "x"] { walk(built, &built.join(d), &mut out); } out.sort(); out
}
/// A short sign that is the same for everybody who has exactly this version.
fn sign(l: &[(String, PathBuf)]) -> Res<String> {
    let mix = |b: &[u8]| { let mut h = 0xCBF2_9CE4_8422_2325u64 ^ b.len() as u64; let (c, r) = b.as_chunks::<8>(); for x in c { h = (h ^ u64::from_le_bytes(*x)).wrapping_mul(0x0100_0000_01B3).rotate_left(23); } for x in r { h = (h ^ *x as u64).wrapping_mul(0x0100_0000_01B3); } h ^ h >> 29 };
    let l = l.par_iter().map(|(n, p)| Ok(mix(n.as_bytes()) ^ mix(&std::fs::read(p).map_err(why(p))?).rotate_left(7))).collect::<Res<Vec<u64>>>()?; let h = mix(&l.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()); let s = format!("{:08X}", (h ^ h >> 32) as u32); Ok(format!("{}-{}", &s[..4], &s[4..]))
}
/// Packs a finished build as a .zip. Answers with the sign of this version.
pub fn pack(d: &Dist, built: &Path, to: &Path, p: &Progress) -> Res<String> {
    let l = parts(built); if !l.iter().any(|x| x.0 == "mod.xml") { return Err("Build it first.".into()); } *p.what.lock().unwrap() = "Checking".into(); let sign = sign(&l)?; *p.what.lock().unwrap() = "Packing".into(); p.all.store(l.len(), Relaxed); p.done.store(0, Relaxed);
    let name = dist::folder(&d.name); let option = d.name.replace(['&', '<', '>', '"'], " "); let quote = |s: &str| s.replace('\'', "''");
    let read_me = format!("{}\r\n{}\r\nVersion {sign}\r\n\r\nWhat you need\r\n- Windows, and Dolphin (dolphin-emu.org)\r\n- your own copy of Mario Kart Wii, the {} one ({}), as a file\r\n\r\nHow to play\r\n1. Unpack the whole folder.\r\n2. Open START.bat. The first time it asks where your game and Dolphin are.\r\n\r\nPlaying together online\r\nEverybody needs the same version of this folder ({sign}), the same game file and the same version of Dolphin. Open START.bat once, close the game, then add this folder in Dolphin (Config, Paths): the mod shows up in its list of games, and can be picked when hosting with Tools, Start NetPlay.\r\n\r\nChanging it\r\nMario Kart Wii Studio opens this folder or its .zip: drop it on the window.\r\n", d.name, if d.about.is_empty() { "A mod for Mario Kart Wii.".to_owned() } else { d.about.clone() }, crate::play::REGIONS[crate::play::region()].1, crate::play::disc());
    let extra = [("START.bat", "@echo off\r\npowershell -NoProfile -ExecutionPolicy Bypass -File \"%~dp0mod\\start.ps1\"\r\nif errorlevel 1 pause\r\n".as_bytes().to_vec()), ("READ ME.txt", [b"\xEF\xBB\xBF", read_me.as_bytes()].concat()), ("mod/start.ps1", [b"\xEF\xBB\xBF", START.replace("%NAME%", &quote(&d.name)).replace("%OPTION%", &quote(&option)).replace('\n', "\r\n").as_bytes()].concat())];
    let half = to.with_extension("zip.part"); let r = (|| -> Res<()> {
        let mut z = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&half).map_err(why(&half))?)); let o = |packed: bool| zip::write::SimpleFileOptions::default().large_file(false).compression_method(if packed { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated }); let bad = |e: zip::result::ZipError| format!("Couldn't write the package: {e}");
        for (n, b) in &extra { z.start_file(format!("{name}/{n}"), o(false)).map_err(bad)?; z.write_all(b).map_err(why(&half))?; }
        for (n, f) in &l { z.start_file(format!("{name}/mod/{n}"), o([".szs", ".thp", ".brstm"].iter().any(|e| n.ends_with(e)))).map_err(bad)?; z.write_all(&std::fs::read(f).map_err(why(f))?).map_err(why(&half))?; p.done.fetch_add(1, Relaxed); }
        z.finish().map_err(bad)?.flush().map_err(why(&half))?; std::fs::rename(&half, to).map_err(why(to))
    })(); if r.is_err() { _ = std::fs::remove_file(&half); } r.map(|()| sign)
}
// ---- the memory card of a real Wii
/// A drive that can be taken out: its letter, its name, whether a Wii can read it, and the free room in bytes.
#[derive(Clone, Debug)]
pub struct Card { pub at: PathBuf, pub name: String, pub fits: bool, pub free: u64 }
pub fn cards() -> Vec<Card> {
    use windows::{Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW}, core::HSTRING}; let on = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| on >> i & 1 > 0).filter_map(|i| { let at = format!("{}:\\", (b'A' + i) as char); let h = HSTRING::from(at.as_str()); if unsafe { GetDriveTypeW(&h) } != 2 { return None; } let (mut n, mut f, mut free) = ([0u16; 64], [0u16; 32], 0u64); unsafe { GetVolumeInformationW(&h, Some(&mut n), None, None, None, Some(&mut f)) }.ok()?; _ = unsafe { GetDiskFreeSpaceExW(&h, Some(&mut free), None, None) }; let text = |b: &[u16]| String::from_utf16_lossy(b).trim_end_matches('\0').to_owned(); Some(Card { at: at.into(), name: text(&n), fits: text(&f).starts_with("FAT"), free }) }).collect()
}
/// What the studio put on a card: every file with its size and the time of the one it was copied from.
type Stamps = BTreeMap<String, (u64, u64)>;
pub struct OnCard { pub copied: usize, pub same: usize, pub gone: usize, pub bytes: u64, pub riivolution: bool }
/// Puts a finished build on a memory card, for Riivolution on a Wii. A second time only what changed is copied.
pub fn to_card(d: &Dist, built: &Path, card: &Path, p: &Progress) -> Res<OnCard> {
    if !card.is_dir() { return Err(format!("{} isn't there.", card.display())); } let name = dist::folder(&d.name); let (home, list) = (card.join(&name), "made by the studio.json"); let was: Stamps = std::fs::read(home.join(list)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if home.is_dir() && was.is_empty() && std::fs::read_dir(&home).is_ok_and(|mut l| l.next().is_some()) { return Err(format!("There's already a folder {name} on the card that the studio didn't make. Move it away, or give the distribution another name.")); }
    *p.what.lock().unwrap() = "Copying to the card".into(); let xml = std::fs::read_to_string(built.join("mod.xml")).map_err(|_| "Build it first.")?; let (mut xml, code) = card_list(&xml, &name)?;
    // Riivolution may stumble over folders that aren't there
    for d in ["t", "p", "m"] { if !built.join(d).is_dir() { xml = xml.replace(&format!("<folder disc=\"/studio/{d}\" external=\"{d}\" create=\"true\"/>"), ""); } }
    let stamp = |f: &Path| f.metadata().map(|m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs()))).map_err(why(f)); let l: Vec<_> = parts(built).into_iter().filter(|x| x.0 != "mod.xml").map(|(n, f)| Ok((stamp(&f)?, n, f))).collect::<Res<_>>()?;
    let new: Vec<_> = l.iter().filter(|(s, n, _)| was.get(n) != Some(s) || home.join(n).metadata().map_or(0, |m| m.len()) != s.0).collect(); let bytes: u64 = new.iter().map(|x| x.0.0).sum(); if let Some(c) = cards().iter().find(|c| card.starts_with(&c.at)) { if c.free < bytes + (8 << 20) { return Err(format!("The card has {} MB left; {} MB are needed.", c.free >> 20, (bytes >> 20) + 8)); } }
    p.all.store(new.len(), Relaxed); p.done.store(0, Relaxed); std::fs::create_dir_all(card.join("riivolution")).map_err(why(card))?; std::fs::create_dir_all(&home).map_err(why(&home))?; let note = |s: &Stamps| crate::vfs::write_safely(&home.join(list), &serde_json::to_vec(s).unwrap_or_default());
    // the list is written before anything else, so a card pulled out halfway is still known as the studio's
    let mut now: Stamps = was.iter().filter(|(n, s)| l.iter().any(|x| x.1 == **n && x.0 == **s)).map(|(n, s)| (n.clone(), *s)).collect(); now.insert("loader.bin".into(), (0, 0)); note(&now)?;
    for (s, n, f) in &new { let to = home.join(n); std::fs::create_dir_all(to.parent().unwrap()).map_err(why(&to))?; std::fs::copy(f, &to).map_err(why(&to))?; now.insert(n.clone(), *s); if p.done.fetch_add(1, Relaxed) % 50 == 49 { note(&now)?; } }
    let old: Vec<&String> = was.keys().filter(|n| *n != "loader.bin" && !n.contains("..") && !l.iter().any(|x| x.1 == **n)).collect(); for n in &old { _ = std::fs::remove_file(home.join(n)); }
    crate::vfs::write_safely(&home.join("loader.bin"), &code)?; crate::vfs::write_safely(&card.join("riivolution").join(format!("{name}.xml")), xml.as_bytes())?; note(&now)?;
    Ok(OnCard { copied: new.len(), same: l.len() - new.len(), gone: old.len(), bytes, riivolution: ["apps/riivolution/boot.dol", "apps/riivolution/boot.elf"].iter().any(|f| card.join(f).is_file()) })
}
/// The list for Riivolution on a Wii: files come from a folder of the mod's own, and the long code from a file.
fn card_list(xml: &str, name: &str) -> Res<(String, Vec<u8>)> {
    let bad = || "The build's list is damaged. Build it again.".to_owned(); let (a, b) = xml.split_once("value=\"").ok_or_else(bad)?; let (hex, b) = b.split_once('"').ok_or_else(bad)?; let code = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|_| bad())).collect::<Res<Vec<u8>>>()?; if code.len() < 64 { return Err(bad()); }
    let c = crate::play::REGIONS[crate::play::region()].0; Ok((format!("{a}valuefile=\"loader.bin\"{b}").replacen("<wiidisc version=\"1\">", &format!("<wiidisc version=\"1\" root=\"/{}\">", name.replace('&', "&amp;")), 1).replacen("<id game=\"RMC\"/>", &format!("<id game=\"RMC\"><region type=\"{c}\"/></id>"), 1), code))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn tags_of_lists_are_read() { assert_eq!(value("file disc=\"/a&amp;b.szs\" external='x/y'", "disc").as_deref(), Some("/a&b.szs")); assert_eq!(value("file disc=\"/a\" external='x/y'", "external").as_deref(), Some("x/y")); assert_eq!(value("file", "disc"), None); }
    #[test] fn a_card_gets_only_what_changed() {
        let d = std::env::temp_dir().join(format!("mkw-card-{}", std::process::id())); let (b, c) = (d.join("built"), d.join("card")); std::fs::create_dir_all(b.join("t")).unwrap(); std::fs::create_dir_all(&c).unwrap(); let put = |n: &str, x: &[u8]| std::fs::write(b.join(n), x).unwrap();
        put("mod.xml", format!("<wiidisc version=\"1\"><id game=\"RMC\"/><patch id=\"studio\"><folder disc=\"/studio/t\" external=\"t\" create=\"true\"/><memory offset=\"0x80002A00\" value=\"{}\"/><memory offset=\"0x80007B20\" value=\"4800001C\" original=\"4181001C\"/></patch></wiidisc>", "0A".repeat(80)).as_bytes()); put("t/0001.szs", b"one"); put("t/0002.szs", b"two"); put("StaticR.rel", b"rel"); put("engine.bin", b"e"); put("pack.bin", b"p");
        let x = Dist { name: "My Cups".into(), ..Default::default() }; let r = to_card(&x, &b, &c, &Default::default()).unwrap(); assert_eq!((r.same, r.gone, r.riivolution), (0, 0, false)); assert!(r.copied >= 2); let l = std::fs::read_to_string(c.join("riivolution/My Cups.xml")).unwrap(); assert!(l.contains("root=\"/My Cups\"") && l.contains("valuefile=\"loader.bin\"") && l.contains("value=\"4800001C\"") && l.contains("<region type=")); assert_eq!(std::fs::read(c.join("My Cups/loader.bin")).unwrap(), [10; 80]); assert_eq!(std::fs::read(c.join("My Cups/t/0001.szs")).unwrap(), b"one");
        put("t/0001.szs", b"other"); std::fs::remove_file(b.join("t/0002.szs")).unwrap(); let r = to_card(&x, &b, &c, &Default::default()).unwrap(); assert_eq!((r.copied, r.gone), (1, 1)); assert!(!c.join("My Cups/t/0002.szs").exists()); assert_eq!(std::fs::read(c.join("My Cups/t/0001.szs")).unwrap(), b"other"); assert_eq!(to_card(&x, &b, &c, &Default::default()).unwrap().copied, 0);
        std::fs::create_dir_all(c.join("Other")).unwrap(); std::fs::write(c.join("Other/a"), b"").unwrap(); assert!(to_card(&Dist { name: "Other".into(), ..Default::default() }, &b, &c, &Default::default()).is_err()); std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn names_survive_the_list_of_tracks() { let d = Dist { name: "T".into(), cups: vec![Cup { name: "Кубок One".into(), tracks: vec![Entry { name: "Midnight Zoo & Möwe".into(), by: "Someone, Ünal".into(), tags: vec!["Fun".into(), "New".into()], slot: 3, laps: 5, ..Default::default() }] }], ..Default::default() };
        let b = dist::pack_for_test(&d); let (l, c, _) = table(&b, None).unwrap(); assert_eq!((l[0].name.as_str(), l[0].by.as_str(), l[0].tags.as_str(), l[0].slot, l[0].laps), ("Midnight Zoo & Möwe", "Someone, Ünal", "Fun, New", 3, 5)); assert_eq!(c, vec![("Кубок One".to_owned(), vec![0u16])]); }
}
