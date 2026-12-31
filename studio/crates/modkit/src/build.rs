//! Compiles the boot code, the loader and the mods, and turns them into what the game takes.
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::{elf::{self, Elf}, project, tune::{self, Tune}, toolchain::{self, TARGET, Toolchain}};

/// Where in the console's memory the mods live. See `mkw::abi` for what's inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// A multiple of 0x10000 in the second memory. Everything from here to the end is taken from the game.
    pub base: u32,
}
/// Below the studio's own code in the game, which starts at 0x935D8000.
impl Default for Layout { fn default() -> Self { Layout { base: 0x9344_0000 } } }
pub const AREA_SIZE: u32 = 0x17_0000;
pub(crate) const IMAGE: u32 = 0xB_0000;
pub(crate) const IMAGE_SIZE: u32 = 0x6_0000;
pub(crate) const STAGE: u32 = 0x11_0000;
const CODE_SIZE: u32 = 0x1_0000;
const TRAP: u32 = 0x5_0000;
const TRAP_SIZE: u32 = 0x7F00;

/// One message of the compiler.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Message {
    /// "error", "warning" or "note".
    pub level: String,
    pub text: String,
    /// Relative to the folder of mods where it's inside it.
    pub file: Option<String>,
    pub line: u32,
    pub column: u32,
    /// As the compiler would print it.
    pub rendered: String,
}
#[derive(Debug, serde::Serialize)]
pub struct Failed { pub message: String, pub messages: Vec<Message> }
impl From<String> for Failed { fn from(message: String) -> Self { Failed { message, messages: vec![] } } }

