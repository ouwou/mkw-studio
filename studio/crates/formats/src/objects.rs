//! Every object the game knows, in plain English.
use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
pub struct Object {
    pub name: String,
    pub label: String,
    pub group: String,
    pub files: Vec<String>,
    pub help: String,
    /// Keyed 1 to 8.
    pub settings: BTreeMap<u8, Setting>,
}
#[derive(Deserialize, Debug, Clone)]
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
    ALL.get(&(id & 0x3FF)).filter(|_| id < 0x2000)
}
/// Where an object sits in the catalogue, in the order people look for things.
pub const GROUPS: [&str; 11] = ["Item boxes", "Enemies", "Traffic and hazards", "Ramps and moving ground", "Animals", "Trees and plants", "Crowds and Miis", "Flags and signs", "Scenery", "Sky, weather and effects", "Sounds and hidden helpers"];
pub fn group(id: u16) -> usize {
    match id {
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
