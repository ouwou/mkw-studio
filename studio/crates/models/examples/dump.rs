use mkw_formats::archive::Archive;
use mkw_models::{brres::*, tev};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let ar = Archive::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    let b = Brres::parse(ar.get(&a[2]).unwrap()).unwrap();
    let m = Model::load(&b, None, &|_| None).unwrap();
    println!("nodes {:?}", &m.nodes[..m.nodes.len().min(2)]);
    for x in m.materials.iter().take(a.get(3).and_then(|x| x.parse().ok()).unwrap_or(4)) {
        println!("{} st{} tg{} ch{} ind{} cull{} xlu{} set{} z{:x} blend{:x} at{:x} gen{:x?} chan{:x?}", x.name, x.stages, x.texgens, x.channels, x.indirect, x.cull, x.see_through, x.light_set, x.bp[0x40], x.bp[0x41], x.bp[0xF3], &x.texgen[..x.texgens as usize], x.chan[0]);
        for l in &x.layers { println!("   {} {:?} map{} wrap{:?} {:?}", l.texture, l.srt, l.map, l.wrap, l.effect[0]); }
    }
    let w = tev::wgsl(&m.materials[0]);
    println!("{}", &w[w.find("@vertex").unwrap()..]);
}
