//! Containers: Yaz0 (.szs), U8 (.arc), and Wiimm's WU8/WBZ. `Archive::parse` accepts any of them.

pub type Result<T> = std::result::Result<T, String>;

/// Files in a U8 archive, in stored order. Paths use `/` and have no leading `./`.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Archive {
    pub entries: Vec<Entry>,
    /// The archive's names start with a "." root folder (true for most game files).
    pub dot_root: bool,
    /// What the unused bytes of the header hold; kept so an unedited archive writes back the same.
    pub filler: u8,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Entry {
    pub path: String,
    /// `None` for a folder.
    pub data: Option<Vec<u8>>,
}

const MAX: usize = 256 << 20;
const U8: [u8; 4] = [0x55, 0xAA, 0x38, 0x2D];

/// The game's own object files by lower-case path. WU8 archives are stored as a difference from these.
pub type Originals = std::collections::HashMap<String, Vec<u8>>;
static ORIGINALS: std::sync::Mutex<(Vec<std::path::PathBuf>, Option<std::sync::Arc<Originals>>)> = std::sync::Mutex::new((vec![], None));
/// Says where the game's course files are. They're only read once a track needs them.
pub fn set_originals(folders: Vec<std::path::PathBuf>) { *ORIGINALS.lock().unwrap() = (folders, None); }
fn originals() -> std::sync::Arc<Originals> {
    let mut o = ORIGINALS.lock().unwrap();
    if o.1.is_none() { o.1 = Some(std::sync::Arc::new(find_originals(&o.0))); }
    o.1.clone().unwrap()
}
/// Files every track makes for itself, so never stored as a difference.
fn own(path: &str) -> bool {
    let n = path.rsplit('/').next().unwrap_or(path);
    const SHARED: [&str; 8] = ["posteffect.blobj", "posteffect.bltex", "posteffect.bti", "posteffect2.bblm", "posteffect2.blight", "posteffect2.blmap", "posteffect2.blobj", "posteffect3.bblm"];
    path.starts_with("posteffect/") && !SHARED.contains(&n) || ["course", "map_model", "vrcorn"].iter().any(|x| n.starts_with(x))
}
/// Collects the originals from folders of the game's course files; the first folder and name to have a file wins.
pub fn find_originals(folders: &[std::path::PathBuf]) -> Originals {
    let mut out = Originals::new();
    for d in folders {
        let mut fs: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "szs")).collect();
        fs.sort();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let got = std::sync::Mutex::new(vec![]);
        std::thread::scope(|s| for _ in 0..6 { s.spawn(|| loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some(f) = fs.get(i) else { return };
            if let Some(a) = std::fs::read(f).ok().and_then(|b| Archive::parse(&b).ok()) { got.lock().unwrap().push((i, a)); }
        }); });
        let mut got = got.into_inner().unwrap();
        got.sort_by_key(|x| x.0);
        for e in got.into_iter().flat_map(|x| x.1.entries) {
            let k = e.path.to_lowercase();
            if let Some(d) = e.data && !own(&k) { out.entry(k).or_insert(d); }
        }
    }
    out
}
/// Undoes any compression a track can come in: Yaz0, bzip2 (WBZ) or LZMA (WLZ).
pub fn unpack(b: &[u8]) -> Result<std::borrow::Cow<'_, [u8]>> {
    use std::io::Read;
    // some large mods put LZMA into a file that calls itself Yaz0, with the packed size behind the real one
    let odd = b.starts_with(b"Yaz0") && b.len() > 32 && b[8..12] != [0; 4] && b[16] == 0x5D && be32(b, 8)? as usize <= b.len();
    if b.starts_with(b"Yaz0") && !odd { return Ok(yaz0_unpack(b)?.into()); }
    if !odd && !b.starts_with(b"WBZa") && !b.starts_with(b"WLZa") { return Ok(b.into()); }
    let size = be32(b, if odd { 4 } else { 12 })? as usize;
    if size > MAX { return Err("This file claims to unpack to an unreasonable size.".into()); }
    let mut out = Vec::with_capacity(size);
    let bad = |e: std::io::Error| format!("The compressed file is damaged: {e}");
    if b[1] == b'B' { bzip2::read::BzDecoder::new(&b[16..]).take(size as u64).read_to_end(&mut out).map_err(bad)?; }
    else { lzma_rust2::LzmaReader::new_mem_limit(&b[16..], u32::MAX, None).map_err(bad)?.take(size as u64).read_to_end(&mut out).map_err(bad)?; }
    if out.len() != size { return Err("The compressed file is cut short.".into()); }
    Ok(out.into())
}
/// Turns a WU8 archive back into a normal one.
///
/// The file list is XORed with one byte made from the length. The game's own object files are XORed with that byte and
/// their original; everything else with a second byte, which the known first letter of course.kmp gives away.
fn from_wu8(b: &mut [u8]) -> Result<()> {
    let key = (b.len() as u32).to_be_bytes().iter().fold(0, |a, x| a ^ x);
    let (root, meta) = (be32(b, 4)? as usize, be32(b, 8)? as usize);
    b.get_mut(root..root.saturating_add(meta)).ok_or("The archive's file list is damaged.")?.iter_mut().for_each(|x| *x ^= key);
    b[..4].copy_from_slice(&U8);
    let names = Some(originals()).filter(|o| !o.is_empty()).ok_or("This track is stored as changes to the game's own files, so the studio needs your game folder to open it.")?;
    let list = nodes(b)?.0;
    let files: Vec<_> = list.into_iter().filter_map(|(p, at)| at.map(|(o, n)| (p.to_lowercase(), o, n))).collect();
    let &(_, k, n) = files.iter().find(|f| f.0 == "course.kmp").ok_or("This packed track has no course.kmp.")?;
    if n < 4 { return Err("The track's course.kmp is empty.".into()); }
    let rest = b[k] ^ b'R';
    if b[k + 1..k + 4].iter().zip(b"KMD").any(|(a, c)| a ^ rest != *c) { return Err("This packed track can't be decoded.".into()); }
    for (p, o, n) in files {
        let d = &mut b[o..o + n];
        match names.get(&p).filter(|x| !x.is_empty() && !own(&p)) {
            Some(x) => d.iter_mut().zip(x.iter().cycle()).for_each(|(a, c)| *a ^= key ^ c),
            None => d.iter_mut().for_each(|a| *a ^= rest),
        }
        // without its original, an object file comes out scrambled
        let want: Option<&[u8]> = match p.rsplit('.').next() { Some("brres") => Some(b"bres"), Some("breff") => Some(b"REFF"), Some("breft") => Some(b"REFT"), Some("brasd") => Some(b"RASD"), _ => None };
        if !own(&p) && !names.contains_key(&p) && want.is_some_and(|w| n >= 4 && !d.starts_with(w)) { return Err(format!("{p} needs the game's original file, and your game copy doesn't have it.")); }
    }
    Ok(())
}
type Node = (String, Option<(usize, usize)>);
/// Every path with where its data is, and whether names start at a "." folder.
fn nodes(b: &[u8]) -> Result<(Vec<Node>, bool)> {
    let root = be32(b, 4)? as usize;
    let count = be32(b, root.saturating_add(8))? as usize;
    if count == 0 || count > b.len() / 12 { return Err("The archive's file list is damaged.".into()); }
    let names = root + count * 12;
    let (mut out, mut dot) = (vec![], false);
    let mut open: Vec<(usize, String)> = vec![(count, String::new())];
    for i in 1..count {
        while open.len() > 1 && open.last().is_some_and(|d| i >= d.0) { open.pop(); }
        let w = be32(b, root + i * 12)?;
        let (off, size) = (be32(b, root + i * 12 + 4)? as usize, be32(b, root + i * 12 + 8)? as usize);
        let s = b.get(names + (w & 0xFF_FFFF) as usize..).ok_or("The archive's names are damaged.")?;
        let name = String::from_utf8_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(0)]).into_owned();
        let base = &open.last().unwrap().1;
        let path = if base.is_empty() { name.clone() } else { format!("{base}/{name}") };
        if w >> 24 == 1 {
            if i == 1 && name == "." { dot = true; open.push((size, String::new())); continue; }
            out.push((path.clone(), None));
            open.push((size, path));
        } else {
            if off.checked_add(size).is_none_or(|e| e > b.len()) { return Err(format!("{path} is cut short.")); }
            out.push((path, Some((off, size))));
        }
    }
    Ok((out, dot))
}

