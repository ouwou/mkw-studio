//! Writing files so that a crash or a full disk never leaves a broken one behind.
use std::path::Path;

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
}
