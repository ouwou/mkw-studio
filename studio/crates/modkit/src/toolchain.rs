//! Finding Rust on this computer. Nothing is ever installed from here: what's missing is said, with the
//! official way to get it.
use std::path::{Path, PathBuf};
use std::process::Command;

pub const TARGET: &str = "powerpc-unknown-linux-gnu";
/// The oldest Rust that can build mods.
pub const OLDEST: (u32, u32) = (1, 95);

#[derive(Clone, Debug)]
pub struct Toolchain {
    pub cargo: PathBuf,
    pub rustc: PathBuf,
    /// The linker that comes with Rust.
    pub linker: PathBuf,
    pub version: String,
}
/// What is missing, in plain words.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Missing {
    pub message: String,
    /// What to type, or the page to open.
    pub command: String,
}
/// A program without a console window, gentle on a computer that's in use.
pub(crate) fn quiet(program: &Path) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000 | 0x0000_4000);
    c
}
fn program(name: &str) -> Option<PathBuf> {
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let home = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|h| PathBuf::from(h).join(".cargo")));
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).chain(home.map(|h| h.join("bin"))).map(|d| d.join(&name)).find(|p| p.is_file())
}
fn output(program: &Path, args: &[&str]) -> Option<String> {
    let o = quiet(program).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_owned())
}
pub fn find() -> Result<Toolchain, Missing> {
    let install = || Missing { message: "Making mods needs Rust, which isn't on this computer. Get it from its own site, then try again.".into(), command: "https://rustup.rs".into() };
    let (cargo, rustc) = (program("cargo").ok_or_else(install)?, program("rustc").ok_or_else(install)?);
    let version = output(&rustc, &["--version"]).ok_or_else(install)?;
    let number: Vec<u32> = version.split_whitespace().nth(1).unwrap_or("").split(['.', '-']).filter_map(|n| n.parse().ok()).collect();
    if number.len() < 2 || (number[0], number[1]) < OLDEST {
        return Err(Missing { message: format!("This Rust is too old for mods ({version}). Version {}.{} or newer is needed.", OLDEST.0, OLDEST.1), command: "rustup update stable".into() });
    }
    let libraries = output(&rustc, &["--print", "target-libdir", "--target", TARGET]).map(PathBuf::from);
    let have = libraries.is_some_and(|d| std::fs::read_dir(d).is_ok_and(|l| l.flatten().any(|e| e.file_name().to_string_lossy().starts_with("libcore-"))));
    if !have {
        return Err(Missing { message: "Rust is here, but not the part that builds for the Wii's processor.".into(), command: format!("rustup target add {TARGET}") });
    }
    let host = output(&rustc, &["-vV"]).and_then(|v| v.lines().find_map(|l| l.strip_prefix("host: ").map(str::to_owned))).ok_or_else(install)?;
    let sysroot = output(&rustc, &["--print", "sysroot"]).ok_or_else(install)?;
    let linker = PathBuf::from(sysroot).join("lib/rustlib").join(host).join("bin").join(format!("rust-lld{}", std::env::consts::EXE_SUFFIX));
    if !linker.is_file() {
        return Err(Missing { message: "This Rust came without its linker (rust-lld).".into(), command: "rustup toolchain install stable".into() });
    }
    Ok(Toolchain { cargo, rustc, linker, version })
}
