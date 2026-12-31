/// Fixed texts of the in-game browser, in the order the engine looks them up. Shared by the app and the engine.
#[allow(dead_code)]
pub const WORDS: &[&str] = &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", " / ", "by ", "Race", "Game menus", "Options", "Done", "Track", "Change", "A", "B", "X", "Z", "Cups", "Tags", "Makers", "A to Z", "Browse", "Race options", "Character", "Vehicle", "Engine", "Opponents", "They drive", "Items", "Automatic drift", "Laps", "On", "Off",
    "50cc", "100cc", "150cc", "Mirror", "Easy", "Normal", "Hard", "Balanced", "Frantic", "Strategic", "None", "Start", "Nothing here", "Random",
    // 52: characters
    "Mario", "Baby Peach", "Waluigi", "Bowser", "Baby Daisy", "Dry Bones", "Baby Mario", "Luigi", "Toad", "Donkey Kong", "Yoshi", "Wario", "Baby Luigi", "Toadette", "Koopa Troopa", "Daisy", "Peach", "Birdo", "Diddy Kong", "King Boo", "Bowser Jr.", "Dry Bowser", "Funky Kong", "Rosalina",
    // 76: vehicles
    "Standard Kart S", "Standard Kart M", "Standard Kart L", "Booster Seat", "Classic Dragster", "Offroader", "Mini Beast", "Wild Wing", "Flame Flyer", "Cheep Charger", "Super Blooper", "Piranha Prowler", "Tiny Titan", "Daytripper", "Jetsetter", "Blue Falcon", "Sprinter", "Honeycoupe", "Standard Bike S", "Standard Bike M", "Standard Bike L", "Bullet Bike", "Mach Bike", "Flame Runner", "Bit Bike", "Sugarscoot", "Wario Bike", "Quacker", "Zip Zip", "Shooting Star", "Magikruiser", "Sneakster", "Spear", "Jet Bubble", "Dolphin Dasher", "Phantom",
    // 112: split screen
    "Players", "Player", "Press A on the controller of player "];
pub const CHARACTER: u32 = 52;
pub const VEHICLE: u32 = 76;
pub const PLAYERS: u32 = 112;
/// 0 light, 1 medium, 2 heavy.
pub const WEIGHT: [u8; 24] = [1, 0, 2, 2, 0, 0, 0, 1, 0, 2, 1, 2, 0, 0, 0, 1, 1, 1, 1, 2, 1, 2, 2, 2];
