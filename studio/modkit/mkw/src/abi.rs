//! What the resident code, a compiled set of mods and the studio agree on. All numbers are big-endian words.

pub const ABI: u32 = 2;
pub const MAGIC_RUNTIME: u32 = 0x4D4B_5254;
pub const MAGIC_IMAGE: u32 = 0x4D4B_494D;
pub const MAGIC_CONTROL: u32 = 0x4D4B_4354;
pub const MAGIC_CRASH: u32 = 0x4D4B_4352;

// Places inside the memory area, counted from its start, which is a multiple of 0x10000.
pub const CODE: u32 = 0;
pub const CODE_SIZE: u32 = 0x1_0000;
pub const CONTROL: u32 = 0x1_0000;
pub const LOG: u32 = 0x1_1000;
pub const LOG_SIZE: u32 = 0x4000;
pub const CRASH: u32 = 0x1_5000;
/// How the race stands, written every frame for the studio: eight words, then sixteen for each of twelve racers.
pub const TELEMETRY: u32 = 0x1_6000;
pub const MAGIC_TELEMETRY: u32 = 0x4D4B_544D;
/// What `watch!` showed in the last frame, for the studio: its length, then lines of a name, a tab and a value.
pub const WATCHES: u32 = 0x1_8000;
pub const WATCHES_SIZE: u32 = 0x4000;
pub const STATE: u32 = 0x2_0000;
pub const STATE_SIZE: u32 = 0x2_0000;
/// The stack of the mods: below `TRAP` spare room for the handlers, above it the part that may be used.
pub const STACK: u32 = 0x4_0000;
pub const TRAP: u32 = 0x5_0000;
pub const TRAP_SIZE: u32 = 0x7F00;
pub const STACK_END: u32 = 0x7_0000;
pub const HEAP: u32 = 0x7_0000;
pub const HEAP_SIZE: u32 = 0x4_0000;
pub const IMAGE: u32 = 0xB_0000;
pub const IMAGE_SIZE: u32 = 0x6_0000;
/// Where new code is put while the old one still runs.
pub const STAGE: u32 = 0x11_0000;
pub const AREA_SIZE: u32 = 0x17_0000;

// Words of the control block.
pub mod ctl {
    pub const MAGIC: u32 = 0;
    pub const ABI: u32 = 1;
    /// Counts frames, so the studio can tell a running game from a hung one.
    pub const FRAMES: u32 = 2;
    pub const REGION: u32 = 3;
    pub const COMMAND_SEQ: u32 = 4;
    pub const COMMAND: u32 = 5;
    /// Eight words.
    pub const ARGS: u32 = 6;
    pub const COMMAND_DONE: u32 = 14;
    pub const COMMAND_RESULT: u32 = 15;
    pub const LOAD_SEQ: u32 = 16;
    pub const LOAD_SIZE: u32 = 17;
    pub const LOAD_SUM: u32 = 18;
    pub const LOADED_SEQ: u32 = 19;
    pub const LOADED_RESULT: u32 = 20;
    pub const FROZEN: u32 = 21;
    pub const MODS: u32 = 22;
    pub const LOG_WRITTEN: u32 = 23;
    pub const CRASHES: u32 = 24;
    /// Time budget of one call into a mod, in milliseconds.
    pub const BUDGET: u32 = 25;
    /// Frames since the start, not counting those the game was paused.
    pub const CLOCK: u32 = 26;
    pub const WORDS: u32 = 32;
    /// From here on, one entry per mod.
    pub const TABLE: u32 = 0x100;
    pub const ENTRY_SIZE: u32 = 64;
    pub const NAME_SIZE: u32 = 48;
    pub const MAX_MODS: u32 = 32;
}
/// Commands the studio gives through the control block.
pub mod command {
    pub const FREEZE: u32 = 1;
    pub const STEP: u32 = 2;
    pub const SLOW: u32 = 3;
    pub const PLACE: u32 = 4;
    pub const ITEM: u32 = 5;
    pub const LAPS: u32 = 6;
    pub const PLACE_CHECKPOINT: u32 = 7;
    pub const SET_LAP: u32 = 8;
    pub const EFFECT: u32 = 9;
}
/// The crash record: byte offsets.
pub mod crash {
    pub const MAGIC: u32 = 0;
    pub const SEQ: u32 = 4;
    pub const KIND: u32 = 8;
    pub const MOD: u32 = 12;
    pub const EXCEPTION: u32 = 16;
    pub const PC: u32 = 20;
    pub const LR: u32 = 24;
    pub const DSISR: u32 = 28;
    pub const DAR: u32 = 32;
    pub const LINE: u32 = 36;
    pub const NAME: u32 = 40;
    pub const MESSAGE: u32 = 88;
    pub const MESSAGE_SIZE: u32 = 256;
    pub const FILE: u32 = 344;
    pub const FILE_SIZE: u32 = 128;
    pub const GPR: u32 = 472;
    pub const TRACE: u32 = 600;
    pub const TRACE_COUNT: u32 = 32;
    pub const SIZE: u32 = 728;

    pub const PANIC: u32 = 1;
    pub const EXCEPTION_IN_MOD: u32 = 2;
    pub const TOO_SLOW: u32 = 3;
    pub const STACK: u32 = 4;
    pub const GAME: u32 = 5;
}

/// Every register at a hook, for [`raw::hook`](crate::raw::hook).
#[repr(C)]
pub struct Regs {
    /// r0 to r31. r1 is the stack pointer and can't be changed.
    pub r: [u32; 32],
    pub lr: u32,
    pub cr: u32,
    pub ctr: u32,
    pub xer: u32,
    /// f0 to f13.
    pub f: [f64; 14],
    /// Set to leave the function at once, without the hooked instruction. Only for a hook on a function's first instruction.
    pub skip: u32,
}

pub type HookFn = extern "C" fn(*mut Regs, u32);

/// What the resident code gives to the mods.
#[repr(C)]
pub struct Env {
    pub abi: u32,
    pub base: u32,
    /// Runs `f(arg)` as mod `id`, so that a fault in it ends only that mod. Returns 0 when it ran through.
    pub guard: extern "C" fn(id: u32, f: extern "C" fn(*mut u8), arg: *mut u8) -> u32,
    pub fail: extern "C" fn(message: *const u8, len: u32, file: *const u8, file_len: u32, line: u32) -> !,
    pub log: extern "C" fn(text: *const u8, len: u32),
    pub hook: extern "C" fn(at: u32, f: HookFn, user: u32) -> u32,
    pub unhook: extern "C" fn(at: u32),
    pub announce: extern "C" fn(id: u32, name: *const u8, len: u32),
    /// The mod that is running; [`ctl::MAX_MODS`] is the library.
    pub who: extern "C" fn() -> u32,
    /// Stops (0) or starts (1) the time a call may take.
    pub clock: extern "C" fn(on: u32),
}

/// The start of a compiled set of mods.
#[repr(C)]
pub struct Image {
    pub magic: u32,
    pub abi: u32,
    pub init: extern "C" fn(*const Env),
    pub frame: extern "C" fn(),
    pub unload: extern "C" fn(),
}
