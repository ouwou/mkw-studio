//! Changes bytes of a file inside an archive. `poke <in.szs> <out.szs> <file> <offset hex> <bytes hex> [<offset> <bytes>...]`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut z = mkw_formats::archive::Archive::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    let mut b = z.get(&a[3]).expect("no such file").to_vec();
    for p in a[4..].chunks(2) { let at = usize::from_str_radix(&p[0], 16).unwrap(); for (i, x) in (0..p[1].len()).step_by(2).enumerate() { b[at + i] = u8::from_str_radix(&p[1][x..x + 2], 16).unwrap(); } }
    z.set(&a[3], b);
    std::fs::write(&a[2], mkw_formats::archive::yaz0_pack(&z.write(), 16)).unwrap();
}