pub fn yaz0_unpack(src: &[u8]) -> Result<Vec<u8>> {
    if src.get(..4) != Some(b"Yaz0") { return Err("This file isn't Yaz0 compressed.".into()); }
    let size = be32(src, 4)? as usize;
    if size > MAX { return Err("This file claims to unpack to an unreasonable size.".into()); }
    let short = || "The compressed file is cut short.".to_string();
    let mut out = Vec::with_capacity(size);
    let mut p = 16;
    while out.len() < size {
        let bits = *src.get(p).ok_or_else(short)?;
        p += 1;
        for b in (0..8).rev() {
            if out.len() >= size { break; }
            if bits >> b & 1 == 1 {
                out.push(*src.get(p).ok_or_else(short)?);
                p += 1;
            } else {
                let (a, c) = (*src.get(p).ok_or_else(short)? as usize, *src.get(p + 1).ok_or_else(short)? as usize);
                p += 2;
                let back = ((a & 15) << 8 | c) + 1;
                let n = if a >> 4 == 0 { p += 1; *src.get(p - 1).ok_or_else(short)? as usize + 18 } else { (a >> 4) + 2 };
                if back > out.len() { return Err("The compressed file is damaged.".into()); }
                for _ in 0..n.min(size - out.len()) { out.push(out[out.len() - back]); }
            }
        }
    }
    Ok(out)
}

