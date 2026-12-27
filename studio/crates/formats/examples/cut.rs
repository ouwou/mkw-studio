//! Writes one file of an archive to disk:  cut archive inner out
fn main() { let a: Vec<String> = std::env::args().skip(1).collect(); let x = mkw_formats::archive::Archive::parse(&std::fs::read(&a[0]).unwrap()).unwrap(); std::fs::write(&a[2], x.get(&a[1]).unwrap()).unwrap(); }
