//! A game that nobody sees: Dolphin on a hidden desktop with a pretend controller, pictures of the screen, and a look into the race.
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}};
use std::time::{Duration, Instant, SystemTime};

use windows::{Win32::{Foundation::{CloseHandle, HANDLE}, System::{Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory}, JobObjects::*, Memory::{MEM_COMMIT, MEM_MAPPED, MEMORY_BASIC_INFORMATION, VirtualQueryEx}, StationsAndDesktops::*, Threading::*}}, core::{HSTRING, PCWSTR, PWSTR}};
type Res<T> = Result<T, String>;
/// Buttons of a GameCube controller as the pretend one sends them.
pub const BUTTONS: [(&str, usize, u8); 13] = [("A", 1, 0x40), ("B", 1, 0x20), ("X", 1, 0x80), ("Y", 1, 0x10), ("L", 1, 0x04), ("R", 1, 0x08), ("Z", 1, 0x02), ("Start", 0, 0x08), ("Picture", 0, 0x01), ("Up", 0, 0x10), ("Right", 0, 0x20), ("Down", 0, 0x40), ("Left", 0, 0x80)];
#[derive(Default, Clone, Copy)]
struct Pad { on: [u8; 2], stick: [f32; 2] }
fn crc(b: &[u8]) -> u32 { !b.iter().fold(!0u32, |mut c, x| { c ^= *x as u32; for _ in 0..8 { c = c >> 1 ^ if c & 1 > 0 { 0xEDB8_8320 } else { 0 }; } c }) }
fn packet(kind: u32, body: &[u8]) -> Vec<u8> { let mut p = b"DSUS".to_vec(); p.extend(1001u16.to_le_bytes()); p.extend((body.len() as u16 + 4).to_le_bytes()); p.extend([0; 4]); p.extend(77u32.to_le_bytes()); p.extend(kind.to_le_bytes()); p.extend(body); let c = crc(&p); p[8..12].copy_from_slice(&c.to_le_bytes()); p }
fn info(s: u8) -> Vec<u8> { vec![s, if s < 4 { 2 } else { 0 }, 2, 1, 1, 2, 3, 4, 5, 6 + s, 5] }
/// This PC's own addresses besides 127.0.0.1.
fn own_addresses() -> Vec<IpAddr> { let n = std::env::var("COMPUTERNAME").unwrap_or_default(); let mut l: Vec<IpAddr> = (n.as_str(), 0).to_socket_addrs().into_iter().flatten().map(|a| a.ip()).filter(|a| matches!(a, IpAddr::V4(v) if !v.is_link_local() && !v.is_loopback())).collect(); l.dedup(); l }
/// The pretend controller. Dolphin finds it at 127.0.0.1; some VPNs keep a program from reaching that, so after a few silent seconds
/// it also answers on the PC's own addresses, but only to this PC.
fn serve(first: UdpSocket, others: Vec<SocketAddr>, pad: Arc<Mutex<[Pad; 4]>>, stop: Arc<AtomicBool>, met: Arc<AtomicBool>) {
    _ = first.set_nonblocking(true); let begin = Instant::now(); let mut l = vec![first]; let mut more = Some(others); let mut who: HashMap<(usize, SocketAddr), (Instant, usize)> = HashMap::new(); let (mut n, mut b) = (0u32, [0u8; 1024]);
    while !stop.load(Relaxed) {
        if !met.load(Relaxed) && begin.elapsed().as_secs() >= 3 && let Some(m) = more.take() { l.extend(m.into_iter().filter_map(|a| UdpSocket::bind(a).ok()).filter(|u| u.set_nonblocking(true).is_ok())); }
        for (k, u) in l.iter().enumerate() { let here = u.local_addr().map(|a| a.ip()).ok(); for _ in 0..32 {
            let Ok((len, a)) = u.recv_from(&mut b) else { break }; if len < 20 || !(a.ip().is_loopback() || Some(a.ip()) == here) { continue; }
            match u32::from_le_bytes(b[16..20].try_into().unwrap()) {
                0x10_0000 => { _ = u.send_to(&packet(0x10_0000, &[0xE9, 3, 0, 0]), a); }
                0x10_0001 if len >= 24 => { for s in b[24..len].iter().take(u32::from_le_bytes(b[20..24].try_into().unwrap()) as usize) { let mut x = info(*s); x.push(0); _ = u.send_to(&packet(0x10_0001, &x), a); } }
                0x10_0002 => { met.store(true, Relaxed); who.insert((k, a), (Instant::now(), if len > 21 && b[20] & 1 > 0 { b[21] as usize } else { 0 })); } _ => {} }
        } }
        let all = *pad.lock().unwrap(); let ax = |v: f32| (128. + 127. * v).clamp(0., 255.) as u8;
        for (i, Pad { on, stick: st }) in all.into_iter().enumerate() { let mut x = info(i as u8); x.push(1); x.extend(n.to_le_bytes()); x.extend([on[0], on[1], 0, 0, ax(st[0]), ax(st[1]), 128, 128]);
        for m in [0x80, 0x40, 0x20, 0x10] { x.push(if on[0] & m > 0 { 255 } else { 0 }); } for m in [0x80, 0x40, 0x20, 0x10, 8, 4, 2, 1] { x.push(if on[1] & m > 0 { 255 } else { 0 }); }
        x.extend([0; 12]); x.extend((SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64)).to_le_bytes()); x.extend([0; 24]); let p = packet(0x10_0002, &x);
        // Dolphin listens for each controller by itself and takes whatever comes as that one's
        for ((k, a), (t, slot)) in &who { if *slot == i && t.elapsed().as_secs() < 8 { _ = l[*k].send_to(&p, a); } } } n = n.wrapping_add(1);
        std::thread::sleep(Duration::from_millis(8));
    }
}
const FRAME: usize = 608 * 456 * 2;
/// One part of a menu as it stands on the screen: its layout, and the corners of every pane. The middle of the screen is 0, 0.
#[derive(Clone, Debug)]
pub struct Shown { pub layout: String, pub panes: Vec<(String, [[f32; 2]; 4])> }
#[derive(serde::Serialize, Clone, Debug)]
pub struct Racer { /** At this console, not the computer. */ pub person: bool, pub place: u8, pub progress: f32, pub lap: u16, pub at: [f32; 3], pub speed: f32, /** What it holds: the item's number, and how many of it. */ pub item: Option<(u32, u32)> }
#[derive(serde::Serialize, Clone, Debug)]
pub struct State { pub race: bool, /** Seconds since the start signal, below zero in the countdown. */ pub time: f32, pub racers: Vec<Racer> }
pub struct Drive { proc: HANDLE, job: HANDLE, desk: HDESK, pad: Arc<Mutex<[Pad; 4]>>, stop: Arc<AtomicBool>, met: Arc<AtomicBool>, user: PathBuf, m1: u64, m2: u64, pub started: Instant, /** Where player 1 has been since the start signal: seconds and place. */ pub trail: Vec<(f32, [f32; 3])>, was: HashMap<usize, ([f32; 3], f32)>, snapped: Option<Instant>, /** A license is chosen: most menus show its Mii and crash without one. */ pub licensed: bool, /** Mods in Rust that run in this game. */ pub code: Option<crate::code::Running> }
// only ever used from one thread at a time
unsafe impl Send for Drive {}
impl Drive {
    /// Starts Dolphin where nobody sees it. `user` is a folder of its own for settings and saves.
    pub fn start(dolphin: &Path, file: &Path, user: &Path, live: Option<u32>) -> Res<Self> {
        let conf = user.join("Config"); std::fs::create_dir_all(&conf).map_err(|e| e.to_string())?;
        // without this Dolphin gives 0 for a bad address and says nothing, and a mod's mistake stays hidden
        let built = crate::code::of(file); let own = user.join("GameSettings"); std::fs::create_dir_all(&own).map_err(|e| e.to_string())?; for r in crate::play::REGIONS { let p = own.join(format!("RMC{}01.ini", r.0)); if built.is_some() { std::fs::write(p, "[Core]\nMMU = True\n").map_err(|e| e.to_string())?; } else { _ = std::fs::remove_file(p); } }
        // for tests: ports with nothing plugged in, like "1" for the second
        let empty = std::env::var("MKW_STUDIO_EMPTY_PORTS").unwrap_or_default();
        let u = UdpSocket::bind(("127.0.0.1", 0)).map_err(|e| format!("The pretend controller couldn't start: {e}"))?; let port = u.local_addr().map_err(|e| e.to_string())?.port(); let others: Vec<SocketAddr> = own_addresses().into_iter().map(|a| (a, port).into()).collect(); let places: String = others.iter().map(|a| format!("pad:{a};")).collect();
        for (n, t) in [("DSUClient.ini", format!("[Server]\nEnabled = True\nEntries = pad:127.0.0.1:{port};{places}\n")), ("Hotkeys.ini", "[Hotkeys]\nDevice = DSUClient/0/pad\nGeneral/Take Screenshot = `Share`\n".into()),
            ("GCPadNew.ini", (0..4).map(|i| "[GCPad@]\nDevice = DSUClient/#/pad\nButtons/A = `Cross`\nButtons/B = `Circle`\nButtons/X = `Square`\nButtons/Y = `Triangle`\nButtons/Z = `R2`\nButtons/Start = `Options`\nMain Stick/Up = `Left Y+`\nMain Stick/Down = `Left Y-`\nMain Stick/Left = `Left X-`\nMain Stick/Right = `Left X+`\nTriggers/L = `L1`\nTriggers/R = `R1`\nD-Pad/Up = `Pad N`\nD-Pad/Down = `Pad S`\nD-Pad/Left = `Pad W`\nD-Pad/Right = `Pad E`\n".replace('@', &(i + 1).to_string()).replace('#', &i.to_string())).collect()),
            ("Dolphin.ini", "[Analytics]\nPermissionAsked = True\nEnabled = False\n[AutoUpdate]\nUpdateTrack = \n[DSP]\nVolume = {}\n[Core]\n@WiimoteSource0 = 0\n[Input]\nBackgroundInput = True\n[Interface]\nConfirmStop = False\nUsePanicHandlers = False\nHotkeysRequireFocus = False\n[General]\nHotkeysRequireFocus = False\n".replace("{}", &live.unwrap_or(0).to_string()).replace('@', &(0..4).map(|i| format!("SIDevice{i} = {}\n", if empty.contains(&i.to_string()) { 0 } else { 6 })).collect::<String>())),
            ("WiimoteNew.ini", "[Wiimote1]\nSource = 0\n[Wiimote2]\nSource = 0\n[Wiimote3]\nSource = 0\n[Wiimote4]\nSource = 0\n[BalanceBoard]\nSource = 0\n".into()), ("GFX.ini", if live.is_some() { "[Settings]\nInternalResolution = 2\n[Hacks]\nXFBToTextureEnable = False\nDeferEFBCopies = False\n".into() } else { "[Settings]\nInternalResolution = 2\n".to_owned() })] { let p = conf.join(n); if live.is_some() || n != "GFX.ini" || !p.is_file() { std::fs::write(p, t).map_err(|e| e.to_string())?; } }
        let (pad, stop) = (Arc::new(Mutex::new(<[Pad; 4]>::default())), Arc::new(AtomicBool::new(false))); let met = Arc::new(AtomicBool::new(false)); { let (p, s, m) = (pad.clone(), stop.clone(), met.clone()); std::thread::spawn(move || serve(u, others, p, s, m)); }
        let w = |e: windows::core::Error| { format!("Dolphin couldn't start: {}", e.message()) }; let name = HSTRING::from(format!("mkwstudio{}", std::process::id()));
        unsafe {
            let desk = CreateDesktopW(&name, None, None, DESKTOP_CONTROL_FLAGS(0), 0x1FF, None).map_err(w)?;
            let job = CreateJobObjectW(None, None).map_err(w)?; let mut lim = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default(); lim.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const lim).cast(), size_of_val(&lim) as u32).map_err(w)?;
            let mut desk_name: Vec<u16> = name.to_string_lossy().encode_utf16().chain([0]).collect(); let mut line: Vec<u16> = format!("\"{}\" -u \"{}\" -b -e \"{}\"", dolphin.display(), user.display(), file.display()).encode_utf16().chain([0]).collect();
            let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(desk_name.as_mut_ptr()), ..Default::default() }; let mut pi = PROCESS_INFORMATION::default();
            CreateProcessW(PCWSTR::null(), Some(PWSTR(line.as_mut_ptr())), None, None, false, CREATE_SUSPENDED, None, PCWSTR::null(), &si, &mut pi).map_err(w)?;
            // it goes when the studio goes
            _ = AssignProcessToJobObject(job, pi.hProcess); ResumeThread(pi.hThread); _ = CloseHandle(pi.hThread);
            Ok(Self { proc: pi.hProcess, job, desk, pad, stop, met, user: user.into(), m1: 0, m2: 0, started: Instant::now(), trail: vec![], was: HashMap::new(), snapped: None, licensed: false, code: built.map(crate::code::Running::new) })
        }
    }
    pub fn running(&self) -> bool { unsafe { WaitForSingleObject(self.proc, 0).0 == 258 } }
    /// Whether the game listens to the pretend controller.
    pub fn connected(&self) -> bool { self.met.load(Relaxed) }
    pub fn hold(&self, name: &str, on: bool) -> Res<()> { self.hold_as(0, name, on) }
    /// The same for one of the four controllers, counted from 0.
    pub fn hold_as(&self, who: usize, name: &str, on: bool) -> Res<()> { let (_, k, m) = BUTTONS.iter().find(|b| b.0.eq_ignore_ascii_case(name)).ok_or_else(|| format!("There's no button {name}. Use one of: {}", BUTTONS.map(|b| b.0).join(", ")))?; let p = &mut self.pad.lock().unwrap()[who & 3]; if on { p.on[*k] |= m; } else { p.on[*k] &= !m; } Ok(()) }
    pub fn press(&self, name: &str, seconds: f32) -> Res<()> { self.hold(name, true)?; std::thread::sleep(Duration::from_secs_f32(seconds.clamp(0.05, 20.))); self.hold(name, false) }
    pub fn stick(&self, x: f32, y: f32) { self.stick_as(0, x, y) }
    pub fn stick_as(&self, who: usize, x: f32, y: f32) { self.pad.lock().unwrap()[who & 3].stick = [x.clamp(-1., 1.), y.clamp(-1., 1.)]; }
    fn shots(&self) -> Vec<PathBuf> { fn all(d: &Path, o: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { all(&p, o); } else if p.extension().is_some_and(|x| x == "png") { o.push(p); } } } let mut l = vec![]; all(&self.user.join("ScreenShots"), &mut l); l }
    /// Presses the button for a picture. It's ready a moment later, see `developed`.
    pub fn snap(&mut self) { if self.snapped.is_some() { return; } for p in self.shots() { _ = std::fs::remove_file(p); } _ = self.hold("Picture", true); self.snapped = Some(Instant::now()); }
    /// The picture asked for, once Dolphin has written all of it.
    pub fn developed(&mut self) -> Option<Res<image::RgbImage>> {
        let t = self.snapped?.elapsed().as_millis(); if t > 150 { _ = self.hold("Picture", false); } if t < 200 { return None; }
        if let Some(p) = self.shots().first() && let Ok(i) = image::open(p) { _ = std::fs::remove_file(p); self.snapped = None; return Some(Ok(i.to_rgb8())); }
        if t < 5000 { return None; } self.snapped = None;
        Some(Err(if !self.running() { "Dolphin has stopped." } else if !self.connected() { "Dolphin doesn't reach the studio's pretend controller, so it can't be steered or photographed. A firewall or VPN may be in the way." } else { "Dolphin gave no picture. It may still be starting; try again in a few seconds." }.into()))
    }
    /// A picture of the game's screen, taken by Dolphin itself.
    pub fn picture(&mut self) -> Res<image::RgbImage> { self.snap(); loop { std::thread::sleep(Duration::from_millis(60)); if let Some(r) = self.developed() { return r; } } }
    /// Seconds since it was started.
    pub fn age(&self) -> f32 { self.started.elapsed().as_secs_f32() }
    /// Everything the controller does at once.
    pub fn pad(&self, on: [u8; 2], stick: [f32; 2]) { self.pad_as(0, on, stick) }
    pub fn pad_as(&self, who: usize, on: [u8; 2], stick: [f32; 2]) { self.pad.lock().unwrap()[who & 3] = Pad { on, stick }; }
    /// The picture on the game's screen right now, 608 x 456, as the console itself keeps it. Only for a live game.
    pub fn frame(&mut self) -> Option<Vec<u8>> {
        let at = self.word(crate::play::at(0x8038_2824)); if !(0x9000_0000..0x9400_0000 - FRAME as u32).contains(&at) { return None; } let b = self.memory(at, FRAME)?; let mut o = Vec::with_capacity(FRAME * 2);
        let c = |v: i32| (v >> 10).clamp(0, 255) as u8;
        for q in b.as_chunks::<4>().0 { let (u, v) = (q[1] as i32 - 128, q[3] as i32 - 128); let (r, g, b) = (1634 * v, -401 * u - 833 * v, 2066 * u); for y in [q[0], q[2]] { let y = (y as i32 - 16) * 1192 + 512; o.extend([c(y + r), c(y + g), c(y + b), 255]); } }
        Some(o)
    }
    /// The number of the menu that is on screen.
    pub fn section(&mut self) -> Option<u32> { let m = self.word(crate::play::at(0x809B_D508)); if m == 0 { return None; } let s = self.word(m); (s > 0).then(|| self.word(s)) }
    /// The number of the course that is being driven on.
    pub fn course(&mut self) -> Option<usize> { let all = self.word(crate::play::at(0x809B_8F68)); (all > 0).then(|| self.word(all + 0xB68) as usize) }
    /// Asks the studio's code in the game for another menu.
    pub fn go(&mut self, to: u32) -> bool {
        if self.word(crate::dist::ENGINE_AT) != 0x4D4B_5745 { return false; } let at = self.m2 + (crate::dist::ENGINE_AT + 12 - 0x9000_0000) as u64; let v = (0x100 | to).to_be_bytes();
        unsafe { WriteProcessMemory(self.proc, at as *const _, v.as_ptr().cast(), 4, None).is_ok() }
    }
    /// Everything on the menu that is on screen, from back to front.
    pub fn shown(&mut self) -> Vec<Shown> {
        let mut out = vec![]; let m = self.word(crate::play::at(0x809B_D508)); let s = if m > 0 { self.word(m) } else { 0 }; if s == 0 { return out; }
        for i in 0..self.word(s + 0x37C).min(11) { let p = self.word(s + 0x354 + i * 4); if p > 0 { self.group(p + 0x24, &mut out, 0); } } out
    }
    fn group(&mut self, at: u32, out: &mut Vec<Shown>, deep: usize) {
        let (list, n) = (self.word(at), self.word(at + 0x10)); if list == 0 || n > 400 || deep > 4 { return; }
        for i in 0..n {
            let c = self.word(list + i * 4); if c == 0 { continue; } let Some(b) = self.memory(c, 0x174) else { continue }; if b[0x80] != 0 { continue; } self.group(c + 0x68, out, deep + 1);
            let name: String = b[0xD0..0x111].iter().take_while(|x| **x > 0).map(|x| *x as char).collect(); let root = u32::from_be_bytes(b[0xBC..0xC0].try_into().unwrap());
            if name.len() < 3 || !name.chars().all(|c| c.is_ascii_graphic()) || !(0x8000_0000..0x9400_0000).contains(&root) { continue; }
            let mut s = Shown { layout: name.trim_end_matches(".brlyt").rsplit('/').next().unwrap().into(), panes: vec![] }; self.pane(root, &mut s, 0); if !s.panes.is_empty() { out.push(s); }
        }
    }
    fn pane(&mut self, at: u32, out: &mut Shown, deep: usize) {
        if deep > 12 || out.panes.len() > 200 { return; } let Some(b) = self.memory(at, 0xD8) else { return }; let f = |o: usize| f32::from_be_bytes(b[o..o + 4].try_into().unwrap()); let w = |o: usize| u32::from_be_bytes(b[o..o + 4].try_into().unwrap());
        if b[0xBB] & 1 == 0 || b[0xB8] == 0 { return; } let (wide, high) = (f(0x4C), f(0x50)); let (x0, y0) = (-wide * (b[0xBA] % 3) as f32 / 2., high * (b[0xBA] / 3) as f32 / 2.);
        let c = [(0., 0.), (wide, 0.), (wide, -high), (0., -high)].map(|(x, y)| { let (x, y) = (x0 + x, y0 + y); [f(0x84) * x + f(0x88) * y + f(0x90), f(0x94) * x + f(0x98) * y + f(0xA0)] });
        if wide > 0. && high > 0. && c.iter().flatten().all(|v| v.abs() < 5000.) { out.panes.push((b[0xBC..0xCC].iter().take_while(|x| **x > 0).map(|x| *x as char).collect(), c)); }
        let mut k = w(0x18); for _ in 0..w(0x10).min(100) { if k == at + 0x14 || k < 0x8000_0000 { break; } self.pane(k - 4, out, deep + 1); k = self.word(k); }
    }
    pub fn write_memory(&mut self, at: u32, v: &[u8]) -> bool { if self.memory(at, 1).is_none() { return false; } let to = match at { 0x8000_0000..0x8200_0000 => self.m1 + (at - 0x8000_0000) as u64, 0x9000_0000..0x9400_0000 => self.m2 + (at - 0x9000_0000) as u64, _ => return false }; unsafe { WriteProcessMemory(self.proc, to as *const _, v.as_ptr().cast(), v.len(), None).is_ok() } }
    fn raw(&self, at: u64, n: usize) -> Option<Vec<u8>> { let mut b = vec![0u8; n]; unsafe { ReadProcessMemory(self.proc, at as *const _, b.as_mut_ptr().cast(), n, None).ok()?; } Some(b) }
    fn find(&mut self) { unsafe { let mut at = 0u64; let mut m = MEMORY_BASIC_INFORMATION::default(); while VirtualQueryEx(self.proc, Some(at as *const _), &mut m, size_of_val(&m)) > 0 {
        let base = m.BaseAddress as u64; if m.State == MEM_COMMIT && m.Type == MEM_MAPPED { if m.RegionSize == 0x200_0000 && self.m1 == 0 && self.raw(base, 3).is_some_and(|b| b == b"RMC") { self.m1 = base; } else if m.RegionSize == 0x400_0000 && self.m2 == 0 { self.m2 = base; } } at = base + m.RegionSize as u64; if at == 0 { break; } } } }
    /// Reads the console's memory, for those who know where to look.
    pub fn memory(&mut self, at: u32, n: usize) -> Option<Vec<u8>> { if self.m1 == 0 { self.find(); } if self.m1 == 0 { return None; } match at { 0x8000_0000..0x8200_0000 => self.raw(self.m1 + (at - 0x8000_0000) as u64, n), 0x9000_0000..0x9400_0000 if self.m2 > 0 => self.raw(self.m2 + (at - 0x9000_0000) as u64, n), _ => None } }
    /// The player's own finished run, which the game writes down after a time trial.
    pub fn own_ghost(&mut self) -> Option<mkw_formats::ghost::Ghost> { let at = self.word(crate::play::at(0x809B_8F68)); if at == 0 { return None; } let (race, new) = (self.word(at + 0xC0C), self.word(at + 0x17FC)); if race == new { return None; } mkw_formats::ghost::Ghost::parse(&self.memory(new, mkw_formats::ghost::ROOM)?).ok().filter(|g| g.time() > 0 && !g.frames.is_empty()) }
    fn word(&mut self, at: u32) -> u32 { self.memory(at, 4).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap())) }
    fn floats<const N: usize>(&mut self, at: u32) -> [f32; N] { self.memory(at, N * 4).map_or([0.; N], |b| std::array::from_fn(|i| f32::from_be_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()))) }
    /// Who is where in the race that's going on.
    pub fn state(&mut self) -> State {
        let none = State { race: false, time: 0., racers: vec![] }; let r = self.word(crate::play::at(0x809B_8F70)); if r == 0 { return none; } let list = self.word(r + 0xC); let karts = self.word(crate::play::at(0x809B_D110)); let karts = if karts > 0 { self.word(karts + 0x20) } else { 0 }; if list == 0 || karts == 0 { return none; }
        let time = (self.word(r + 0x20) as f32 - 240.) / 60.; let mut l = vec![]; let now = self.started.elapsed().as_secs_f32();
        for i in 0..12 { let p = self.word(list + i * 4); let mut b = self.word(karts + i * 4); for o in [0, 8, 0x90, 4] { if b == 0 { break; } b = self.word(b + o); } if p == 0 || b == 0 { continue; }
            let at: [f32; 3] = self.floats(b + 0x68); let [progress] = self.floats(p + 0xC); let (lap, place) = ((self.word(p + 0x24) >> 16) as u16, (self.word(p + 0x20) >> 24) as u8); if !at.iter().all(|v| v.is_finite()) || !(0. ..50.).contains(&progress) { continue; }
            let speed = self.was.insert(l.len(), (at, now)).map_or(0., |(w, t)| if now - t < 0.02 { 0. } else { (0..3).map(|k| (at[k] - w[k]).powi(2)).sum::<f32>().sqrt() / (now - t) }); let hands = self.word(crate::play::at(0x809B_EE20)); let hands = if hands > 0 { self.word(hands + 0x14) } else { 0 }; let item = if hands > 0 { let h = hands + i * 0x248 + 0x88; Some((self.word(h + 4), self.word(h + 8))).filter(|x| x.1 > 0 && x.0 < 256 && x.0 != 20) } else { None }; let all = self.word(crate::play::at(0x809B_8F68)); let person = self.word(all + 0x20 + 8 + 0xF0 * i + 0x10) == 0; l.push(Racer { person, place, progress, lap, at, speed, item }); }
        if let Some(r) = l.first() { if self.trail.last().is_some_and(|x| x.0 > time + 0.01) { self.trail.clear(); } if time >= 0. && self.trail.last().is_none_or(|x| time > x.0) && self.trail.len() < 60_000 { self.trail.push((time, r.at)); } }
        State { race: true, time, racers: l }
    }
}
impl mkw_modkit::Memory for Drive { fn read(&mut self, at: u32, n: usize) -> Option<Vec<u8>> { self.memory(at, n) } fn write(&mut self, at: u32, v: &[u8]) -> bool { self.write_memory(at, v) } }
impl Drop for Drive { fn drop(&mut self) { self.stop.store(true, Relaxed); unsafe { _ = TerminateProcess(self.proc, 0); WaitForSingleObject(self.proc, 3000); _ = CloseHandle(self.proc); _ = CloseHandle(self.job); _ = CloseDesktop(self.desk); } } }
