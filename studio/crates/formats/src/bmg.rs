//! The game's text tables (.bmg). Everything the studio doesn't edit is kept as it was.
use crate::archive::{Result, be32};

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub id: u32,
    /// `None` is a message that shows nothing, which is different from an empty one.
    /// Codes such as colours and button pictures are written `{080000010002}`; a real `{` is `{{`.
    pub text: Option<String>,
    /// Font and layout bytes that follow the text's position.
    pub style: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Bmg {
    pub list: Vec<Message>,
    head: Vec<u8>,
    info: [u8; 4],
    ids: [u8; 6],
    /// Sections other than INF1, DAT1 and MID1.
    more: Vec<([u8; 4], Vec<u8>)>,
}
fn be16(b: &[u8], at: usize) -> Result<u16> { b.get(at..at + 2).map(|x| u16::from_be_bytes([x[0], x[1]])).ok_or_else(|| "The text file ends too early.".into()) }

impl Bmg {
    pub fn parse(b: &[u8]) -> Result<Self> {
        if !b.starts_with(b"MESGbmg1") { return Err("This isn't a text file of the game.".into()); }
        if b.get(16) != Some(&2) { return Err("This text file uses a letter encoding the studio can't edit.".into()); }
        let (mut inf, mut dat, mut mid, mut more) = (None, None, None, vec![]);
        let mut at = 32;
        for _ in 0..be32(b, 12)? {
            let n = be32(b, at + 4)? as usize;
            if n < 8 { return Err("The text file is damaged.".into()); }
            let body = b.get(at + 8..b.len().min(at + n)).ok_or("The text file is cut short.")?;
            match &b[at..at + 4] { b"INF1" => inf = Some(body), b"DAT1" => dat = Some(body), b"MID1" => mid = Some(body), t => more.push((t.try_into().unwrap(), body.to_vec())) }
            at += n;
        }
        let (inf, dat) = (inf.ok_or("The text file has no list.")?, dat.ok_or("The text file has no text.")?);
        let mid = mid.ok_or("The text file has no message numbers.")?;
        let (count, size) = (be16(inf, 0)? as usize, be16(inf, 2)? as usize);
        if size < 4 { return Err("The text file is damaged.".into()); }
        let mut list = Vec::with_capacity(count);
        for i in 0..count {
            let e = inf.get(8 + i * size..8 + (i + 1) * size).ok_or("The text file is cut short.")?;
            let o = be32(e, 0)? as usize;
            list.push(Message { id: be32(mid, 8 + i * 4)?, text: if o == 0 { None } else { Some(read(dat, o)?) }, style: e[4..].to_vec() });
        }
        Ok(Bmg { list, head: b[..32].to_vec(), info: inf[4..8].try_into().unwrap(), ids: mid.get(2..8).ok_or("The text file is damaged.")?.try_into().unwrap(), more })
    }
    pub fn get(&self, id: u32) -> Option<&str> { self.list.iter().find(|m| m.id == id).and_then(|m| m.text.as_deref()) }
    /// Changes a message, or adds it in number order with the style of its neighbour.
    pub fn set(&mut self, id: u32, text: &str) {
        match self.list.binary_search_by_key(&id, |m| m.id) {
            Ok(i) => self.list[i].text = Some(text.into()),
            Err(_) if self.list.iter().any(|m| m.id == id) => self.list.iter_mut().find(|m| m.id == id).unwrap().text = Some(text.into()),
            Err(i) => { let style = self.list.get(i.saturating_sub(1)).map(|m| m.style.clone()).unwrap_or(vec![0; 4]); self.list.insert(i, Message { id, text: Some(text.into()), style }); }
        }
    }
    pub fn write(&self) -> Vec<u8> {
        let mut dat = vec![0u8; 2];
        let size = 4 + self.list.first().map_or(4, |m| m.style.len());
        let mut inf = [(self.list.len() as u16).to_be_bytes(), (size as u16).to_be_bytes()].concat();
        inf.extend(self.info);
        let mut mid = (self.list.len() as u16).to_be_bytes().to_vec();
        mid.extend(self.ids);
        for m in &self.list {
            let at = if let Some(t) = &m.text { let a = dat.len(); put(&mut dat, t); a } else { 0 };
            inf.extend((at as u32).to_be_bytes());
            inf.extend(&m.style);
            inf.resize(8 + (mid.len() - 8) / 4 * size + size, 0);
            mid.extend(m.id.to_be_bytes());
        }
        let mut out = self.head.clone();
        let all = [(*b"INF1", inf), (*b"DAT1", dat), (*b"MID1", mid)].into_iter().chain(self.more.iter().cloned());
        let mut n = 0u32;
        for (t, mut d) in all {
            d.resize((d.len() + 8).next_multiple_of(32) - 8, 0);
            out.extend(t);
            out.extend((d.len() as u32 + 8).to_be_bytes());
            out.extend(d);
            n += 1;
        }
        let len = out.len() as u32;
        out[8..12].copy_from_slice(&len.to_be_bytes());
        out[12..16].copy_from_slice(&n.to_be_bytes());
        out
    }
}
fn read(d: &[u8], mut at: usize) -> Result<String> {
    let mut out = String::new();
    let mut units = vec![];
    let flush = |u: &mut Vec<u16>, out: &mut String| out.extend(char::decode_utf16(u.drain(..)).map(|c| c.unwrap_or('\u{FFFD}')));
    loop {
        match be16(d, at)? {
            0 => break,
            0x1A => {
                let n = *d.get(at + 2).ok_or("A text code is cut short.")? as usize;
                let code = d.get(at + 2..at + n.max(4)).ok_or("A text code is cut short.")?;
                flush(&mut units, &mut out);
                out.push('{');
                code.iter().for_each(|b| out.push_str(&format!("{b:02x}")));
                out.push('}');
                at += n.max(4);
                continue;
            }
            0x7B => units.extend([0x7B, 0x7B]),
            c => units.push(c),
        }
        at += 2;
    }
    flush(&mut units, &mut out);
    Ok(out)
}
fn put(d: &mut Vec<u8>, t: &str) {
    let mut s = t;
    while let Some(c) = s.chars().next() {
        if let Some(r) = s.strip_prefix("{{") { d.extend([0, 0x7B]); s = r; continue; }
        if c == '{' && let Some(e) = s.find('}') {
            let h = &s[1..e];
            if h.is_ascii() && h.len() >= 4 && h.len() % 2 == 0 && let Ok(mut b) = (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16)).collect::<std::result::Result<Vec<u8>, _>>() {
                b[0] = b.len() as u8 + 2;
                d.extend([0, 0x1A]);
                d.extend(b);
                s = &s[e + 1..];
                continue;
            }
        }
        d.extend(c.encode_utf16(&mut [0; 2]).iter().flat_map(|u| u.to_be_bytes()));
        s = &s[c.len_utf8()..];
    }
    d.extend([0, 0]);
}
/// Text without its codes, for lists and searching.
pub fn plain(t: &str) -> String {
    let mut out = String::new();
    let mut s = t;
    while let Some(i) = s.find('{') {
        out.push_str(&s[..i]);
        if let Some(r) = s[i..].strip_prefix("{{") { out.push('{'); s = r; } else { s = s[i..].find('}').map_or("", |e| &s[i + e + 1..]); }
    }
    out.push_str(s);
    out.retain(|c| !('\u{E000}'..='\u{F8FF}').contains(&c));
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
