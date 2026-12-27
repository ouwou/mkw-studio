//! Lists what is inside archives.
fn main() { for p in std::env::args().skip(1) { let a = mkw_formats::archive::Archive::parse(&std::fs::read(&p).unwrap()).unwrap(); println!("== {p}"); for e in &a.entries { if let Some(d) = &e.data { println!("  {} {} {:?}", e.path, d.len(), String::from_utf8_lossy(&d[..4.min(d.len())])); } } } }