/// Hash-chain matcher with one step of lazy matching. `effort` is how many candidates to try (32 quick, 512 small).
pub fn yaz0_pack(src: &[u8], effort: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len() / 2 + 32);
    out.extend_from_slice(b"Yaz0");
    out.extend_from_slice(&(src.len() as u32).to_be_bytes());
    out.extend_from_slice(&[0; 8]);
    let mut head = vec![u32::MAX; 1 << 15];
    let mut prev = vec![u32::MAX; src.len()];
    let hash = |i: usize| (src[i] as usize).wrapping_mul(0x9E5F) ^ (src[i + 1] as usize) << 7 ^ (src[i + 2] as usize) << 3;
    let find = |i: usize, head: &[u32], prev: &[u32]| {
        let (mut best, mut at) = (0, 0);
        if i + 3 > src.len() { return (0, 0); }
        let max = (src.len() - i).min(273);
        let mut c = head[hash(i) & 0x7fff];
        for _ in 0..effort {
            if c == u32::MAX || i - c as usize > 4096 { break; }
            let j = c as usize;
            if best == 0 || src[j + best] == src[i + best] {
                let n = (0..max).take_while(|&k| src[j + k] == src[i + k]).count();
                if n > best { (best, at) = (n, i - j); if n == max { break; } }
            }
            c = prev[j];
        }
        if best < 3 { (0, 0) } else { (best, at) }
    };
    let (mut i, mut flag, mut bit) = (0, 0, 0u8);
    let mut held: Option<(usize, usize)> = None;
    while i < src.len() {
        if bit == 0 { flag = out.len(); out.push(0); bit = 0x80; }
        let put = |i: usize, head: &mut [u32], prev: &mut [u32]| if i + 3 <= src.len() { let h = hash(i) & 0x7fff; prev[i] = head[h]; head[h] = i as u32; };
        let (n, back) = held.take().unwrap_or_else(|| find(i, &head, &prev));
        put(i, &mut head, &mut prev);
        let mut literal = n == 0;
        if n > 0 && n < 273 {
            let next = find(i + 1, &head, &prev);
            if next.0 > n + 1 { literal = true; }
            if literal { held = Some(next); }
        }
        if literal { out[flag] |= bit; out.push(src[i]); i += 1; }
        else {
            let d = back - 1;
            if n < 18 { out.push(((n - 2) << 4 | d >> 8) as u8); out.push(d as u8); }
            else { out.push((d >> 8) as u8); out.push(d as u8); out.push((n - 18) as u8); }
            for k in i + 1..i + n { put(k, &mut head, &mut prev); }
            i += n;
        }
        bit >>= 1;
    }
    out
}

pub fn be32(b: &[u8], at: usize) -> Result<u32> {
    b.get(at..at + 4).map(|x| u32::from_be_bytes(x.try_into().unwrap())).ok_or_else(|| "The file ends too early.".to_string())
}

