//! The names the library gives to the game's numbers, for people who'd rather not know the numbers.
const SOURCE: &str = include_str!("../../../modkit/mkw/src/names.rs");

/// Everything of one type (`Item`, `Character`, `Vehicle`, `Course`, `Surface`, `Kind`, `Sound`, `Song`): its number, what a mod
/// writes (`GREEN_SHELL`), and what people call it.
pub fn all(of: &str) -> Vec<(u32, &'static str, &'static str)> {
    let start = format!("    {of} \"");
    let mut l = SOURCE.lines().skip_while(|l| !l.starts_with(&start)).skip(1);
    std::iter::from_fn(|| {
        let (name, rest) = l.next()?.trim().split_once(" = ")?;
        let (n, called) = rest.split_once(", ")?;
        Some((n.parse().ok()?, name, called.trim_end_matches(';').trim_matches('"')))
    }).collect()
}
pub fn name(of: &str, number: u32) -> Option<&'static str> { all(of).into_iter().find(|x| x.0 == number).map(|x| x.2) }
/// The number for what someone wrote: `Green shell`, `GREEN_SHELL`, `green-shell` or `0`.
pub fn number(of: &str, text: &str) -> Option<u32> {
    let plain = |s: &str| s.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
    text.trim().parse().ok().or_else(|| all(of).into_iter().find(|x| plain(x.1) == plain(text) || plain(x.2) == plain(text)).map(|x| x.0))
}
#[cfg(test)]
mod tests {
    #[test]
    fn names_are_found() {
        assert_eq!(super::all("Item").len(), 19);
        assert_eq!(super::all("Vehicle").len(), 36);
        assert_eq!(super::number("Item", "blue-shell"), Some(7));
        assert_eq!(super::number("Item", "7"), Some(7));
        assert_eq!(super::name("Item", 15), Some("Bullet Bill"));
        assert_eq!(super::number("Item", "nothing"), None);
        for t in ["Character", "Course", "Surface", "Kind", "Sound", "Song"] { assert!(!super::all(t).is_empty(), "{t}"); }
    }
}
