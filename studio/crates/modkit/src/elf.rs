//! Just enough of the ELF and DWARF formats: the bytes to load, the names of functions and the lines of code.

fn u16be(b: &[u8], at: usize) -> u32 { b.get(at..at + 2).map_or(0, |x| u16::from_be_bytes([x[0], x[1]]) as u32) }
pub(crate) fn u32be(b: &[u8], at: usize) -> u32 { b.get(at..at + 4).map_or(0, |x| u32::from_be_bytes([x[0], x[1], x[2], x[3]])) }
fn text(b: &[u8], at: usize) -> String { b.get(at..).map_or_else(String::new, |x| String::from_utf8_lossy(x.split(|c| *c == 0).next().unwrap_or(&[])).into_owned()) }

#[derive(Debug)]
pub struct Section { pub name: String, pub kind: u32, pub flags: u32, pub address: u32, offset: usize, size: usize, link: usize }
pub struct Elf<'a> { bytes: &'a [u8], pub sections: Vec<Section> }
pub struct Symbol { pub name: String, pub address: u32, pub size: u32 }
pub struct Line { pub address: u32, pub file: String, pub line: u32 }

impl<'a> Elf<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, String> {
        if bytes.get(..6) != Some(&[0x7F, b'E', b'L', b'F', 1, 2]) { return Err("not a big-endian 32-bit program".into()); }
        let (table, size, count, names) = (u32be(bytes, 32) as usize, u16be(bytes, 46) as usize, u16be(bytes, 48) as usize, u16be(bytes, 50) as usize);
        let header = |i: usize| table + i * size;
        let name_table = u32be(bytes, header(names) + 16) as usize;
        let sections = (0..count).map(|i| {
            let h = header(i);
            Section { name: text(bytes, name_table + u32be(bytes, h) as usize), kind: u32be(bytes, h + 4), flags: u32be(bytes, h + 8), address: u32be(bytes, h + 12), offset: u32be(bytes, h + 16) as usize, size: u32be(bytes, h + 20) as usize, link: u32be(bytes, h + 24) as usize }
        }).collect();
        Ok(Elf { bytes, sections })
    }
    fn data(&self, s: &Section) -> &'a [u8] { self.bytes.get(s.offset..s.offset + s.size).unwrap_or(&[]) }
    fn section(&self, name: &str) -> &'a [u8] { self.sections.iter().find(|s| s.name == name).map_or(&[], |s| self.data(s)) }
    /// Where the code lies: address and bytes.
    pub fn code(&self) -> Option<(u32, &'a [u8])> { self.sections.iter().find(|s| s.name == ".text").map(|s| (s.address, self.data(s))) }
    /// The bytes of the program as they lie in memory from `base` on, with its empty variables as zeros.
    pub fn flat(&self, base: u32) -> Result<Vec<u8>, String> {
        let mut out = vec![];
        for s in self.sections.iter().filter(|s| s.flags & 2 != 0 && s.size > 0) {
            let at = s.address.checked_sub(base).ok_or_else(|| format!("{} lies before the program", s.name))? as usize;
            if at + s.size > 1 << 24 { return Err(format!("{} is out of bounds", s.name)); }
            if out.len() < at + s.size { out.resize(at + s.size, 0); }
            // kind 8 takes no room in the file
            if s.kind != 8 { out[at..at + s.size].copy_from_slice(self.data(s)); }
        }
        Ok(out)
    }
    pub fn symbols(&self) -> Vec<Symbol> {
        let mut out = vec![];
        for s in self.sections.iter().filter(|s| s.kind == 2) {
            let (table, names) = (self.data(s), self.sections.get(s.link).map_or(&[][..], |n| self.data(n)));
            for e in table.chunks_exact(16) {
                // functions and objects
                if !matches!(e[12] & 15, 1 | 2) { continue; }
                out.push(Symbol { name: demangle(&text(names, u32be(e, 0) as usize)), address: u32be(e, 4), size: u32be(e, 8) });
            }
        }
        out.sort_by_key(|s| s.address);
        out
    }
    /// Like [`Elf::symbols`], with the plain labels of assembly too.
    pub fn symbols_and_labels(&self) -> Vec<Symbol> {
        let mut out = vec![];
        for s in self.sections.iter().filter(|s| s.kind == 2) {
            let (table, names) = (self.data(s), self.sections.get(s.link).map_or(&[][..], |n| self.data(n)));
            for e in table.chunks_exact(16) {
                let name = text(names, u32be(e, 0) as usize);
                if !name.is_empty() { out.push(Symbol { name, address: u32be(e, 4), size: u32be(e, 8) }); }
            }
        }
        out
    }
    /// The table from code to source lines, ordered by address.
    pub fn lines(&self) -> Vec<Line> {
        let (mut all, mut units) = (vec![], self.section(".debug_line"));
        let (strings, line_strings) = (self.section(".debug_str"), self.section(".debug_line_str"));
        while units.len() > 4 {
            let length = u32be(units, 0) as usize;
            let Some(unit) = units.get(4..4 + length) else { break };
            line_program(unit, strings, line_strings, &mut all);
            units = &units[4 + length..];
        }
        all.sort_by_key(|l| l.address);
        all
    }
}