/// A compiled set of mods.
pub struct Built {
    pub layout: Layout,
    /// The names of the mods, in the order their events are given.
    pub mods: Vec<String>,
    /// What is put into a running game to swap the code.
    pub image: Vec<u8>,
    pub image_elf: Vec<u8>,
    /// The file the game reads at its start, to be put at `/studio/mods.bin`: the loader and the same mods.
    pub file: Vec<u8>,
    pub loader_elf: Vec<u8>,
    boot_elf: Vec<u8>,
    pub warnings: Vec<Message>,
    /// The numbers that can be turned while the game runs.
    pub tunes: Vec<Tune>,
    /// Each stack check: where it was put, and the instruction it belongs to.
    pub(crate) checks: Vec<(u32, u32)>,
}
pub struct Builder {
    pub tools: Toolchain,
    /// The folder of mods.
    pub folder: PathBuf,
    /// Where compiled files go; `.modkit/target` in the folder of mods if not given.
    pub target: Option<PathBuf>,
    /// How many processors the compiler may use; all of them if not given.
    pub jobs: Option<u32>,
}
impl Builder {
    pub fn new(folder: &Path) -> Result<Self, toolchain::Missing> { Ok(Builder { tools: toolchain::find()?, folder: folder.into(), target: None, jobs: None }) }
    /// Builds the named mods into one program.
    pub fn build(&self, mods: &[String], layout: Layout) -> Result<Built, Failed> {
        if layout.base & 0xFFFF != 0 || !(0x9100_0000..=0x935E_0000 - AREA_SIZE).contains(&layout.base) { return Err(Failed::from("The mods' place in memory must be a multiple of 0x10000 inside the second memory.".to_owned())); }
        project::prepare(&self.folder, mods)?;
        let inside = self.folder.join(project::INSIDE);
        let mut warnings = vec![];
        let (boot_elf, _) = self.link(&[], &inside.join("sdk/stub"), "mkw_stub", &["mkw_stub", "mkw_stub_back", "mkw_stub_mem2", "HEAD"], &[], &mut warnings)?;
        let (loader_elf, mut file) = self.link(&[], &inside.join("sdk/runtime"), "mkw_runtime", &["MKW_RUNTIME"], &[format!("--defsym=BASE={:#x}", layout.base)], &mut warnings)?;
        let (image_elf, mut image) = self.link(mods, &inside.join("image"), "mkw_image", &["MKW_IMAGE"], &[format!("--defsym=BASE={:#x}", layout.base + IMAGE)], &mut warnings)?;
        let mut tunes = tune::find(&image_elf, &image, layout.base + IMAGE)?;
        tune::as_written(&mut tunes, &self.folder, mods);
        let checks = guard_stack(&mut image, &image_elf, layout)?;
        if image.len() > IMAGE_SIZE as usize { return Err(Failed::from(format!("The mods are too large: {} KB of {} KB.", image.len() / 1024, IMAGE_SIZE / 1024))); }
        image.resize(image.len().next_multiple_of(32), 0);
        if file.len() > CODE_SIZE as usize { return Err(Failed::from("The loader has outgrown its place.".to_owned())); }
        file.resize(file.len().next_multiple_of(32), 0);
        // header: magic, version, frame, where the mods are, how large
        let at = file.len() as u32;
        file[12..16].copy_from_slice(&at.to_be_bytes());
        file[16..20].copy_from_slice(&(image.len() as u32).to_be_bytes());
        file.extend(&image);
        Ok(Built { layout, mods: mods.to_vec(), image, image_elf, file, loader_elf, boot_elf, warnings, tunes, checks })
    }
    /// Compiles one crate to a library and links it at its place.
    fn link(&self, mods: &[String], package: &Path, name: &str, keep: &[&str], more: &[String], warnings: &mut Vec<Message>) -> Result<(Vec<u8>, Vec<u8>), Failed> {
        let target = self.target.clone().unwrap_or_else(|| self.folder.join(project::INSIDE).join("target"));
        let root = self.folder.to_string_lossy().into_owned();
        let flags = ["-Ctarget-cpu=750", "-Crelocation-model=static", &format!("--remap-path-prefix={root}{}=", std::path::MAIN_SEPARATOR)].join("\u{1f}");
        let mut cargo = toolchain::quiet(&self.tools.cargo);
        cargo.args(["build", "--release", "--target", TARGET, "--message-format=json", "--manifest-path"]).arg(package.join("Cargo.toml")).arg("--target-dir").arg(&target);
        if let Some(j) = self.jobs { cargo.arg(format!("-j{j}")); }
        cargo.env("RUSTC", &self.tools.rustc).env("CARGO_ENCODED_RUSTFLAGS", flags).env_remove("RUSTFLAGS").stdin(Stdio::null());
        let out = cargo.output().map_err(|e| Failed::from(format!("Couldn't start the compiler: {e}")))?;
        let messages = messages(&String::from_utf8_lossy(&out.stdout));
        if !out.status.success() {
            let first = messages.iter().find(|m| m.level == "error").map(|m| m.text.clone()).unwrap_or_else(|| String::from_utf8_lossy(&out.stderr).lines().filter(|l| l.starts_with("error") || l.starts_with("Caused") || l.starts_with("  ")).take(8).collect::<Vec<_>>().join("\n"));
            let old: Vec<&str> = mods.iter().filter(|m| !project::is_current(&self.folder, m)).map(String::as_str).collect();
            let hint = if old.is_empty() { String::new() } else { format!(" (Written for an older studio: {}. \"How it works\" says what has changed, under \"Moving from 0.6\". When it's done, write version = \"0.2\" behind the path of mkw in Cargo.toml.)", old.join(", ")) };
            return Err(Failed { message: format!("The mods didn't compile: {first}{hint}"), messages });
        }
        warnings.extend(messages);
        let library = target.join(TARGET).join("release").join(format!("lib{name}.a"));
        let elf = target.join(format!("{name}.elf"));
        let script = project::sdk_link_script(&self.folder, name);
        let mut link = toolchain::quiet(&self.tools.linker);
        link.args(["-flavor", "gnu", "-m", "elf32ppc", "--gc-sections", "-T"]).arg(script).args(more);
        for k in keep { link.args(["-u", k]); }
        link.arg(&library).arg("-o").arg(&elf);
        let out = link.output().map_err(|e| Failed::from(format!("Couldn't start the linker: {e}")))?;
        if !out.status.success() { return Err(Failed::from(format!("Linking failed: {}", String::from_utf8_lossy(&out.stderr).lines().take(12).collect::<Vec<_>>().join("\n")))); }
        let bytes = std::fs::read(&elf).map_err(|e| Failed::from(e.to_string()))?;
        let parsed = Elf::parse(&bytes)?;
        let base = parsed.sections.iter().filter(|s| s.flags & 2 != 0).map(|s| s.address).min().ok_or_else(|| Failed::from("The program is empty.".to_owned()))?;
        let flat = parsed.flat(base)?;
        Ok((bytes, flat))
    }
}
fn messages(json: &str) -> Vec<Message> {
    json.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).filter(|v| v["reason"] == "compiler-message").filter_map(|v| {
        let m = &v["message"];
        let level = m["level"].as_str()?.to_owned();
        if !matches!(level.as_str(), "error" | "warning" | "note") { return None; }
        let span = m["spans"].as_array().and_then(|s| s.iter().find(|s| s["is_primary"] == true));
        Some(Message {
            level, text: plain(m["message"].as_str()?), rendered: plain(m["rendered"].as_str().unwrap_or("")),
            file: span.and_then(|s| s["file_name"].as_str()).map(|f| f.replace('\\', "/").trim_start_matches("../../").to_owned()),
            line: span.and_then(|s| s["line_start"].as_u64()).unwrap_or(0) as u32, column: span.and_then(|s| s["column_start"].as_u64()).unwrap_or(0) as u32,
        })
    }).collect()
}
/// The compiler doesn't know why it looks for a file; a missing picture is said in our words.
fn plain(text: &str) -> String {
    let t = text.replace('\\', "/");
    let Some((_, name)) = t.split_once("/.modkit/pictures/").filter(|_| t.contains("couldn't read")) else { return text.to_owned() };
    let name = name.split(".bin").next().unwrap_or(name);
    let name = name.split_once('/').map_or(name, |n| n.1);
    let more = t.split_once('\n').map_or("", |x| x.1);
    format!("there's no picture \"{name}\": put {name}.png into the mod's folder \"pictures\"{}{more}", if more.is_empty() { "" } else { "\n" })
}
/// Puts a check after every place where mod code takes room on the stack: too little left, and it traps.
/// The instruction becomes a branch to: the instruction, the check, back.
fn guard_stack(image: &mut Vec<u8>, elf: &[u8], layout: Layout) -> Result<Vec<(u32, u32)>, String> {
    let mut checks = vec![];
    let parsed = Elf::parse(elf)?;
    let (start, code) = parsed.code().ok_or("The mods have no code.")?;
    let base = layout.base + IMAGE;
    let window = (layout.base + TRAP) >> 16;
    let offset = (start - base) as usize;
    image.resize(image.len().next_multiple_of(4), 0);
    for i in (0..code.len()).step_by(4) {
        let w = elf::u32be(code, i);
        // stwu r1, -n(r1) and stwux r1, r1, rb
        if !(w & 0xFFFF_8000 == 0x9421_8000 || w & 0xFFFF_07FF == 0x7C21_016E) { continue; }
        let (from, to) = (base + (offset + i) as u32, base + image.len() as u32);
        let branch = |a: u32, b: u32| 0x4800_0000 | (b.wrapping_sub(a) & 0x03FF_FFFC);
        // save r12, r12 = r1 - window, trap if that's below the window's size, restore r12
        let check = [w, 0x9181_0004, 0x3D81_0000 | (window.wrapping_neg() & 0xFFFF), 0x0C4C_0000 | TRAP_SIZE, 0x8181_0004, branch(to + 20, from + 4)];
        checks.push((to, from));
        image[offset + i..offset + i + 4].copy_from_slice(&branch(from, to).to_be_bytes());
        image.extend(check.iter().flat_map(|w| w.to_be_bytes()));
    }
    Ok(checks)
}

