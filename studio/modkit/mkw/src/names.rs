//! The game's own numbers for things, with names. Each is a number in a type of its own, so a banana can't end up where a
//! course belongs; any other number can be made too, like `Item(23)`. Written by a script: don't edit.

macro_rules! named {
    ($(#[$m:meta])* $t:ident $what:literal { $($c:ident = $n:literal, $s:literal;)* }) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
        #[repr(transparent)]
        pub struct $t(pub u32);
        impl $t {
            $(#[doc = $s] pub const $c: Self = Self($n);)*
            /// What people call it. Empty for a number that has no name.
            pub fn name(self) -> &'static str { match self.0 { $($n => $s,)* _ => "" } }
        }
        impl core::fmt::Display for $t { fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result { match self.name() { "" => write!(f, "{} {}", $what, self.0), n => f.pad(n) } } }
        impl core::fmt::Debug for $t { fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result { write!(f, "{self} ({})", self.0) } }
    };
}
named! {
    /// An item, in a hand or on the track. The new items of a distribution follow from 21 on, in their order there: [`Item::new`].
    Item "Item" {
        GREEN_SHELL = 0, "Green shell";
        RED_SHELL = 1, "Red shell";
        BANANA = 2, "Banana";
        FAKE_ITEM_BOX = 3, "Fake item box";
        MUSHROOM = 4, "Mushroom";
        TRIPLE_MUSHROOM = 5, "Triple mushroom";
        BOB_OMB = 6, "Bob-omb";
        BLUE_SHELL = 7, "Blue shell";
        LIGHTNING = 8, "Lightning";
        STAR = 9, "Star";
        GOLDEN_MUSHROOM = 10, "Golden mushroom";
        MEGA_MUSHROOM = 11, "Mega mushroom";
        BLOOPER = 12, "Blooper";
        POW_BLOCK = 13, "POW block";
        THUNDER_CLOUD = 14, "Thunder cloud";
        BULLET_BILL = 15, "Bullet Bill";
        TRIPLE_GREEN_SHELL = 16, "Triple green shell";
        TRIPLE_RED_SHELL = 17, "Triple red shell";
        TRIPLE_BANANA = 18, "Triple banana";
    }
}
named! {
    /// Who is driving.
    Character "Character" {
        MARIO = 0, "Mario";
        BABY_PEACH = 1, "Baby Peach";
        WALUIGI = 2, "Waluigi";
        BOWSER = 3, "Bowser";
        BABY_DAISY = 4, "Baby Daisy";
        DRY_BONES = 5, "Dry Bones";
        BABY_MARIO = 6, "Baby Mario";
        LUIGI = 7, "Luigi";
        TOAD = 8, "Toad";
        DONKEY_KONG = 9, "Donkey Kong";
        YOSHI = 10, "Yoshi";
        WARIO = 11, "Wario";
        BABY_LUIGI = 12, "Baby Luigi";
        TOADETTE = 13, "Toadette";
        KOOPA_TROOPA = 14, "Koopa Troopa";
        DAISY = 15, "Daisy";
        PEACH = 16, "Peach";
        BIRDO = 17, "Birdo";
        DIDDY_KONG = 18, "Diddy Kong";
        KING_BOO = 19, "King Boo";
        BOWSER_JR = 20, "Bowser Jr.";
        DRY_BOWSER = 21, "Dry Bowser";
        FUNKY_KONG = 22, "Funky Kong";
        ROSALINA = 23, "Rosalina";
    }
}
named! {
    /// What they are driving.
    Vehicle "Vehicle" {
        STANDARD_KART_S = 0, "Standard Kart S";
        STANDARD_KART_M = 1, "Standard Kart M";
        STANDARD_KART_L = 2, "Standard Kart L";
        BOOSTER_SEAT = 3, "Booster Seat";
        CLASSIC_DRAGSTER = 4, "Classic Dragster";
        OFFROADER = 5, "Offroader";
        MINI_BEAST = 6, "Mini Beast";
        WILD_WING = 7, "Wild Wing";
        FLAME_FLYER = 8, "Flame Flyer";
        CHEEP_CHARGER = 9, "Cheep Charger";
        SUPER_BLOOPER = 10, "Super Blooper";
        PIRANHA_PROWLER = 11, "Piranha Prowler";
        TINY_TITAN = 12, "Tiny Titan";
        DAYTRIPPER = 13, "Daytripper";
        JETSETTER = 14, "Jetsetter";
        BLUE_FALCON = 15, "Blue Falcon";
        SPRINTER = 16, "Sprinter";
        HONEYCOUPE = 17, "Honeycoupe";
        STANDARD_BIKE_S = 18, "Standard Bike S";
        STANDARD_BIKE_M = 19, "Standard Bike M";
        STANDARD_BIKE_L = 20, "Standard Bike L";
        BULLET_BIKE = 21, "Bullet Bike";
        MACH_BIKE = 22, "Mach Bike";
        FLAME_RUNNER = 23, "Flame Runner";
        BIT_BIKE = 24, "Bit Bike";
        SUGARSCOOT = 25, "Sugarscoot";
        WARIO_BIKE = 26, "Wario Bike";
        QUACKER = 27, "Quacker";
        ZIP_ZIP = 28, "Zip Zip";
        SHOOTING_STAR = 29, "Shooting Star";
        MAGIKRUISER = 30, "Magikruiser";
        SNEAKSTER = 31, "Sneakster";
        SPEAR = 32, "Spear";
        JET_BUBBLE = 33, "Jet Bubble";
        DOLPHIN_DASHER = 34, "Dolphin Dasher";
        PHANTOM = 35, "Phantom";
    }
}
named! {
    /// A course, or an arena (from 32 on). A track of your own has the number of the course it stands in for.
    Course "Course" {
        MARIO_CIRCUIT = 0, "Mario Circuit";
        MOO_MOO_MEADOWS = 1, "Moo Moo Meadows";
        MUSHROOM_GORGE = 2, "Mushroom Gorge";
        GRUMBLE_VOLCANO = 3, "Grumble Volcano";
        TOADS_FACTORY = 4, "Toad's Factory";
        COCONUT_MALL = 5, "Coconut Mall";
        DK_SUMMIT = 6, "DK Summit";
        WARIOS_GOLD_MINE = 7, "Wario's Gold Mine";
        LUIGI_CIRCUIT = 8, "Luigi Circuit";
        DAISY_CIRCUIT = 9, "Daisy Circuit";
        MOONVIEW_HIGHWAY = 10, "Moonview Highway";
        MAPLE_TREEWAY = 11, "Maple Treeway";
        BOWSERS_CASTLE = 12, "Bowser's Castle";
        RAINBOW_ROAD = 13, "Rainbow Road";
        DRY_DRY_RUINS = 14, "Dry Dry Ruins";
        KOOPA_CAPE = 15, "Koopa Cape";
        GCN_PEACH_BEACH = 16, "GCN Peach Beach";
        GCN_MARIO_CIRCUIT = 17, "GCN Mario Circuit";
        GCN_WALUIGI_STADIUM = 18, "GCN Waluigi Stadium";
        GCN_DK_MOUNTAIN = 19, "GCN DK Mountain";
        DS_YOSHI_FALLS = 20, "DS Yoshi Falls";
        DS_DESERT_HILLS = 21, "DS Desert Hills";
        DS_PEACH_GARDENS = 22, "DS Peach Gardens";
        DS_DELFINO_SQUARE = 23, "DS Delfino Square";
        SNES_MARIO_CIRCUIT_3 = 24, "SNES Mario Circuit 3";
        SNES_GHOST_VALLEY_2 = 25, "SNES Ghost Valley 2";
        N64_MARIO_RACEWAY = 26, "N64 Mario Raceway";
        N64_SHERBET_LAND = 27, "N64 Sherbet Land";
        N64_BOWSERS_CASTLE = 28, "N64 Bowser's Castle";
        N64_DKS_JUNGLE_PARKWAY = 29, "N64 DK's Jungle Parkway";
        GBA_BOWSER_CASTLE_3 = 30, "GBA Bowser Castle 3";
        GBA_SHY_GUY_BEACH = 31, "GBA Shy Guy Beach";
        DELFINO_PIER = 32, "Delfino Pier";
        BLOCK_PLAZA = 33, "Block Plaza";
        CHAIN_CHOMP_WHEEL = 34, "Chain Chomp Wheel";
        FUNKY_STADIUM = 35, "Funky Stadium";
        THWOMP_DESERT = 36, "Thwomp Desert";
        GCN_COOKIE_LAND = 37, "GCN Cookie Land";
        DS_TWILIGHT_HOUSE = 38, "DS Twilight House";
        SNES_BATTLE_COURSE_4 = 39, "SNES Battle Course 4";
        GBA_BATTLE_COURSE_3 = 40, "GBA Battle Course 3";
        N64_SKYSCRAPER = 41, "N64 Skyscraper";
    }
}
named! {
    /// The kind of ground or wall something touches.
    Surface "Surface" {
        ROAD = 0, "Road";
        SLIPPERY_ROAD = 1, "Slippery road";
        LIGHT_OFF_ROAD = 2, "Light off-road";
        OFF_ROAD = 3, "Off-road";
        HEAVY_OFF_ROAD = 4, "Heavy off-road";
        ICE = 5, "Ice";
        BOOST_PANEL = 6, "Boost panel";
        BOOST_RAMP = 7, "Boost ramp";
        JUMP_PAD = 8, "Jump pad";
        ITEM_ROAD = 9, "Item road";
        SOLID_FALL = 10, "Solid fall";
        MOVING_WATER = 11, "Moving water";
        WALL = 12, "Wall";
        INVISIBLE_WALL = 13, "Invisible wall";
        ITEM_WALL = 14, "Item wall";
        WALL_2 = 15, "Wall 2";
        FALL_BOUNDARY = 16, "Fall boundary";
        CANNON = 17, "Cannon";
        RECALCULATE = 18, "Recalculate";
        HALF_PIPE_RAMP = 19, "Half-pipe ramp";
        PLAYER_WALL = 20, "Player wall";
        MOVING_ROAD = 21, "Moving road";
        STICKY_ROAD = 22, "Sticky road";
        ROAD_2 = 23, "Road 2";
        SOUND_TRIGGER = 24, "Sound trigger";
        WEAK_WALL = 25, "Weak wall";
        EFFECT_TRIGGER = 26, "Effect trigger";
        ITEM_SWITCH = 27, "Item switch";
        HALF_PIPE_WALL = 28, "Half-pipe wall";
        ROTATING_ROAD = 29, "Rotating road";
        SPECIAL_WALL = 30, "Special wall";
        INVISIBLE_WALL_2 = 31, "Invisible wall 2";
    }
}
named! {
    /// What a thing standing on the track is: its number in the track file's list of objects.
    Kind "Object" {
        INVISIBLE_BARRIER = 1, "Invisible barrier";
        OCEAN_SURFACE = 2, "Ocean surface";
        LENS_FLARE = 3, "Lens flare";
        CANAL_WAVES = 4, "Canal waves";
        RIVER_AMBIENCE = 5, "River ambience";
        WATERFALL_AMBIENCE = 6, "Waterfall ambience";
        WATER_SPLASH = 7, "Water splash";
        LAKE_AMBIENCE = 8, "Lake ambience";
        LARGE_WATERFALL_AMBIENCE = 9, "Large waterfall ambience";
        OCEAN_AMBIENCE = 10, "Ocean ambience";
        FOUNTAIN_AMBIENCE = 11, "Fountain ambience";
        VOLCANO_AMBIENCE = 12, "Volcano ambience";
        CROWD_AMBIENCE = 13, "Crowd ambience";
        WIDE_RIVER_AMBIENCE = 14, "Wide river ambience";
        FALLING_SAND_AMBIENCE = 15, "Falling sand ambience";
        LIFT_AMBIENCE = 16, "Lift ambience";
        LAVA_SPLASH = 17, "Lava splash";
        ATMOSPHERE_ENTRY = 18, "Atmosphere entry";
        FOREST_SPLASH = 19, "Forest splash";
        CPU_PATH_SWITCH = 20, "CPU path switch";
        SPECTATOR_VOICES = 21, "Spectator voices";
        SPINNING_SPIKE_MANAGER = 22, "Spinning spike manager";
        FREEZING_EFFECT = 23, "Freezing effect";
        START_LINE_PICTURE = 24, "Start line picture";
        ITEM_BOX = 101, "Item Box";
        MARKER_POLE = 102, "Marker pole";
        FLAG = 103, "Flag";
        BLENDED_FLAG = 104, "Blended flag";
        TEST_GROUND_BALL = 105, "Test ground: ball";
        TEST_GROUND_RAMP = 106, "Test ground: ramp";
        TEST_GROUND_WAVE_1 = 107, "Test ground: wave 1";
        TEST_GROUND_WAVE_2 = 108, "Test ground: wave 2";
        TEST_GROUND_WAVE_3 = 109, "Test ground: wave 3";
        TEST_GROUND_WAVE_4 = 110, "Test ground: wave 4";
        SUN = 111, "Sun";
        WOODEN_CRATE = 112, "Wooden crate";
        MOON = 113, "Moon";
        DESERT_SUN = 114, "Desert sun";
        COIN = 115, "Coin";
        METAL_CRATE = 116, "Metal crate";
        ITEM_GIVER = 117, "Item giver";
        ITEM_BOX_ON_A_SLOPE = 118, "Item box on a slope";
        COIN_STACK = 119, "Coin stack";
        FLOATING_ITEM_BOX = 201, "Floating item box";
        MUSHROOM_BALLOON = 202, "Mushroom balloon";
        STADIUM_WALL = 203, "Stadium wall";
        CAR_A1 = 204, "Car A1";
        SWOOPER = 205, "Swooper";
        SHY_GUY_SHIP = 206, "Shy Guy ship";
        BOWSER_FIREBALL = 207, "Bowser fireball";
        TRUCK = 208, "Truck";
        TRAFFIC_CAR = 209, "Traffic car";
        AIRSHIP = 210, "Airship";
        MOVING_WOODEN_CRATE = 211, "Moving wooden crate";
        MOVING_ITEM_BOX = 212, "Moving item box";
        MOVING_ITEM_BOX_ROW = 213, "Moving item box row";
        VOLCANO_FIREBALL = 214, "Volcano fireball";
        PENGUIN_SMALL = 215, "Penguin (small)";
        PENGUIN_MEDIUM = 216, "Penguin (medium)";
        PENGUIN_LARGE = 217, "Penguin (large)";
        HOT_AIR_BALLOON = 218, "Hot-air balloon";
        MOVING_THWOMP = 219, "Moving Thwomp";
        THWOMP_SHADOW_PART = 220, "Thwomp shadow part";
        PODOBOO = 221, "Podoboo";
        BOMB_CAR = 222, "Bomb car";
        BOMB_CAR_STAND_IN = 223, "Bomb car (stand-in)";
        TRAFFIC_CAR_STAND_IN = 224, "Traffic car (stand-in)";
        TRUCK_STAND_IN = 225, "Truck (stand-in)";
        WIGGLER = 226, "Wiggler";
        SEAGULL = 227, "Seagull";
        MORAY_EEL = 228, "Moray eel";
        CRAB = 229, "Crab";
        SWOOPER_STAND_IN = 230, "Swooper (stand-in)";
        CAR_A2 = 231, "Car a2";
        CAR_A3 = 232, "Car a3";
        CHAIN_CHOMP_ROUTE = 233, "Chain Chomp (route)";
        SHY_GUY_CANNONBALL = 234, "Shy Guy cannonball";
        CHAIN_CHOMP_TETHERED = 235, "Chain Chomp (tethered)";
        PASSING_CRUISE_SHIP = 236, "Passing cruise ship";
        BIRD = 237, "Bird";
        SWINGING_ITEM_BOX = 238, "Swinging item box";
        CHAIN_CHOMP_UPPER = 239, "Chain Chomp (upper)";
        GIANT_WIGGLER = 240, "Giant Wiggler";
        CASTLE_THWOMP = 241, "Castle Thwomp";
        GIANT_WIGGLER_HEAD = 242, "Giant Wiggler head";
        BOMB_CAR_B = 243, "Bomb car B";
        NOTHING = 301, "Nothing";
        GREEN_PIPE = 302, "Green pipe";
        CASTLE_TREE = 303, "Castle tree";
        CASTLE_TREE_SOLID = 304, "Castle tree (solid)";
        CASTLE_TREE_B = 305, "Castle tree B";
        CASTLE_FLOWER = 306, "Castle flower";
        CIRCUIT_TREE = 307, "Circuit tree";
        CIRCUIT_TREE_SOLID = 308, "Circuit tree (solid)";
        JUNGLE_TREE_A = 309, "Jungle tree A";
        JUNGLE_TREE_B = 310, "Jungle tree B";
        BEACH_TREE = 311, "Beach tree";
        BEACH_TREE_SOLID = 312, "Beach tree (solid)";
        TEST_MII_A = 313, "Test Mii A";
        TEST_MII_B = 314, "Test Mii B";
        TEST_MII_C = 315, "Test Mii C";
        GHOST_VALLEY_BLOCK = 316, "Ghost Valley block";
        STADIUM_ARROW = 317, "Stadium arrow";
        STADIUM_SCREEN = 318, "Stadium screen";
        PIPE_WALUIGI_STADIUM = 319, "Pipe (Waluigi Stadium)";
        RACEWAY_SIGN = 320, "Raceway sign";
        FOUNTAIN_PEACH_BEACH = 321, "Fountain (Peach Beach)";
        MUSHROOM_TREE_A = 322, "Mushroom tree A";
        MUSHROOM_TREE_B = 323, "Mushroom tree B";
        TRAFFIC_CONE = 324, "Traffic cone";
        PALM_TREE = 325, "Palm tree";
        BEACH_UMBRELLA = 326, "Beach umbrella";
        CRUISE_SHIP = 327, "Cruise ship";
        LIFT_PLATFORM = 328, "Lift platform";
        SHY_GUY_SPECTATOR = 329, "Shy Guy spectator";
        SHY_GUY_TREE = 330, "Shy Guy tree";
        BULLET_BILL_FACE = 331, "Bullet Bill face";
        CHIMNEY_SMOKE = 332, "Chimney smoke";
        MII_SCENERY_1 = 333, "Mii scenery 1";
        MII_SCENERY_2 = 334, "Mii scenery 2";
        MII_SCENERY_3 = 335, "Mii scenery 3";
        GARDEN_TREE = 336, "Garden tree";
        GARDEN_TREE_SOLID = 337, "Garden tree (solid)";
        FLAG_A1 = 338, "Flag A1";
        FLAG_A2 = 339, "Flag A2";
        FLAG_B1 = 340, "Flag B1";
        FLAG_B2 = 341, "Flag B2";
        FLAG_A3 = 342, "Flag A3";
        JUNGLE_TREE_A_N64 = 343, "Jungle tree A (N64)";
        JUNGLE_TREE_A_SOLID = 344, "Jungle tree A (solid)";
        JUNGLE_TREE_B_N64 = 345, "Jungle tree B (N64)";
        JUNGLE_TREE_B_SOLID = 346, "Jungle tree B (solid)";
        TOWN_TREE_SOLID = 347, "Town tree (solid)";
        PISTON = 348, "Piston";
        OIL_SPILL = 349, "Oil spill";
        JUNGLE_LOG = 350, "Jungle log";
        JUNGLE_ROPE = 351, "Jungle rope";
        MII_BALLOON = 352, "Mii balloon";
        WINDMILL = 353, "Windmill";
        THWOMP = 354, "Thwomp";
        TOWN_TREE = 355, "Town tree";
        TOLL_GATE = 356, "Toll gate";
        PIANTA_SPECTATOR = 357, "Pianta spectator";
        MII_STATUE_MARIO = 358, "Mii statue: Mario";
        MII_SHOP_SIGN_1 = 359, "Mii shop sign 1";
        MII_SHOP_SIGN_2 = 360, "Mii shop sign 2";
        MII_SHOP_SIGN_3 = 361, "Mii shop sign 3";
        FIREWORKS = 362, "Fireworks";
        MII_POSTER = 363, "Mii poster";
        DK_SUMMIT_MII_SIGN = 364, "DK Summit Mii sign";
        LIGHTHOUSE = 365, "Lighthouse";
        ROTATING_UMBRELLA = 366, "Rotating umbrella";
        GHOST_VALLEY_BLOCK_B = 367, "Ghost Valley block B";
        GHOST_VALLEY_BLOCK_C = 368, "Ghost Valley block C";
        BOWSER_STATUE = 369, "Bowser statue";
        CHEEP_CHEEP = 370, "Cheep Cheep";
        MISSION_STAND_1 = 371, "Mission stand 1";
        MISSION_STAND_2 = 372, "Mission stand 2";
        BLOWING_LEAVES = 373, "Blowing leaves";
        LEAF_PILE = 374, "Leaf pile";
        EARTH_RING = 375, "Earth ring";
        SPACE_SUN = 376, "Space sun";
        BLACK_HOLE = 377, "Black hole";
        STAR_RING = 378, "Star ring";
        JUMP_SIGN = 379, "Jump sign";
        MII_STATUE_LUIGI = 380, "Mii statue: Luigi";
        MII_STATUE_DAISY = 381, "Mii statue: Daisy";
        MII_SPHINX_1 = 382, "Mii sphinx 1";
        MII_SPHINX_2 = 383, "Mii sphinx 2";
        FLAG_A5 = 384, "Flag A5";
        CAR_B = 385, "Car B";
        FLAG_A4 = 386, "Flag A4";
        STEAM = 387, "Steam";
        ALARM = 388, "Alarm";
        PIANTA_CROWD = 389, "Pianta crowd";
        MII_STATUE_LUIGI_B = 390, "Mii statue: Luigi B";
        MII_STATUE_DAISY_B = 391, "Mii statue: Daisy B";
        MII_STATUE_PEACH = 392, "Mii statue: Peach";
        HANGING_LAUNDRY = 393, "Hanging laundry";
        VIDEO_SCREEN = 394, "Video screen";
        BOWSER_FIGURE_N64 = 395, "Bowser figure (N64)";
        BOO = 396, "Boo";
        MII_STATUE_DONKEY_KONG = 397, "Mii statue: Donkey Kong";
        MII_BILLBOARD = 398, "Mii billboard";
        BACKGROUND_GHOSTS = 399, "Background ghosts";
        GOOMBA = 401, "Goomba";
        MONTY_MOLE = 402, "Monty Mole";
        COW = 403, "Cow";
        PIRANHA_PLANT = 404, "Piranha Plant";
        STADIUM_FIRE_BAR = 405, "Stadium fire bar";
        CHAIN_CHOMP = 406, "Chain Chomp";
        CATAQUACK = 407, "Cataquack";
        ROLLING_BOULDER = 408, "Rolling boulder";
        POKEY = 409, "Pokey";
        MONTY_MOLE_ALTERNATE = 410, "Monty Mole (alternate)";
        MINE_CART = 411, "Mine Cart";
        SHY_GUY = 412, "Shy Guy";
        CRUSHER = 413, "Crusher";
        CRUSHER_BASE = 414, "Crusher base";
        POST = 415, "Post";
        MOLE_TUNNEL = 416, "Mole tunnel";
        STADIUM_FIRE_RING = 417, "Stadium fire ring";
        PIPE_PIRANHA_PLANT = 418, "Pipe Piranha Plant";
        SPINNING_SPIKE = 419, "Spinning spike";
        FIRE_SNAKE = 420, "Fire Snake";
        CASTLE_FIRE_BAR = 421, "Castle fire bar";
        PROPELLER = 422, "Propeller";
        RUINS_PILLAR_BASE = 423, "Ruins pillar base";
        FIRE_SNAKE_VOLCANO = 424, "Fire Snake (volcano)";
        BONE_BALL = 425, "Bone ball";
        SMALL_PIRANHA_PLANT = 426, "Small Piranha Plant";
        GIANT_POKEY = 427, "Giant Pokey";
        GIANT_POKEY_ALTERNATE = 428, "Giant Pokey (alternate)";
        MOVING_MUSHROOM = 501, "Moving mushroom";
        BENDING_MUSHROOM = 502, "Bending mushroom";
        COLLAPSING_ROCK = 503, "Collapsing rock";
        BULLDOZER_LEFT = 504, "Bulldozer (left)";
        BULLDOZER_RIGHT = 505, "Bulldozer (right)";
        MUSHROOM_PLATFORM = 506, "Mushroom platform";
        CRANE = 507, "Crane";
        FALLING_ROAD_PIECE = 508, "Falling road piece";
        LAVA_GEYSER = 509, "Lava geyser";
        TWISTING_ROAD = 510, "Twisting road";
        TOWN_BRIDGE = 511, "Town bridge";
        JUNGLE_BOAT = 512, "Jungle boat";
        MUSHROOM_STEM = 513, "Mushroom stem";
        SUSPENSION_BRIDGE = 514, "Suspension bridge";
        FLAME_EFFECT = 515, "Flame effect";
        AURORA = 516, "Aurora";
        CANAL_FENCE = 517, "Canal fence";
        CASINO_WHEEL = 518, "Casino wheel";
        BOSS_ARENA_FLOOR = 519, "Boss arena floor";
        FALLING_PILLAR = 520, "Falling pillar";
        SAND_CONE = 521, "Sand cone";
        CANAL_BRIDGE = 522, "Canal bridge";
        GONDOLA = 523, "Gondola";
        QUICKSAND = 524, "Quicksand";
        BLOCK_PLAZA_BLOCK = 525, "Block Plaza block";
        NET = 526, "Net";
        MISSION_JUMP_RAMP = 527, "Mission jump ramp";
        MISSION_STAR_GATE = 528, "Mission star gate";
        MISSION_RING = 529, "Mission ring";
        LAVA_GEYSER_TIMED = 530, "Lava geyser (timed)";
        MISSION_JUMP_RAMP_SMALL = 531, "Mission jump ramp (small)";
        METEOR_A = 532, "Meteor A";
        METEOR_B = 533, "Meteor B";
        LAVA_GEYSER_BIG = 534, "Lava geyser (big)";
        SMALL_JUMP_RAMP = 535, "Small jump ramp";
        HALF_PIPE = 536, "Half-pipe";
        MOVING_COLLISION = 537, "Moving collision";
        MISSION_JUMP_RAMP_SMALL_B = 538, "Mission jump ramp (small B)";
        MISSION_JUMP_RAMP_B = 539, "Mission jump ramp B";
        JUNGLE_CANNON = 601, "Jungle cannon";
        CONVEYOR_BELT = 602, "Conveyor belt";
        CROSSING_CONVEYORS = 603, "Crossing conveyors";
        CURVED_CONVEYOR_A = 604, "Curved conveyor A";
        CURVED_CONVEYOR_B = 605, "Curved conveyor B";
        ESCALATOR = 606, "Escalator";
        MOUNTAIN_CANNON = 607, "Mountain cannon";
        ESCALATOR_GROUP = 608, "Escalator group";
        TREE_CANNON = 609, "Tree cannon";
        CROWD_B = 701, "Crowd B";
        CROWD_C = 702, "Crowd C";
        TORCH = 703, "Torch";
        CHIMNEY_SMOKE_WHITE = 704, "Chimney smoke (white)";
        MISSION_STAND = 705, "Mission stand";
        STADIUM_MONITOR = 706, "Stadium monitor";
        CROWD_A = 707, "Crowd A";
        FLAG_B3 = 708, "Flag B3";
        SEARCHLIGHT = 709, "Searchlight";
        CROWD_D = 710, "Crowd D";
        FLAG_B4 = 711, "Flag B4";
        CROWD_E = 712, "Crowd E";
        PIANTA_CROWD_LARGE = 713, "Pianta crowd (large)";
        CROWD_F = 714, "Crowd F";
        WATERFALL_A = 715, "Waterfall A";
        WATERFALL_B = 716, "Waterfall B";
        WATERFALL_C = 717, "Waterfall C";
        VOLCANO_SMOKE = 718, "Volcano smoke";
        MOONVIEW_MII_SIGN = 719, "Moonview Mii sign";
        CAMERA_FLASHES_L = 720, "Camera flashes L";
        CAMERA_FLASHES_DK_SUMMIT = 721, "Camera flashes (DK Summit)";
        CAMERA_FLASHES_WALUIGI_STADIUM = 722, "Camera flashes (Waluigi Stadium)";
        CAMERA_FLASHES_MARIO_RACEWAY = 723, "Camera flashes (Mario Raceway)";
        CAMERA_FLASHES_FUNKY_STADIUM = 724, "Camera flashes (Funky Stadium)";
        MII_SIGN_KOOPA = 725, "Mii sign: Koopa";
        MORAY_EEL_PIPE = 726, "Moray eel pipe";
        SPOTLIGHT = 727, "Spotlight";
        FILM_EFFECT = 728, "Film effect";
        WATERFALL_MOONVIEW_HIGHWAY = 729, "Waterfall (Moonview Highway)";
        WATERFALL_YOSHI_FALLS = 730, "Waterfall (Yoshi Falls)";
        OPENING_FLYOVER_REFEREE = 731, "Opening flyover referee";
        CROWD_A_CEREMONY = 732, "Crowd A (ceremony)";
        PIANTA_CROWD_INTRO = 733, "Pianta crowd (intro)";
        LAVA_WATERFALL = 734, "Lava waterfall";
        MII_STATUE_MARIO_B = 735, "Mii statue: Mario B";
        MOONVIEW_MII_BILLBOARD = 736, "Moonview Mii billboard";
        MII_STATUE_LUIGI_C = 737, "Mii statue: Luigi C";
        MII_SIGN_WARIO = 738, "Mii sign: Wario";
        MII_STATUE_BABY_LUIGI = 739, "Mii statue: Baby Luigi";
        MII_STATUE_BABY_DAISY = 740, "Mii statue: Baby Daisy";
        CONFETTI = 741, "Confetti";
        CRESCENT_MOON = 742, "Crescent moon";
        MII_SIGN_TOAD = 743, "Mii sign: Toad";
        DAISY_CIRCUIT_MII_1 = 744, "Daisy Circuit Mii 1";
        DAISY_CIRCUIT_MII_2 = 745, "Daisy Circuit Mii 2";
        DAISY_CIRCUIT_MII_3 = 746, "Daisy Circuit Mii 3";
        NOKI_SPECTATOR_A = 747, "Noki spectator A";
        NOKI_SPECTATOR_B = 748, "Noki spectator B";
        FALLING_LEAVES = 749, "Falling leaves";
        FIRE_PARTICLES = 750, "Fire particles";
        FALLING_SNOW = 751, "Falling snow";
        MISSION_START_SIGN = 752, "Mission start sign";
        RISING_LEAVES = 753, "Rising leaves";
        MISSION_JUMP_SIGN_YELLOW = 754, "Mission jump sign (yellow)";
        JUNGLE_WATERFALL = 755, "Jungle waterfall";
    }
}
named! {
    /// A sound of the game. Every sound has a name inside the game too: [`Sound::named`] finds it by that.
    Sound "Sound" {
        PAGE_NEXT = 5, "Turning a page";
        PAGE_BACK = 6, "Turning a page back";
        CHOOSE = 8, "Pressing a button of a menu";
        MOVE = 7, "Moving on to a button of a menu";
        REJECT = 243, "Not allowed";
        COUNTDOWN = 214, "Three, two, one";
        GO = 215, "The start signal";
        LAP = 218, "A new lap";
        GOAL = 219, "Over the finishing line";
        ROULETTE = 226, "The items spinning";
        ITEM = 227, "An item has been drawn";
        MISS = 228, "No item";
        PLACE_UP = 229, "Overtaking someone";
        PLACE_DOWN = 230, "Being overtaken";
        POINT_RED = 231, "A point for the red team";
        POINT_BLUE = 232, "A point for the blue team";
        POINT_LOST = 233, "A point lost";
        LAST_SECONDS = 236, "The last seconds of a battle";
        TIME_UP = 237, "The end of a battle";
        ALARM = 280, "Something is coming";
        LIGHTNING = 278, "Lightning";
        BULLET_BILL = 282, "Becoming a Bullet Bill";
        POW = 287, "The POW block striking";
        THUNDER_CLOUD = 288, "A thunder cloud appears";
        BLOOPER = 293, "A blooper appears";
        INK = 295, "Ink";
        RESCUE = 416, "Lakitu fishing someone out";
        WRONG_WAY = 415, "Wrong way";
    }
}
named! {
    /// A song. Each course's has a slow and a fast version: [`Song::of`].
    Song "Song" {
        RESULTS = 3, "Rankings";
        BOSS = 201, "Boss";
        AWARDS = 202, "Awards";
        GALLERY = 207, "Gallery";
    }
}
/// The slow version of the song of each course and arena; the fast one is the next number.
pub(crate) const SONGS: [u8; 42] = [125, 119, 121, 139, 123, 127, 129, 131, 117, 135, 141, 143, 145, 147, 137, 133, 165, 167, 169, 171, 173, 177, 179, 175, 153, 151, 159, 157, 163, 161, 155, 149, 181, 183, 187, 185, 189, 191, 193, 195, 197, 199];
