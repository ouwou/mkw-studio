//! Every object the game knows, in plain English.
use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex, RwLock};

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct Object {
    pub name: String,
    pub label: String,
    pub group: String,
    pub files: Vec<String>,
    pub help: String,
    /// Keyed 1 to 8.
    pub settings: BTreeMap<u8, Setting>,
}
#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct Setting {
    pub label: String,
    #[serde(default)]
    pub help: String,
    #[serde(default)]
    pub choices: BTreeMap<String, String>,
}
#[derive(Deserialize, Debug, Clone)]
pub struct Surface {
    pub label: String,
    pub help: String,
    #[serde(flatten)]
    pub more: serde_json::Map<String, serde_json::Value>,
}
pub static ALL: LazyLock<BTreeMap<u16, Object>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/objects.json")).expect("object table"));
pub static SURFACES: LazyLock<BTreeMap<u16, Surface>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/surfaces.json")).expect("surface table"));
pub fn get(id: u16) -> Option<&'static Object> {
    // rows that only hold a condition for others use the numbers from 0x2000
    if id >= 0x2000 { return None; } let id = id & 0x3FF; ALL.get(&id).or_else(|| OWN.read().unwrap_or_else(|e| e.into_inner()).get(&id).map(|o| o.0))
}
/// Kinds the open track brings along, and which of the game's objects they act like.
static OWN: RwLock<BTreeMap<u16, (&'static Object, Option<u16>)>> = RwLock::new(BTreeMap::new());
pub fn set_own(l: Vec<(u16, Object, Option<u16>)>) {
    // what was made once stays, so that others may hold on to it
    static MADE: Mutex<Vec<&'static Object>> = Mutex::new(vec![]); let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    let l = l.into_iter().map(|(id, o, like)| { let o = made.iter().find(|m| ***m == o).copied().unwrap_or_else(|| { let o: &'static Object = Box::leak(Box::new(o)); made.push(o); o }); (id, (o, like)) }).collect(); *OWN.write().unwrap_or_else(|e| e.into_inner()) = l;
}
/// Everything that can be placed: the track's own kinds first.
pub fn all() -> Vec<(u16, &'static Object)> { let mut l: Vec<_> = OWN.read().unwrap_or_else(|e| e.into_inner()).iter().map(|(i, o)| (*i, o.0)).collect(); l.extend(ALL.iter().map(|(i, o)| (*i, o))); l }
/// Is it a kind of the track, not of the game?
pub fn is_own(id: u16) -> bool { OWN.read().unwrap_or_else(|e| e.into_inner()).contains_key(&(id & 0x3FF)) }
/// Whose code runs it: itself, or the object that a kind of the track acts like.
pub fn base(id: u16) -> u16 { OWN.read().unwrap_or_else(|e| e.into_inner()).get(&(id & 0x3FF)).and_then(|o| o.1).unwrap_or(id) }
/// Where an object sits in the catalogue, in the order people look for things.
pub const GROUPS: [&str; 11] = ["Item boxes", "Enemies", "Traffic and hazards", "Ramps and moving ground", "Animals", "Trees and plants", "Crowds and Miis", "Flags and signs", "Scenery", "Sky, weather and effects", "Sounds and hidden helpers"];
pub fn group(id: u16) -> usize {
    match base(id) {
        101 | 115 | 117..=119 | 201 | 212 | 213 | 238 => 0,
        205 | 219 | 220 | 226 | 230 | 233 | 235 | 239..=242 | 354 | 396 | 401 | 402 | 404 | 406 | 407 | 409 | 410 | 412 | 416 | 418..=420 | 424 | 426..=428 => 1,
        112 | 116 | 204 | 206..=209 | 211 | 214 | 221..=225 | 231 | 232 | 234 | 243 | 324 | 331 | 348 | 349 | 385 | 405 | 408 | 411 | 413..=415 | 417 | 421 | 425 | 503..=505 | 507..=509 | 515 | 518 | 530 | 532..=534 => 2,
        105..=110 | 328 | 422 | 423 | 501 | 502 | 506 | 510..=514 | 517 | 519..=522 | 524..=529 | 531 | 535 | 536 | 538 | 539 | 601..=609 => 3,
        215..=217 | 227..=229 | 237 | 370 | 403 => 4,
        303..=312 | 322 | 323 | 325 | 330 | 336 | 337 | 343..=347 | 350 | 351 | 355 | 374 => 5,
        313..=315 | 329 | 333..=335 | 357..=361 | 363 | 364 | 380..=383 | 389..=392 | 397 | 398 | 701 | 702 | 707 | 710 | 712..=714 | 719 | 725 | 732 | 733 | 735..=740 | 743..=746 => 6,
        102..=104 | 317 | 318 | 320 | 338..=342 | 352 | 356 | 379 | 384 | 386 | 394 | 706 | 708 | 711 | 752 | 754 => 7,
        2..=4 | 7 | 17 | 19 | 23 | 111 | 113 | 114 | 218 | 332 | 362 | 373 | 375..=378 | 387 | 399 | 516 | 703 | 704 | 709 | 715..=718 | 720..=724 | 727..=730 | 734 | 741 | 742 | 747..=751 | 753 | 755 => 9,
        1 | 5 | 6 | 8..=16 | 18 | 20..=22 | 24 | 301 | 388 | 537 | 731 => 10,
        _ => 8,
    }
}