/// A change to the game at its start: a memory patch of a Riivolution list.
pub struct Patch {
    pub address: u32,
    pub value: Vec<u8>,
    /// What must be there for the patch to apply.
    pub original: Option<u32>,
}
/// The American, European and Japanese places the boot code needs.
struct Places { dvd_open: u32, dvd_read: u32, dc_invalidate: u32, ic_invalidate: u32, copy_display: u32, mem2_end: u32 }
const PLACES: [Places; 3] = [
    Places { dvd_open: 0x8015_E21C, dvd_read: 0x8015_E794, dc_invalidate: 0x801A_1560, ic_invalidate: 0x801A_1670, copy_display: 0x8016_FB98, mem2_end: 0x801A_100C },
    Places { dvd_open: 0x8015_E2BC, dvd_read: 0x8015_E834, dc_invalidate: 0x801A_1600, ic_invalidate: 0x801A_1710, copy_display: 0x8016_FC38, mem2_end: 0x801A_10AC },
    Places { dvd_open: 0x8015_E1DC, dvd_read: 0x8015_E754, dc_invalidate: 0x801A_1520, ic_invalidate: 0x801A_1630, copy_display: 0x8016_FB58, mem2_end: 0x801A_0FCC },
];
/// The word at an address of the game's main program.
fn dol_word(dol: &[u8], at: u32) -> Option<u32> {
    let w = |i: usize| elf::u32be(dol, i);
    (0..18).find_map(|i| { let (offset, start, size) = (w(4 * i), w(0x48 + 4 * i), w(0x90 + 4 * i)); (at >= start && at - start + 4 <= size).then(|| w((offset + at - start) as usize)) })
}
impl Built {
    /// The memory patches that start the mods, for the game whose main program is `main_dol`. With them goes
    /// [`Built::file`] as `/studio/mods.bin`. `reserve` is false when something else already keeps the game
    /// away from the mods' memory.
    pub fn boot(&self, main_dol: &[u8], region: char, reserve: bool) -> Result<Vec<Patch>, String> {
        let p = &PLACES[match region { 'P' => 1, 'J' => 2, _ => 0 }];
        let elf = Elf::parse(&self.boot_elf)?;
        let symbols = elf.symbols_and_labels();
        let symbol = |n: &str| symbols.iter().find(|s| s.name == n).map(|s| s.address).ok_or_else(|| format!("The boot code is missing {n}."));
        let base = 0x8000_1800;
        let mut code = elf.flat(base)?;
        let copy = dol_word(main_dol, p.copy_display).ok_or("The game's main program isn't as expected.")?;
        // the function starts by looking whether to clear; anything else there means another hook or another game
        if copy != 0x2C04_0000 { return Err("The game's main program isn't as expected: it may be modified already.".into()); }
        let end = dol_word(main_dol, p.mem2_end).filter(|w| w >> 16 == 0x806D).ok_or("The game's main program isn't as expected.")?;
        let mut put = |at: u32, v: u32| { let i = (at - base) as usize; code[i..i + 4].copy_from_slice(&v.to_be_bytes()); };
        let branch = |a: u32, b: u32| 0x4800_0000 | (b.wrapping_sub(a) & 0x03FF_FFFC);
        let head = symbol("HEAD")?;
        for (i, v) in [self.layout.base, STAGE, p.dvd_open, p.dvd_read, p.dc_invalidate, p.ic_invalidate, p.mem2_end, 0].into_iter().enumerate() { put(head + 4 * i as u32, v); }
        let back = symbol("mkw_stub_back")?;
        put(back, copy);
        put(back + 4, branch(back + 4, p.copy_display + 4));
        let mem = symbol("mkw_stub_mem2")?;
        put(mem, end);
        put(mem + 4, 0x3D80_0000 | self.layout.base >> 16);
        let mut out = vec![
            Patch { address: base, value: code, original: None },
            Patch { address: p.copy_display, value: branch(p.copy_display, symbol("mkw_stub")?).to_be_bytes().to_vec(), original: Some(copy) },
        ];
        if reserve { out.push(Patch { address: p.mem2_end, value: branch(p.mem2_end, mem).to_be_bytes().to_vec(), original: Some(end) }); }
        Ok(out)
    }
}
/// The patches as lines of a Riivolution list.
pub fn riivolution(patches: &[Patch]) -> String {
    patches.iter().map(|p| {
        let hex: String = p.value.iter().map(|b| format!("{b:02X}")).collect();
        let original = p.original.map_or_else(String::new, |o| format!(" original=\"{o:08X}\""));
        format!("<memory offset=\"0x{:08X}\" value=\"{hex}\"{original}/>\n", p.address)
    }).collect()
}
