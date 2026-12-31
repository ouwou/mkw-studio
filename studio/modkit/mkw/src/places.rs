//! Where things are in each version of the game. Each place was found in one version and matched to the others
//! by the code around it, or by the code that refers to it.

/// 0 American, 1 European, 2 Japanese.
pub fn region() -> usize {
    match unsafe { (0x8000_0003 as *const u8).read_volatile() } { b'P' => 1, b'J' => 2, _ => 0 }
}
macro_rules! places { ($($(#[$m:meta])* $name:ident = [$e:expr, $p:expr, $j:expr];)*) => { $( $(#[$m])* pub fn $name() -> u32 { [$e, $p, $j][region()] } )* } }
places! {
    // functions of the console's libraries
    dvd_open = [0x8015_E21C, 0x8015_E2BC, 0x8015_E1DC];
    dvd_read = [0x8015_E794, 0x8015_E834, 0x8015_E754];
    dc_invalidate = [0x801A_1560, 0x801A_1600, 0x801A_1520];
    dc_flush = [0x801A_158C, 0x801A_162C, 0x801A_154C];
    ic_invalidate = [0x801A_1670, 0x801A_1710, 0x801A_1630];
    copy_display = [0x8016_FB98, 0x8016_FC38, 0x8016_FB58];
    set_error_handler = [0x801A_26EC, 0x801A_278C, 0x801A_26AC];
    create_alarm = [0x801A_0570, 0x801A_0610, 0x801A_0530];
    set_alarm = [0x801A_07D0, 0x801A_0870, 0x801A_0790];
    cancel_alarm = [0x801A_08C4, 0x801A_0964, 0x801A_0884];
    fatal = [0x801A_4E24, 0x801A_4EC4, 0x801A_4DE4];
    mem2_end = [0x801A_100C, 0x801A_10AC, 0x801A_0FCC];
    // pointers to the game's managers
    race_data = [0x809B_8F68, 0x809B_D728, 0x809B_C788];
    race_info = [0x809B_8F70, 0x809B_D730, 0x809B_C790];
    karts = [0x809B_D110, 0x809C_18F8, 0x809C_0958];
    object_manager = [0x809B_FAF0, 0x809C_4330, 0x809C_3390];
    pads = [0x809B_8F4C, 0x809B_D70C, 0x809B_C76C];
}
places! {
    item_manager = [0x809B_EE20, 0x809C_3618, 0x809C_2678];
}
places! {
    system = [0x8038_1C80, 0x8038_6000, 0x8038_5980];
    section_manager = [0x809B_D508, 0x809C_1E38, 0x809C_0E98];
}
places! {
    // the game's own functions
    activate_mushroom = [0x8057_8B74, 0x8057_F3D8, 0x8057_ED58];
    activate_star = [0x8057_9A04, 0x8058_0268, 0x8057_FBE8];
    activate_mega = [0x8057_A2B0, 0x8058_0B14, 0x8058_0494];
    apply_ink = [0x8057_B1F4, 0x8058_1A58, 0x8058_13D8];
    start_boost = [0x8057_B8C8, 0x8058_212C, 0x8058_1AAC];
    set_damage = [0x8056_325C, 0x8056_75DC, 0x8056_6F5C];
    activate_oob = [0x8056_ECB0, 0x8057_3B00, 0x8057_3480];
    spawn_item = [0x8078_CDF8, 0x8079_5E04, 0x8079_5470];
    item_collision = [0x8079_5E24, 0x8079_EE30, 0x8079_E49C];
    update_checkpoint = [0x8053_02B0, 0x8053_4DF8, 0x8053_4778];
    set_physics = [0x8057_D820, 0x8058_4044, 0x8058_39C4];
    end_race = [0x8052_FCAC, 0x8053_47F4, 0x8053_4174];
    play_sound = [0x8070_CC04, 0x8071_46A8, 0x8071_3D14];
    stop_sound = [0x8070_DB40, 0x8071_55E4, 0x8071_4C50];
    music_play = [0x806F_3BC0, 0x806F_8B7C, 0x806F_81E8];
    music_stop = [0x806F_4108, 0x806F_90C4, 0x806F_8730];
    archive_get_file = [0x8053_BCC0, 0x8054_11FC, 0x8054_0B7C];
    course_collide = [0x8078_64F4, 0x8078_F500, 0x8078_EB6C];
    camera_matrix = [0x8021_46D0, 0x8021_4770, 0x8021_4690];
    set_fog = [0x8017_222C, 0x8017_22CC, 0x8017_21EC];
    load_light = [0x8017_0280, 0x8017_0320, 0x8017_0240];
    // a kart about to follow its controls, and an item about to land in a hand
    follow_controls = [0x8058_E058, 0x8059_487C, 0x8059_41FC];
    // a race has drawn the world for one player and goes on to what lies over it
    world_drawn = [0x805A_929C, 0x805B_41C4, 0x805B_3B44];
    set_item = [0x807A_DEE0, 0x807B_C940, 0x807B_BFAC];
    activate_bullet = [0x8057_F088, 0x8058_58AC, 0x8058_522C];
    shrink = [0x8057_9F14, 0x8058_0778, 0x8058_00F8];
    remove_item = [0x8079_DC08, 0x807A_6C14, 0x807A_6280];
    // the console's own files, beside the game's save
    nand_create = [0x8019_B39C, 0x8019_B43C, 0x8019_B35C];
    nand_open = [0x8019_C760, 0x8019_C800, 0x8019_C720];
    nand_close = [0x8019_C9E0, 0x8019_CA80, 0x8019_C9A0];
    nand_read = [0x8019_B704, 0x8019_B7A4, 0x8019_B6C4];
    nand_write = [0x8019_B7E4, 0x8019_B884, 0x8019_B7A4];
    nand_length = [0x8019_BEAC, 0x8019_BF4C, 0x8019_BE6C];
}
places! {
    archive_manager = [0x809B_8F78, 0x809B_D738, 0x809B_C798];
    music_player = [0x809B_DB60, 0x809C_2328, 0x809C_1388];
    course_manager = [0x809B_E74C, 0x809C_2F44, 0x809C_1FA4];
    sound_player = [0x809B_DC10, 0x809C_2850, 0x809C_18B0];
}