impl Archive {
    /// Accepts any track archive, packed or not.
    pub fn parse(file: &[u8]) -> Result<Self> {
        let mut b = unpack(file)?;
        if b.starts_with(b"WU8a") { from_wu8(b.to_mut())?; }
        if !b.starts_with(&U8) { return Err("This isn't a game archive.".into()); }
        let (list, dot_root) = nodes(&b)?;
        Ok(Archive { filler: b.get(16).copied().unwrap_or(0), dot_root, entries: list.into_iter().map(|(path, at)| Entry { path, data: at.map(|(o, n)| b[o..o + n].to_vec()) }).collect() })
    }
    pub fn get(&self, path: &str) -> Option<&[u8]> {
        self.entries.iter().find(|e| e.path.eq_ignore_ascii_case(path)).and_then(|e| e.data.as_deref())
    }
    /// Replaces a file, or adds it (making its folders) if it isn't there.
    pub fn set(&mut self, path: &str, data: Vec<u8>) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.path.eq_ignore_ascii_case(path)) { e.data = Some(data); return; }
        let mut at = self.entries.len();
        let parts: Vec<&str> = path.split('/').collect();
        for n in 1..parts.len() {
            let dir = parts[..n].join("/");
            let inside = format!("{dir}/");
            match self.entries.iter().position(|e| e.data.is_none() && e.path == dir) {
                Some(p) => at = p + 1 + self.entries[p + 1..].iter().take_while(|e| e.path.starts_with(&inside)).count(),
                None => { self.entries.insert(at, Entry { path: dir, data: None }); at += 1; }
            }
        }
        self.entries.insert(at, Entry { path: path.into(), data: Some(data) });
    }
    pub fn remove(&mut self, path: &str) { self.entries.retain(|e| !(e.data.is_some() && e.path.eq_ignore_ascii_case(path))); }
    /// Uncompressed U8.
    pub fn write(&self) -> Vec<u8> {
        let shift = 1 + self.dot_root as usize;
        let count = self.entries.len() + shift;
        let mut names = vec![0u8];
        let mut nodes: Vec<[u32; 3]> = vec![[1 << 24, 0, count as u32]];
        if self.dot_root { nodes.push([1 << 24 | names.len() as u32, 0, count as u32]); names.extend_from_slice(b".\0"); }
        for (i, e) in self.entries.iter().enumerate() {
            let name = e.path.rsplit('/').next().unwrap_or("");
            let kind = if e.data.is_none() { 1 << 24 } else { 0 };
            let at = names.len() as u32;
            names.extend_from_slice(name.as_bytes());
            names.push(0);
            if e.data.is_none() {
                let inside = format!("{}/", e.path);
                let n = self.entries[i + 1..].iter().take_while(|x| x.path.starts_with(&inside)).count();
                let parent = e.path.rsplit_once('/').and_then(|(d, _)| self.entries[..i].iter().rposition(|x| x.data.is_none() && x.path == d)).map_or(shift - 1, |p| p + shift);
                nodes.push([kind | at, parent as u32, (i + shift + 1 + n) as u32]);
            } else { nodes.push([kind | at, 0, 0]); }
        }
        let meta = count * 12 + names.len();
        let start = (32 + meta).next_multiple_of(32);
        let mut body = Vec::new();
        for (i, e) in self.entries.iter().enumerate() {
            if let Some(d) = &e.data {
                body.resize(body.len().next_multiple_of(32), 0);
                nodes[i + shift][1] = (start + body.len()) as u32;
                nodes[i + shift][2] = d.len() as u32;
                body.extend_from_slice(d);
            }
        }
        let mut out = vec![0x55, 0xAA, 0x38, 0x2D];
        for v in [32, meta as u32, start as u32].into_iter().chain([u32::from_be_bytes([self.filler; 4]); 4]) { out.extend_from_slice(&v.to_be_bytes()); }
        for n in nodes { for v in n { out.extend_from_slice(&v.to_be_bytes()); } }
        out.extend_from_slice(&names);
        out.resize(start, 0);
        out.extend_from_slice(&body);
        out
    }
    pub fn write_szs(&self) -> Vec<u8> { yaz0_pack(&self.write(), 64) }
}