struct Reader<'a> { b: &'a [u8], at: usize }
impl Reader<'_> {
    fn byte(&mut self) -> u8 { let v = self.b.get(self.at).copied().unwrap_or(0); self.at += 1; v }
    fn half(&mut self) -> u32 { (self.byte() as u32) << 8 | self.byte() as u32 }
    fn word(&mut self) -> u32 { self.half() << 16 | self.half() }
    fn uleb(&mut self) -> u64 { let (mut v, mut s) = (0, 0); loop { let b = self.byte(); if s < 64 { v |= ((b & 127) as u64) << s; } s += 7; if b < 128 { return v; } } }
    fn sleb(&mut self) -> i64 { let (mut v, mut s) = (0i64, 0); loop { let b = self.byte(); if s < 64 { v |= ((b & 127) as i64) << s; } s += 7; if b < 128 { if s < 64 && b & 64 != 0 { v |= -1 << s; } return v; } } }
    fn string(&mut self) -> String { let s = text(self.b, self.at); self.at += self.b.get(self.at..).and_then(|x| x.iter().position(|c| *c == 0)).map_or(0, |n| n + 1); s }
    fn done(&self) -> bool { self.at >= self.b.len() }
}
/// One compiled file's line table, DWARF version 2 to 5.
fn line_program(unit: &[u8], strings: &[u8], line_strings: &[u8], out: &mut Vec<Line>) {
    let mut r = Reader { b: unit, at: 0 };
    let version = r.half();
    if !(2..=5).contains(&version) { return; }
    if version == 5 { r.half(); }
    let header = r.word() as usize;
    let start = r.at + header;
    let min = r.byte() as u32;
    if version >= 4 { r.byte(); }
    r.byte();
    let (base, range, first) = (r.byte() as i8 as i64, r.byte() as u32, r.byte());
    if range == 0 || first == 0 { return; }
    let arguments: Vec<u8> = (1..first).map(|_| r.byte()).collect();
    let mut folders = vec![];
    let mut files: Vec<(String, usize)> = vec![];
    if version == 5 {
        for folder_table in [true, false] {
            let format: Vec<(u64, u64)> = (0..r.byte()).map(|_| (r.uleb(), r.uleb())).collect();
            for _ in 0..r.uleb().min(10_000) {
                let (mut path, mut folder) = (String::new(), 0);
                for (what, form) in &format {
                    let mut value = 0;
                    let mut s = None;
                    match form {
                        0x08 => s = Some(r.string()),
                        0x0E => s = Some(text(strings, r.word() as usize)),
                        0x1F => s = Some(text(line_strings, r.word() as usize)),
                        0x0B => value = r.byte() as u64,
                        0x05 => value = r.half() as u64,
                        0x06 => value = r.word() as u64,
                        0x0F => value = r.uleb(),
                        0x1E => r.at += 16,
                        _ => return,
                    }
                    match what { 1 => path = s.unwrap_or_default(), 2 => folder = value as usize, _ => {} }
                }
                if folder_table { folders.push(path); } else { files.push((path, folder)); }
            }
        }
    } else {
        folders.push(String::new());
        loop { let f = r.string(); if f.is_empty() { break; } folders.push(f); }
        files.push((String::new(), 0));
        loop { let f = r.string(); if f.is_empty() { break; } let folder = r.uleb() as usize; r.uleb(); r.uleb(); files.push((f, folder)); }
    }
    let path = |i: usize| files.get(i).map_or_else(String::new, |(f, d)| match folders.get(*d) {
        Some(d) if !d.is_empty() && !f.starts_with('/') && f.get(1..2) != Some(":") => format!("{d}/{f}"),
        _ => f.clone(),
    });
    r.at = start;
    let (mut address, mut file, mut line, mut dead) = (0u32, 1usize, 1i64, false);
    let mut row = |address: u32, file: usize, line: i64, dead: bool| if !dead { out.push(Line { address, file: path(file), line: line.max(0) as u32 }) };
    while !r.done() {
        let op = r.byte();
        if op >= first {
            let adjusted = (op - first) as u32;
            address = address.wrapping_add(adjusted / range * min);
            line += base + (adjusted % range) as i64;
            row(address, file, line, dead);
        } else if op == 0 {
            let n = r.uleb() as usize;
            let end = r.at + n;
            match r.byte() {
                1 => { row(address, file, 0, dead); (address, file, line, dead) = (0, 1, 1, false); }
                // code that was left out of the program has no real address
                2 => { address = r.word(); dead = address < 0x1000; }
                _ => {}
            }
            r.at = end;
        } else {
            match op {
                1 => row(address, file, line, dead),
                2 => address = address.wrapping_add(r.uleb() as u32 * min),
                3 => line += r.sleb(),
                4 => file = r.uleb() as usize,
                8 => address = address.wrapping_add((255 - first) as u32 / range * min),
                9 => address = address.wrapping_add(r.half()),
                _ => for _ in 0..arguments.get(op as usize - 1).copied().unwrap_or(0) { r.uleb(); },
            }
        }
    }
}
/// The readable parts of a Rust symbol: the path of names, without the codes between them.
pub fn demangle(s: &str) -> String {
    let Some(rest) = s.strip_prefix("_R") else { return s.to_owned() };
    let b = rest.as_bytes();
    let (mut i, mut names) = (0, vec![]);
    while i < b.len() {
        if b[i] == b'C' && b.get(i + 1) == Some(&b's') {
            // a crate with its hash: skip the hash
            i += 2;
            while i < b.len() && b[i] != b'_' { i += 1; }
            i += 1;
        } else if matches!(b[i], b's' | b'B') {
            i += 1;
            while i < b.len() && b[i] != b'_' { i += 1; }
            i += 1;
        } else if b[i].is_ascii_digit() {
            let mut n = 0;
            while i < b.len() && b[i].is_ascii_digit() { n = n * 10 + (b[i] - b'0') as usize; i += 1; }
            if i < b.len() && b[i] == b'_' { i += 1; }
            let Some(name) = rest.get(i..i + n) else { break };
            names.push(name);
            i += n;
        } else {
            i += 1;
        }
    }
    names.retain(|n| !n.is_empty());
    if names.is_empty() { s.to_owned() } else { names.join("::") }
}
