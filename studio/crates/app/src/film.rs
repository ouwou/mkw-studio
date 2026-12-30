//! The game's videos: play them, put your own in their place, save them as ordinary videos. Windows itself reads and writes the ordinary ones.
use std::path::{Path, PathBuf};
use std::sync::{Arc, atomic::{AtomicU32, Ordering::Relaxed}};

use egui::{Align2, Color32, Rect, Ui, pos2, vec2};
use mkw_audio::Sound;
use mkw_models::{tex::Image, thp::{Movie, pack_picture, write}};
use rayon::prelude::*;
use windows::{Win32::Media::MediaFoundation::*, Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx}, core::HSTRING};

use crate::App;
use crate::jobs::{Job, finished};
use crate::theme::{icon as ic, *};
type Res<T> = Result<T, String>;
/// What each video is, in words.
pub fn name(at: &str) -> String {
    let s = at.rsplit('/').next().unwrap_or(at).trim_end_matches(".thp"); let (s, hz) = s.strip_suffix("_50").map_or((s, ""), |s| (s, " (50 Hz)"));
    let n = match s { "title" => "Title screen", "title_SD" => "Title screen, 4:3", "top_menu" => "Main menu", "ending_normal" => "Ending", "ending_true" => "Ending with every cup won", "single_top" => "Single player menu", "multi_top" => "Multiplayer menu", "class_top" => "Engine class", "drift_select" => "Drift choice", "indiv_team" => "Solo or teams", "cup_select" => "All cups",
        "banana" => "Banana Cup", "flower" => "Flower Cup", "kinoko" => "Mushroom Cup", "konoha" => "Leaf Cup", "koura" => "Shell Cup", "special" => "Special Cup", "star" => "Star Cup", "thunder" => "Lightning Cup", "battle_cup_select" => "Battle cups", "battle_retro" => "Retro battle courses", "battle_wii" => "Wii battle courses", "battle_select" => "Battle kinds", _ => s };
    format!("{n}{hz}")
}
fn w(e: windows::core::Error) -> String { format!("Windows couldn't read or write this: {}", e.message()) }
fn start() -> Res<()> { unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(w) } }
fn media(video: bool, sub: &windows::core::GUID) -> Res<IMFMediaType> { unsafe { let t = MFCreateMediaType().map_err(w)?; t.SetGUID(&MF_MT_MAJOR_TYPE, if video { &MFMediaType_Video } else { &MFMediaType_Audio }).map_err(w)?; t.SetGUID(&MF_MT_SUBTYPE, sub).map_err(w)?; Ok(t) } }
fn with_bytes(s: &IMFSample, f: &mut dyn FnMut(&[u8])) -> Res<()> { unsafe { let b = s.ConvertToContiguousBuffer().map_err(w)?; let (mut p, mut n) = (std::ptr::null_mut(), 0); b.Lock(&mut p, None, Some(&mut n)).map_err(w)?; f(std::slice::from_raw_parts(p, n as usize)); b.Unlock().map_err(w) } }
/// Hands over every picture with its moment in seconds, until the taker says stop.
fn pictures(file: &Path, take: &mut dyn FnMut(f64, Image) -> bool) -> Res<()> {
    if file.extension().is_some_and(|x| ["png", "jpg", "jpeg", "bmp"].iter().any(|k| x.eq_ignore_ascii_case(k))) { let i = image::open(file).map_err(|e| e.to_string())?.to_rgba8(); take(0., Image { w: i.width(), h: i.height(), rgba: i.into_raw() }); return Ok(()); }
    if file.is_dir() { let mut l: Vec<PathBuf> = std::fs::read_dir(file).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "png" || x == "jpg")).collect(); l.sort(); for (k, p) in l.iter().enumerate() { let i = image::open(p).map_err(|e| e.to_string())?.to_rgba8(); if !take(k as f64 / 30., Image { w: i.width(), h: i.height(), rgba: i.into_raw() }) { break; } } return Ok(()); }
    start()?;
    unsafe {
        let mut a = None; MFCreateAttributes(&mut a, 1).map_err(w)?; let a = a.unwrap(); a.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).map_err(w)?;
        let r = MFCreateSourceReaderFromURL(&HSTRING::from(file), &a).map_err(w)?; let v = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        r.SetCurrentMediaType(v, None, &media(true, &MFVideoFormat_RGB32)?).map_err(w)?;
        let size = |r: &IMFSourceReader| -> Res<(usize, usize, i32)> { let t = r.GetCurrentMediaType(v).map_err(w)?; let s = t.GetUINT64(&MF_MT_FRAME_SIZE).map_err(w)?; let (x, y) = ((s >> 32) as usize, s as u32 as usize); Ok((x, y, t.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(x as i32 * 4, |s| s as i32))) };
        let (mut x, mut y, mut stride) = size(&r)?;
        loop {
            let (mut flags, mut at, mut s) = (0, 0, None); r.ReadSample(v, 0, None, Some(&mut flags), Some(&mut at), Some(&mut s)).map_err(w)?;
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 > 0 { (x, y, stride) = size(&r)?; }
            if let Some(s) = s { let mut go = true; with_bytes(&s, &mut |b| {
                let line = stride.unsigned_abs() as usize; let mut o = Vec::with_capacity(x * y * 4);
                for k in 0..y { let k = if stride < 0 { y - 1 - k } else { k }; let Some(l) = b.get(k * line..k * line + x * 4) else { o.resize(o.len() + x * 4, 255); continue }; o.extend(l.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], 255])); }
                go = take(at as f64 / 1e7, Image { w: x as u32, h: y as u32, rgba: o });
            })?; if !go { break; } }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 > 0 { break; }
        }
    }
    Ok(())
}
/// The sound of any video, if it has some.
pub fn sound_of(file: &Path) -> Option<Sound> {
    if file.is_dir() { return None; }
    let go = || -> Res<Sound> { start()?; unsafe {
        let r = MFCreateSourceReaderFromURL(&HSTRING::from(file), None).map_err(w)?; let k = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32; let t = media(false, &MFAudioFormat_PCM)?; t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(w)?;
        r.SetCurrentMediaType(k, None, &t).map_err(w)?; let t = r.GetCurrentMediaType(k).map_err(w)?; let (ch, rate) = (t.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).map_err(w)?.max(1) as usize, t.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).map_err(w)?);
        let mut all: Vec<i16> = vec![]; loop { let (mut flags, mut s) = (0, None); r.ReadSample(k, 0, None, Some(&mut flags), None, Some(&mut s)).map_err(w)?; if let Some(s) = s { with_bytes(&s, &mut |b| all.extend(b.as_chunks::<2>().0.iter().map(|x| i16::from_le_bytes(*x))))?; } if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 > 0 { break; } }
        if all.len() < 28 { return Err("silent".into()); } Ok(Sound { rate, loop_start: None, data: all.chunks_exact(ch).map(|f| [f[0], f[1.min(ch - 1)]]).collect() })
    } };
    go().ok().or_else(|| Sound::open(file).ok())
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Cut { /** Where to start in the source, in seconds. */ pub from: f32, /** Longest result in seconds, 0 for the original's length. */ pub seconds: f32, /** 1 to 100. */ pub quality: u8, /** Cut the sides off to fill the picture, else bars are added. */ pub fill: bool, /** Another file for the sound. */ pub sound: Option<PathBuf> }
impl Default for Cut { fn default() -> Self { Self { from: 0., seconds: 0., quality: 85, fill: true, sound: None } } }
fn fit(i: &Image, w: u32, h: u32, shape: f32, fill: bool) -> Image {
    // the game stretches some videos, so the shape on the screen counts, not the points
    let have = i.w as f32 / i.h as f32; let (mut x, mut y) = (i.w as f32, i.h as f32); if (have > shape) == fill { x = y * shape; } else { y = x / shape; }
    let (x0, y0) = ((i.w as f32 - x) / 2., (i.h as f32 - y) / 2.); let (nx, ny) = (((x / w as f32).round() as u32).clamp(1, 4), ((y / h as f32).round() as u32).clamp(1, 4)); let mut o = Vec::with_capacity((w * h * 4) as usize);
    for r in 0..h { for c in 0..w { let mut s = [0f32; 3]; for b in 0..ny { for a in 0..nx {
        let (px, py) = (x0 + (c as f32 + (a as f32 + 0.5) / nx as f32) * x / w as f32 - 0.5, y0 + (r as f32 + (b as f32 + 0.5) / ny as f32) * y / h as f32 - 0.5); if px < -0.5 || py < -0.5 || px > i.w as f32 - 0.5 || py > i.h as f32 - 0.5 { continue; }
        let (ix, iy) = (px.max(0.) as u32, py.max(0.) as u32); let (fx, fy) = ((px - ix as f32).max(0.), (py - iy as f32).max(0.)); let g = |x: u32, y: u32, n: usize| i.rgba[((y.min(i.h - 1) * i.w + x.min(i.w - 1)) * 4) as usize + n] as f32;
        for (n, v) in s.iter_mut().enumerate() { *v += (g(ix, iy, n) * (1. - fx) + g(ix + 1, iy, n) * fx) * (1. - fy) + (g(ix, iy + 1, n) * (1. - fx) + g(ix + 1, iy + 1, n) * fx) * fy; }
    } } for v in s { o.push((v / (nx * ny) as f32 + 0.5) as u8); } o.push(255); } }
    Image { w, h, rgba: o }
}
/// The shape a video has on the screen.
pub fn shape(at: &str, m: &Movie) -> f32 { if at.contains("title/title") { if at.contains("_SD") { 4. / 3. } else { 16. / 9. } } else if at.contains("ending") { 4. / 3. } else { m.w as f32 / m.h as f32 } }
/// Makes a game video out of any video, picture or folder of pictures, in the size and speed of the one it replaces.
pub fn make(like: &Movie, at: &str, from: &Path, c: &Cut, done: &AtomicU32) -> Res<Vec<u8>> {
    let still = from.extension().is_some_and(|x| ["png", "jpg", "jpeg", "bmp"].iter().any(|k| x.eq_ignore_ascii_case(k)));
    let most = ((if c.seconds > 0. { c.seconds } else { like.seconds() }) * like.fps).round().clamp(1., 60. * 600.) as usize; let form = shape(at, like);
    let mut out: Vec<Vec<u8>> = vec![]; let mut wait: Vec<(Arc<Image>, usize)> = vec![]; let mut last: Option<Arc<Image>> = None; let mut n = 0usize;
    let pack = |l: &mut Vec<(Arc<Image>, usize)>, out: &mut Vec<Vec<u8>>| { let p: Vec<Vec<u8>> = l.par_iter().map(|(i, _)| pack_picture(&fit(i, like.w, like.h, form, c.fill), c.quality)).collect(); for (p, (_, k)) in p.into_iter().zip(l.drain(..)) { for _ in 0..k { out.push(p.clone()); } } done.store((out.len() * 1000 / most) as u32, Relaxed); };
    pictures(from, &mut |t, i| {
        let t = t - c.from as f64; let i = Arc::new(i);
        if let Some(l) = last.replace(i) && t > 0. { let until = ((t * like.fps as f64).ceil() as usize).min(most); if until > n { wait.push((l, until - n)); n = until; } }
        if wait.len() >= 48 { pack(&mut wait, &mut out); } n < most
    })?;
    if n < most && let Some(l) = last { let k = if still { most - n } else { 1 }; wait.push((l, k)); } pack(&mut wait, &mut out);
    if out.is_empty() { return Err("Nothing is left of the video. Does it start too late?".into()); }
    let mut s = vec![]; if like.channels > 0 && let Some(x) = c.sound.as_deref().and_then(|p| Sound::open(p).ok().or_else(|| sound_of(p))).or_else(|| if still { None } else { sound_of(from) }) { let x = x.at_rate(like.rate); s = x.data.into_iter().skip(if c.sound.is_some() { 0 } else { (c.from * like.rate as f32) as usize }).collect(); }
    write(like, &out, &s, if like.channels > 0 { like.rate } else { 32000 })
}
/// Kinds of sound files that can be written.
pub const SOUNDS: [&str; 5] = ["wav", "flac", "mp3", "m4a", "brstm"];
/// Saves a sound as what the end of its name says.
pub fn save_sound(x: &Sound, to: &Path) -> Res<()> {
    let e = to.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default(); let (sub, form, most) = match &*e { "wav" => return crate::vfs::write_safely(to, &x.wav()), "brstm" => return crate::vfs::write_safely(to, &x.pack()?), "flac" => (MFAudioFormat_FLAC, MFTranscodeContainerType_FLAC, u32::MAX), "mp3" => (MFAudioFormat_MP3, MFTranscodeContainerType_MP3, 40_000), "m4a" => (MFAudioFormat_AAC, MFTranscodeContainerType_MPEG4, 24_000), _ => return Err(format!("The name should end in one of: {}.", SOUNDS.join(", "))) };
    start()?; let part = to.with_file_name(format!("~{}", to.file_name().unwrap_or_default().to_string_lossy())); let r = (|| unsafe {
        // the encoder says what it can do: two channels, the sound's own rate if possible, and the finest there is
        let all = MFTranscodeGetAudioOutputAvailableTypes(&sub, MFT_ENUM_FLAG_ALL.0 as u32, None).map_err(|_| format!("This Windows can't write .{e} files."))?; let mut best: Option<(u32, u32, IMFMediaType)> = None;
        for i in 0..all.GetElementCount().map_err(w)? { let t: IMFMediaType = windows::core::Interface::cast(&all.GetElement(i).map_err(w)?).map_err(w)?; let g = |k| t.GetUINT32(k).unwrap_or(0); let (rate, flow) = (g(&MF_MT_AUDIO_SAMPLES_PER_SECOND), g(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND)); if g(&MF_MT_AUDIO_NUM_CHANNELS) != 2 || flow > most || !(rate == x.rate || rate == 48000) || e == "flac" && g(&MF_MT_AUDIO_BITS_PER_SAMPLE) != 16 { continue; } let k = (if rate == x.rate { 1 } else { 0 }, flow); if best.as_ref().is_none_or(|b| k > (b.0, b.1)) { best = Some((k.0, k.1, t)); } }
        let (_, _, o) = best.ok_or_else(|| format!("This Windows can't write .{e} files."))?; let rate = o.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).map_err(w)?; let d = x.at_rate(rate).data;
        let mut how = None; MFCreateAttributes(&mut how, 1).map_err(w)?; let how = how.ok_or("Windows gave nothing.")?; how.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &form).map_err(w)?; let s = MFCreateSinkWriterFromURL(&HSTRING::from(part.as_path()), None, &how).map_err(w)?; let k = s.AddStream(&o).map_err(w)?;
        let i = media(false, &MFAudioFormat_PCM)?; for (n, v) in [(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate), (&MF_MT_AUDIO_NUM_CHANNELS, 2), (&MF_MT_AUDIO_BITS_PER_SAMPLE, 16), (&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4), (&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate * 4)] { i.SetUINT32(n, v).map_err(w)?; } s.SetInputMediaType(k, &i, None).map_err(w)?; s.BeginWriting().map_err(w)?;
        for (n, c) in d.chunks(rate as usize).enumerate() { let b: Vec<u8> = c.iter().flatten().flat_map(|v| v.to_le_bytes()).collect(); let f = MFCreateMemoryBuffer(b.len() as u32).map_err(w)?; let mut p = std::ptr::null_mut(); f.Lock(&mut p, None, None).map_err(w)?; std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); f.Unlock().map_err(w)?; f.SetCurrentLength(b.len() as u32).map_err(w)?; let x = MFCreateSample().map_err(w)?; x.AddBuffer(&f).map_err(w)?; x.SetSampleTime(n as i64 * 10_000_000).map_err(w)?; x.SetSampleDuration((c.len() as f64 / rate as f64 * 1e7) as i64).map_err(w)?; s.WriteSample(k, &x).map_err(w)?; }
        s.Finalize().map_err(w)
    })(); if r.is_err() { _ = std::fs::remove_file(&part); return r; } std::fs::rename(&part, to).map_err(|e| { _ = std::fs::remove_file(&part); format!("{}: {e}", to.display()) })
}
/// Asks where to save a sound, and as what.
pub fn ask_sound(name: &str) -> Option<PathBuf> { let mut d = rfd::FileDialog::new().set_file_name(format!("{name}.wav")); for (n, e) in [("Wave", "wav"), ("FLAC", "flac"), ("MP3", "mp3"), ("M4A", "m4a"), ("The game's own", "brstm")] { d = d.add_filter(n, &[e]); } d.save_file() }
/// Saves a game video as an ordinary .mp4.
pub fn save_mp4(m: &Movie, at: &str, to: &Path, done: &AtomicU32) -> Res<()> {
    start()?; let (h, form) = (m.h & !1, shape(at, m)); let wide = ((h as f32 * form / 2.).round() as u32 * 2).max(2); let pair = |a: u32, b: u32| (a as u64) << 32 | b as u64;
    unsafe {
        let s = MFCreateSinkWriterFromURL(&HSTRING::from(to), None, None).map_err(w)?;
        let common = |t: &IMFMediaType| -> Res<()> { t.SetUINT64(&MF_MT_FRAME_SIZE, pair(wide, h)).map_err(w)?; t.SetUINT64(&MF_MT_FRAME_RATE, pair((m.fps * 1000.).round() as u32, 1000)).map_err(w)?; t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1)).map_err(w)?; t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(w) };
        let o = media(true, &MFVideoFormat_H264)?; common(&o)?; o.SetUINT32(&MF_MT_AVG_BITRATE, 6_000_000).map_err(w)?; let v = s.AddStream(&o).map_err(w)?;
        let i = media(true, &MFVideoFormat_RGB32)?; common(&i)?; i.SetUINT32(&MF_MT_DEFAULT_STRIDE, wide * 4).map_err(w)?; s.SetInputMediaType(v, &i, None).map_err(w)?;
        let snd = m.sound(); let mut a = None;
        if !snd.is_empty() { let base = |t: &IMFMediaType| -> Res<()> { for (k, x) in [(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 48000), (&MF_MT_AUDIO_NUM_CHANNELS, 2), (&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)] { t.SetUINT32(k, x).map_err(w)?; } Ok(()) }; let o = media(false, &MFAudioFormat_AAC)?; base(&o)?; o.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24000).map_err(w)?; let k = s.AddStream(&o).map_err(w)?; let i = media(false, &MFAudioFormat_PCM)?; base(&i)?; i.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4).map_err(w)?; i.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 192_000).map_err(w)?; s.SetInputMediaType(k, &i, None).map_err(w)?; a = Some((k, Sound { rate: m.rate, loop_start: None, data: snd }.at_rate(48000).data)); }
        s.BeginWriting().map_err(w)?;
        let send = |k: u32, b: &[u8], at: f64, long: f64| -> Res<()> { let f = MFCreateMemoryBuffer(b.len() as u32).map_err(w)?; let mut p = std::ptr::null_mut(); f.Lock(&mut p, None, None).map_err(w)?; std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); f.Unlock().map_err(w)?; f.SetCurrentLength(b.len() as u32).map_err(w)?; let x = MFCreateSample().map_err(w)?; x.AddBuffer(&f).map_err(w)?; x.SetSampleTime((at * 1e7) as i64).map_err(w)?; x.SetSampleDuration((long * 1e7) as i64).map_err(w)?; s.WriteSample(k, &x).map_err(w) };
        let fps = m.fps as f64;
        for from in (0..m.len()).step_by(48) {
            let l: Vec<Vec<u8>> = (from..(from + 48).min(m.len())).into_par_iter().map(|k| m.picture(k).map(|i| { let i = fit(&i, wide, h, i.w as f32 / i.h as f32, true); i.rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect() })).collect::<Res<_>>()?;
            for (k, b) in l.iter().enumerate() { send(v, b, (from + k) as f64 / fps, 1. / fps)?; }
            if let Some((k, d)) = &a { let (x, y) = (((from as f64 / fps) * 48000.) as usize, (((from + 48) as f64 / fps) * 48000.) as usize); let d = &d[x.min(d.len())..y.min(d.len())]; if !d.is_empty() { let b: Vec<u8> = d.iter().flatten().flat_map(|v| v.to_le_bytes()).collect(); send(*k, &b, x as f64 / 48000., d.len() as f64 / 48000.)?; } }
            done.store((from * 1000 / m.len()) as u32, Relaxed);
        }
        s.Finalize().map_err(w)
    }
}
#[derive(Default)]
pub struct Films { pub open: Option<(String, Arc<Movie>, bool)>, t: f32, play: bool, shown: Option<usize>, tex: Option<egui::TextureHandle>, ahead: Option<Job<Res<(usize, Image)>>>, sound: Option<Arc<Sound>>, cut: Cut, done: Arc<AtomicU32>, job: Option<Job<Res<Option<(String, Vec<u8>)>>>>, pub bad: Option<String> }
impl App {
    pub fn open_film(&mut self, at: &str) {
        let (from, own) = self.file_source(at); self.sounds.speaker.stop(); let f = &mut self.films; let cut = f.cut.clone(); let (job, done) = (f.job.take(), f.done.clone()); *f = Films { cut, job, done, ..Default::default() };
        match std::fs::read(&from).map_err(|e| e.to_string()).and_then(Movie::parse) { Ok(m) => { if m.channels > 0 { f.sound = Some(Arc::new(Sound { rate: m.rate, loop_start: None, data: m.sound() })); } f.open = Some((at.into(), Arc::new(m), own)); } Err(e) => f.bad = Some(e) }
    }
    pub fn film_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p(); let r = ui.available_rect_before_wrap(); if let Some(b) = &self.films.bad { ui.painter().text(r.center(), Align2::CENTER_CENTER, b, body(15.), q.bad); return; }
        let Some((at, m, _)) = self.films.open.clone() else { ui.painter().text(r.center(), Align2::CENTER_CENTER, "Pick a video on the left", body(16.), q.dim); return };
        let f = &mut self.films; let long = m.seconds(); let playing = f.play && self.sounds.speaker.playing() && f.sound.is_some();
        if playing { f.t = self.sounds.speaker.at() as f32 / m.rate.max(1) as f32; } else if f.play { f.t += ctx.input(|i| i.stable_dt).min(0.2); } if f.play { ctx.request_repaint(); } if f.t >= long { f.t = 0.; if f.sound.is_some() { f.play = false; } }
        let want = ((f.t * m.fps) as usize).min(m.len() - 1);
        if let Some(Ok((k, i))) = finished(&mut f.ahead) { let c = egui::ColorImage::from_rgba_unmultiplied([i.w as usize, i.h as usize], &i.rgba); match &mut f.tex { Some(t) => t.set(c, egui::TextureOptions::LINEAR), None => f.tex = Some(ctx.load_texture("film", c, egui::TextureOptions::LINEAR)) } f.shown = Some(k); }
        if f.shown != Some(want) && f.ahead.is_none() { let m = m.clone(); f.ahead = Some(Job::start(ctx, "", move || m.picture(want).map(|i| (want, i)))); }
        let form = shape(&at, &m); let room = r.shrink2(vec2(24., 24.)).with_max_y(r.bottom() - 70.); let k = room.width().min(room.height() * form); let at = Rect::from_center_size(room.center(), vec2(k, k / form));
        ui.painter().rect_filled(at, 0., Color32::BLACK); if let Some(t) = &f.tex { ui.painter().image(t.id(), at, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE); }
        let mut go = false; let mut seek = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left() + 24., r.bottom() - 56.), pos2(r.right() - 24., r.bottom() - 16.))), |ui| ui.horizontal(|ui| {
            go = tool(ui, if f.play { ic::PAUSE } else { ic::PLAY }, false, "Play or pause").clicked() || ctx.input(|i| i.key_pressed(egui::Key::Space)) && !ctx.egui_wants_keyboard_input();
            ui.label(format!("{}:{:04.1} of {}:{:04.1}", f.t as u32 / 60, f.t % 60., long as u32 / 60, long % 60.)); ui.spacing_mut().slider_width = (ui.available_width() - 12.).max(60.); seek = ui.add(egui::Slider::new(&mut f.t, 0.0..=long).show_value(false)).changed();
        }));
        if go { f.play = !f.play; } if go || seek && f.play { self.sounds.speaker.stop(); if self.films.play && let Some(s) = self.films.sound.clone() { let v = if std::env::var_os("MKW_STUDIO_MUTE").is_some() { 0. } else { 0.36 }; self.sounds.speaker.volume(v); _ = self.sounds.speaker.play(s, (self.films.t * m.rate as f32) as usize); } }
    }
    pub fn film_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let Some((at, m, own)) = self.films.open.clone() else { return }; title(ui, &name(&at));
        note(ui, match &self.cups.open { Some((_, d)) => if own { format!("Changed in {}", d.name) } else { format!("Changes go into {}", d.name) }, None => "Your first change makes a distribution".into() });
        value(ui, "Length", format!("{:.1} s", m.seconds())); value(ui, "Picture", format!("{} x {}", m.w, m.h)); value(ui, "Pictures a second", format!("{:.2}", m.fps)); value(ui, "Sound", if m.channels > 0 { format!("{} Hz{}", m.rate, if m.channels > 1 { ", stereo" } else { "" }) } else { "None".into() });
        if let Some(j) = &self.films.job { ui.add_space(8.); ui.add(egui::ProgressBar::new(self.films.done.load(Relaxed) as f32 / 1000.).text(&j.name)); ctx.request_repaint_after(std::time::Duration::from_millis(100)); return; }
        head(ui, "Your own video"); note(ui, "Any video Windows can play, a picture, or a folder of pictures. It takes the size and speed the game expects.");
        let c = &mut self.films.cut; slide(ui, "Start at", &mut c.from, 0.0..=600.0, "s"); slide(ui, "Longest", &mut c.seconds, 0.0..=300.0, "s"); note(ui, "0 keeps the original's length"); let mut k = c.quality as f32; if slide(ui, "Quality", &mut k, 40.0..=98.0, "#").changed() { c.quality = k as u8; } switch(ui, "Fill the picture", &mut c.fill);
        if m.channels > 0 { row(ui, "Sound", |ui| { if c.sound.is_some() && ui.small_button(ic::X).on_hover_text("Use the video's own sound").clicked() { c.sound = None; } if ui.button(c.sound.as_ref().map_or("The video's own".into(), |s| s.file_name().unwrap_or_default().to_string_lossy().into_owned())).clicked() { c.sound = rfd::FileDialog::new().add_filter("Sound", &["mp3", "wav", "ogg", "flac", "m4a", "brstm"]).pick_file(); } }); }
        if primary(ui, "Replace with a video or picture").clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Videos and pictures", &["mp4", "mov", "avi", "wmv", "mkv", "webm", "m4v", "png", "jpg", "jpeg", "bmp"]).pick_file() { self.replace_film(ctx, f); }
        if wide(ui, &format!("{}  Save as .mp4", ic::EXPORT)).clicked() && let Some(to) = rfd::FileDialog::new().set_file_name(format!("{}.mp4", name(&at))).save_file() { let (m, at, d) = (m.clone(), at.clone(), self.films.done.clone()); self.films.job = Some(Job::start(ctx, "Saving the video", move || save_mp4(&m, &at, &to, &d).map(|()| None))); }
        if own && wide(ui, &format!("{}  Use the original again", ic::ARROW_COUNTER_CLOCKWISE)).clicked() && let Some((_, d)) = &self.cups.open { _ = std::fs::remove_file(d.own.join(&at)); self.open_film(&at); }
        if more(ui, "How own videos work") { self.guide("Your own videos"); }
    }
    pub fn replace_film(&mut self, ctx: &egui::Context, from: PathBuf) {
        let Some((at, _, _)) = self.films.open.clone() else { return }; if self.cups.open.is_none() { self.look_for_dists(); } if self.cups.open.is_none() { self.new_dist("My Distribution"); }
        let (g, c, d) = (self.set.files().join(&at), self.films.cut.clone(), self.films.done.clone()); d.store(0, Relaxed);
        self.films.job = Some(Job::start(ctx, "Making the video", move || { let m = Movie::parse(std::fs::read(g).map_err(|e| e.to_string())?)?; make(&m, &at, &from, &c, &d).map(|b| Some((at, b))) }));
    }
    pub fn poll_films(&mut self, ctx: &egui::Context) {
        let Some(r) = finished(&mut self.films.job) else { return };
        match r { Ok(Some((at, b))) => { let r = self.keep_files(&[(at.clone(), b)]); self.open_film(&at); self.say(ctx, match r { Ok(n) => format!("{} is changed in {n}", name(&at)), Err(e) => e }); } Ok(None) => self.say(ctx, "Saved"), Err(e) => self.say(ctx, e) }
    }
    pub fn film_busy(&self) -> bool { self.films.job.is_some() }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A tone saved as each kind and read again: as long and as loud as before.
    #[test] fn sounds_can_be_saved() {
        let d = std::env::temp_dir().join(format!("mkw-studio-sounds-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let x = Sound { rate: 32000, loop_start: Some(14336), data: (0..64000).map(|i| { let v = ((i as f32 * 0.08).sin() * 9000.) as i16; [v, v / 2] }).collect() }; let power = |s: &Sound| (s.data.iter().map(|v| (v[0] as f64).powi(2)).sum::<f64>() / s.data.len() as f64).sqrt();
        for e in SOUNDS { let f = d.join(format!("tone.{e}")); save_sound(&x, &f).unwrap_or_else(|m| panic!("{e}: {m}")); let y = Sound::open(&f).unwrap_or_else(|m| panic!("{e}: {m}")); assert!((y.seconds() - 2.).abs() < 0.15, "{e}: {} seconds", y.seconds()); assert!((power(&y) / power(&x) - 1.).abs() < 0.08, "{e}: {} {}", power(&y), power(&x)); } std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn a_video_goes_out_and_in() {
        let p = crate::settings::Settings::load().files().join("thp/button/drift_select.thp"); let Ok(b) = std::fs::read(p) else { return }; let m = Movie::parse(b).unwrap(); let to = std::env::temp_dir().join(format!("mkw{}.mp4", std::process::id())); let d = AtomicU32::new(0);
        save_mp4(&m, "x", &to, &d).unwrap(); let c = Cut { seconds: 1., ..Default::default() }; let n = Movie::parse(make(&m, "x", &to, &c, &d).unwrap()).unwrap(); _ = std::fs::remove_file(&to);
        assert_eq!((n.len(), n.w, n.h), (60, m.w, m.h)); let (a, b) = (m.picture(20).unwrap(), n.picture(20).unwrap()); let d = a.rgba.iter().zip(&b.rgba).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>() / a.rgba.len() as u64; assert!(d < 12, "{d}");
    }
}
