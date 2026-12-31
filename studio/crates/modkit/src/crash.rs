//! Turning a crash record into words.
use crate::build::Built;
use crate::elf::{Elf, Line, Symbol, u32be};

pub(crate) const SIZE: usize = 728;

/// A place in code.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Frame {
    pub address: u32,
    pub function: Option<String>,
    pub file: Option<String>,
    pub line: u32,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Crash {
    pub number: u32,
    /// "panic", "fault", "too slow", "stack overflow" or "game crash".
    pub kind: &'static str,
    /// The mod that was running; "mkw" outside any.
    pub mod_name: String,
    pub message: String,
    /// Where the panic was, or where the code was when it failed.
    pub file: Option<String>,
    pub line: u32,
    /// Innermost first.
    pub trace: Vec<Frame>,
    pub registers: Vec<u32>,
}
impl Crash {
    pub fn text(&self) -> String {
        let mut out = format!("{} in {}: {}\n", self.kind, self.mod_name, self.message);
        if let Some(f) = &self.file { out += &format!("  at {f}:{}\n", self.line); }
        for f in &self.trace {
            let unnamed = if f.address < 0x8180_0000 { "(the game)" } else { "(the mod loader)" };
            out += &format!("  {:08X} {}", f.address, f.function.as_deref().unwrap_or(unnamed));
            if let Some(file) = &f.file { out += &format!("  {file}:{}", f.line); }
            out.push('\n');
        }
        out
    }
}
struct Program { symbols: Vec<Symbol>, lines: Vec<Line>, start: u32, end: u32 }
impl Program {
    fn of(elf: &[u8]) -> Option<Program> {
        let e = Elf::parse(elf).ok()?;
        let (start, code) = e.code()?;
        Some(Program { symbols: e.symbols(), lines: e.lines(), start, end: start + code.len() as u32 })
    }
    /// The function at an address, and its line. Code that was inlined from the libraries counts as the line of
    /// the mod that used it, as far as the table tells.
    fn find(&self, at: u32, own: impl Fn(&str) -> bool) -> Option<Frame> {
        if !(self.start..self.end).contains(&at) { return None; }
        let function = self.symbols.iter().rev().find(|s| s.address <= at && at < s.address + s.size);
        let from = function.map_or(at, |s| s.address);
        let i = self.lines.partition_point(|l| l.address <= at);
        let near = || self.lines[..i].iter().rev().take_while(|l| l.address >= from).filter(|l| l.line > 0);
        let line = near().find(|l| own(&l.file.replace('\\', "/"))).or_else(|| near().next());
        Some(Frame { address: at, function: function.map(|s| s.name.clone()), file: line.map(|l| l.file.replace('\\', "/")), line: line.map_or(0, |l| l.line) })
    }
}
pub(crate) fn read(b: &[u8], built: &Built) -> Option<Crash> {
    if b.len() < SIZE || u32be(b, 0) != 0x4D4B_4352 { return None; }
    let text = |at: usize, n: usize| String::from_utf8_lossy(b[at..at + n].split(|c| *c == 0).next().unwrap_or(&[])).into_owned();
    let programs: Vec<Program> = [&built.image_elf, &built.loader_elf].into_iter().filter_map(|e| Program::of(e)).collect();
    let own = |f: &str| built.mods.iter().any(|m| f.strip_prefix(m.as_str()).is_some_and(|r| r.starts_with('/')));
    let find = |at: u32| {
        // inside a stack check, stand where the check was put
        let at = built.checks.iter().find(|c| (c.0..c.0 + 24).contains(&at)).map_or(at, |c| c.1);
        programs.iter().find_map(|p| p.find(at, own))
    };
    let mut trace = vec![];
    let pc = u32be(b, 20);
    if pc != 0 { trace.push(find(pc).unwrap_or(Frame { address: pc, function: None, file: None, line: 0 })); }
    for i in 0..32 {
        // a return address points after the call
        let at = u32be(b, 600 + 4 * i);
        let game = (0x8000_4000..0x8180_0000).contains(&at);
        match find(at.wrapping_sub(4)) {
            Some(f) => trace.push(Frame { address: at, ..f }),
            None if game => trace.push(Frame { address: at, function: None, file: None, line: 0 }),
            None => {}
        }
    }
    let kind = match u32be(b, 8) { 1 => "panic", 2 => "fault", 3 => "too slow", 4 => "stack overflow", _ => "game crash" };
    let mut file = Some(text(344, 128)).filter(|f| !f.is_empty()).map(|f| f.replace('\\', "/"));
    let mut line = u32be(b, 36);
    // without a panic's own place in a mod, the innermost line of one
    if !file.as_deref().is_some_and(own) && let Some(f) = trace.iter().find(|f| f.file.as_deref().is_some_and(own)) { (file, line) = (f.file.clone(), f.line); }
    Some(Crash { number: u32be(b, 4), kind, mod_name: if kind == "game crash" { "the game".into() } else { text(40, 48) }, message: text(88, 256), file, line, trace, registers: (0..32).map(|i| u32be(b, 472 + 4 * i)).collect() })
}
