//! Items lying and flying on the track. For the item in someone's hand see [`Racer::item`](crate::racer::Racer::item).
use crate::{Item, math::Vec3, mem, places, race, racer::Racer, raw};

// on the track the game numbers items in another way than in a hand; a triple one is three of the plain kind
const KINDS: [u8; 19] = [0, 1, 2, 7, 3, 3, 9, 5, 6, 4, 12, 8, 10, 11, 14, 13, 0, 1, 2];
const BACK: [Item; 15] = [Item::GREEN_SHELL, Item::RED_SHELL, Item::BANANA, Item::MUSHROOM, Item::STAR, Item::BLUE_SHELL, Item::LIGHTNING, Item::FAKE_ITEM_BOX, Item::MEGA_MUSHROOM, Item::BOB_OMB, Item::BLOOPER, Item::POW_BLOCK, Item::GOLDEN_MUSHROOM, Item::BULLET_BILL, Item::THUNDER_CLOUD];

impl Item {
    /// Empty hands.
    pub const NONE: Item = Item(20);
    /// The first of a distribution's own new items is 0.
    pub const fn new(index: u32) -> Item { Item(21 + index) }
}
/// One item on the track. Only good during the race it was found in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Thing(pub u32);
impl Thing {
    pub fn item(self) -> Item { mem::read::<u32>(self.0 + 4).and_then(|k| BACK.get(k as usize).copied()).unwrap_or(Item(20)) }
    /// Who used it.
    pub fn owner(self) -> Option<Racer> { crate::racer::get(mem::read::<u8>(self.0 + 0x6C)? as usize) }
    pub fn position(self) -> Vec3 { mem::vec3(self.0 + 0x44) }
    pub fn set_position(self, to: Vec3) { mem::set_vec3(self.0 + 0x44, to) }
    /// How far it moves in a frame.
    pub fn velocity(self) -> Vec3 { mem::vec3(self.0 + 0x50) }
    pub fn set_velocity(self, to: Vec3) { mem::set_vec3(self.0 + 0x50, to) }
    /// Whether it has been used up or broken, or is just vanishing.
    pub fn gone(self) -> bool { !race::active() || !mem::valid(self.0, 0x188) || mem::read::<u32>(self.0 + 0x74).is_none_or(|b| b & 3 != 0) }
    /// Takes it off the track; it vanishes the way it does when there are too many.
    pub fn remove(self) {
        if self.gone() { return; }
        let f: extern "C" fn(u32, u32) = unsafe { raw::function(places::remove_item()) };
        f(self.0, 0);
    }
}
fn holder(item: Item) -> Option<u32> {
    let kind = *KINDS.get(item.0 as usize)? as u32;
    if !race::active() { return None; }
    Some(mem::pointer(places::item_manager())? + 0x48 + 0x24 * kind)
}
/// How many the game keeps, those that are just vanishing too.
fn kept(holder: u32) -> u32 { mem::read(holder + 0x10).unwrap_or(0) }
/// How many of a kind are out, held and trailing ones included.
pub fn count(item: Item) -> u32 { of(item).count() as u32 }
/// The ones of a kind that are out, held and trailing ones included.
pub fn of(item: Item) -> impl Iterator<Item = Thing> {
    let (array, n) = holder(item).and_then(|h| Some((mem::pointer(h + 4)?, kept(h).min(64)))).unwrap_or((0, 0));
    (0..n).filter_map(move |i| mem::pointer(array + 4 * i).map(Thing)).filter(|t| !t.gone())
}
/// Every item that's out.
pub fn all() -> impl Iterator<Item = Thing> { BACK.into_iter().flat_map(of) }
/// Puts an item on the track at `at`, as if `owner` had let it go; bananas, bob-ombs and fake boxes are set on
/// the ground under `at`. Nothing when there are too many already.
pub fn spawn(item: Item, owner: Racer, at: Vec3) -> Option<Thing> {
    let h = holder(item)?;
    if !at.is_finite() || owner.0 >= 12 || kept(h) >= mem::read::<u32>(h + 8).unwrap_or(0) { return None; }
    let lies = matches!(item, Item::BANANA | Item::TRIPLE_BANANA | Item::BOB_OMB | Item::FAKE_ITEM_BOX);
    let ground = lies.then(|| crate::ground::below(at + Vec3::UP * 60., 5000.)).flatten();
    let at = ground.map_or(at, |g| g.at);
    let mut made = [0u32; 4];
    let f: extern "C" fn(u32, u32, *mut u32, u32, *const Vec3, u32) = unsafe { raw::function(places::spawn_item()) };
    f(h, 1, made.as_mut_ptr(), owner.0 as u32, &at, 0);
    let t = mem::valid(made[0], 0x100).then_some(Thing(made[0]))?;
    t.set_position(at);
    // what the game does for a thing it lets go of: from now on karts run into it
    let f: extern "C" fn(u32, u32) = unsafe { raw::function(places::item_collision()) };
    f(t.0, 0);
    Some(t)
}
