//! Files on disk and inside zips, which are read like folders: `D:/mods/pack.zip/Tracks/one.szs`. And writing files so
//! that a crash or a full disk never leaves a broken one behind.
use std::path::{Path, PathBuf};

type Zip = zip::ZipArchive<std::io::BufReader<std::fs::File>>;
pub fn is_zip(p: &Path) -> bool { p.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) && p.is_file() }
/// The zip a path leads into, and the way inside it.
pub fn inside(p: &Path) -> Option<(PathBuf, String)> { p.ancestors().skip(1).find(|a| is_zip(a)).map(|z| (z.into(), p.strip_prefix(z).unwrap().to_string_lossy().replace('\\', "/"))) }
/// Zips stay open for a while: the list at their end takes longer to read than most files in them.
fn with<T>(z: &Path, f: impl FnOnce(&mut Zip) -> T) -> std::io::Result<T> {
    thread_local!(static OPEN: std::cell::RefCell<Vec<(PathBuf, Option<std::time::SystemTime>, Zip)>> = const { std::cell::RefCell::new(vec![]) });
    let when = z.metadata()?.modified().ok();
    OPEN.with_borrow_mut(|l| {
        l.retain(|x| x.0 != z || x.1 == when);
        if !l.iter().any(|x| x.0 == z) { if l.len() > 3 { l.remove(0); } l.push((z.into(), when, Zip::new(std::io::BufReader::new(std::fs::File::open(z)?)).map_err(std::io::Error::other)?)); }
        Ok(f(&mut l.iter_mut().find(|x| x.0 == z).unwrap().2))
    })
}
pub fn read(p: &Path) -> std::io::Result<Vec<u8>> {
    let Some((z, name)) = (if p.is_file() { None } else { inside(p) }) else { return std::fs::read(p) };
    with(&z, |z| { let mut f = z.by_name(&name).map_err(|_| std::io::Error::new(std::io::ErrorKind::NotFound, "it isn't in the zip"))?; let mut o = vec![]; std::io::Read::read_to_end(&mut f, &mut o)?; Ok(o) })?
}
/// Every file of a zip.
pub fn names(z: &Path) -> Vec<PathBuf> { with(z, |a| a.file_names().filter(|n| !n.ends_with('/') && !n.starts_with("__MACOSX")).map(|n| z.join(n)).collect()).unwrap_or_default() }
pub fn is_file(p: &Path) -> bool { p.is_file() || inside(p).is_some_and(|(z, n)| with(&z, |a| a.index_for_name(&n).is_some()).unwrap_or(false)) }
/// When a file, or the zip around it, was changed last.
pub fn changed(p: &Path) -> Option<std::time::SystemTime> { p.metadata().ok().or_else(|| inside(p)?.0.metadata().ok())?.modified().ok() }
/// The files right in a folder, on disk or in a zip.
pub fn files(d: &Path) -> Vec<PathBuf> {
    if d.is_dir() { return std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect(); }
    let z = if is_zip(d) { d.to_path_buf() } else { match inside(d) { Some(x) => x.0, None => return vec![] } };
    names(&z).into_iter().filter(|p| p.parent() == Some(d)).collect()
}

pub fn write_safely(to: &Path, data: &[u8]) -> Result<(), String> {
    let say = |e: std::io::Error| format!("Couldn't save {}: {e}", to.display());
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d).map_err(say)?;
    }
    let tmp = to.with_extension("saving");
    std::fs::write(&tmp, data).map_err(say)?;
    std::fs::rename(&tmp, to).map_err(say)
}

#[cfg(test)]
mod tests {
    #[test]
    fn replaces_whole_files() {
        let d = std::env::temp_dir().join(format!("mkw-studio-test-{}", std::process::id()));
        let f = d.join("a/b.bin");
        super::write_safely(&f, b"one").unwrap();
        super::write_safely(&f, b"two").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(d.join("a")).unwrap().count(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn zips_are_folders() {
        use std::io::Write; let d = std::env::temp_dir().join(format!("mkw-studio-zip-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let z = d.join("pack.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&z).unwrap()); for (n, b) in [("Mod/Tracks/7.szs", "seven"), ("Mod/readme.txt", "hi")] { w.start_file(n, zip::write::SimpleFileOptions::default()).unwrap(); w.write_all(b.as_bytes()).unwrap(); } w.finish().unwrap();
        let t = z.join("Mod/Tracks/7.szs"); assert_eq!(super::read(&t).unwrap(), b"seven"); assert!(super::is_file(&t) && !super::is_file(&z.join("Mod/8.szs")) && super::changed(&t).is_some()); assert_eq!(super::files(&z.join("Mod")).len(), 1); assert_eq!(super::files(&z.join("Mod/Tracks")), [t]);
        assert!(super::read(&z.join("nothing")).is_err()); std::fs::remove_dir_all(d).unwrap();
    }
}
