//! Plays songs, and turns any sound file into one the game can play.
use std::path::Path;
use std::sync::{Arc, atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed}};

use mkw_formats::brstm::{Song, encode};
use rodio::Source;

/// A song as plain left and right samples.
pub struct Sound { pub rate: u32, pub loop_start: Option<u32>, pub data: Vec<[i16; 2]> }
impl Sound {
    /// Reads a .brstm, or anything else that holds sound (mp3, ogg, flac, wav, m4a...).
    pub fn open(p: &Path) -> Result<Self, String> {
        let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
        if b.starts_with(b"RSTM") { let s = Song::parse(&b)?; return Ok(Self::of(&s, &[0])); }
        let n = b.len() as u64; let d = rodio::Decoder::builder().with_data(std::io::Cursor::new(b)).with_byte_len(n).with_seekable(true).build().map_err(|_| "This file has no sound the studio can read".to_owned())?;
        let (ch, mut rate) = (d.channels().get() as usize, d.sample_rate().get());
        let all: Vec<i16> = d.map(|x| (x * 32767.).round().clamp(-32768., 32767.) as i16).collect();
        let mut data: Vec<[i16; 2]> = all.chunks_exact(ch).map(|f| [f[0], f[1.min(ch - 1)]]).collect();
        if rate > 48000 {
            let step = rate as f64 / 48000.;
            data = (0..(data.len() as f64 / step) as usize).map(|i| { let x = i as f64 * step; let (k, f) = (x as usize, x.fract()); let (a, b) = (data[k], data[(k + 1).min(data.len() - 1)]); [0, 1].map(|c| (a[c] as f64 * (1. - f) + b[c] as f64 * f) as i16) }).collect();
            rate = 48000;
        }
        if data.len() < 14 { return Err("There is no sound in this file".into()); }
        Ok(Self { rate, loop_start: Some(0), data })
    }
    pub fn of(s: &Song, layers: &[usize]) -> Self { Self { rate: s.rate, loop_start: s.loop_start, data: s.stereo(layers) } }
    /// The same sound with fewer or more samples a second.
    pub fn at_rate(&self, rate: u32) -> Self {
        if rate == self.rate { return Self { rate, loop_start: self.loop_start, data: self.data.clone() }; }
        let step = self.rate as f64 / rate as f64;
        // tones too high for the new rate would come back as noise, so they are taken out
        let (cut, reach) = ((1. / step).min(1.) * 0.95, (12. * step.max(1.)).ceil() as isize);
        let n = self.data.len() as isize;
        let data = (0..(n as f64 / step).ceil().max(1.) as usize).map(|i| {
            let x = i as f64 * step;
            let mid = x.floor() as isize;
            let (mut sum, mut all) = ([0f64; 2], 0f64);
            for k in mid - reach + 1..=mid + reach {
                let d = x - k as f64;
                let t = std::f64::consts::PI * d;
                let w = if d.abs() < 1e-9 { cut } else { (t * cut).sin() / t } * (0.5 + 0.5 * (t / reach as f64).cos());
                all += w;
                if (0..n).contains(&k) { let v = self.data[k as usize]; sum[0] += v[0] as f64 * w; sum[1] += v[1] as f64 * w; }
            }
            sum.map(|v| (v / all).round().clamp(-32768., 32767.) as i16)
        }).collect();
        Self { rate, loop_start: self.loop_start.map(|l| (l as f64 / step) as u32), data }
    }
    /// As a .wav file.
    pub fn wav(&self) -> Vec<u8> {
        let size = self.data.len() as u32 * 4;
        let mut o = b"RIFF".to_vec();
        o.extend((36 + size + if self.loop_start.is_some() { 68 } else { 0 }).to_le_bytes()); o.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0"); o.extend(self.rate.to_le_bytes()); o.extend((self.rate * 4).to_le_bytes()); o.extend(b"\x04\0\x10\0data"); o.extend(size.to_le_bytes());
        for v in self.data.iter().flatten() { o.extend(v.to_le_bytes()); }
        // where it repeats, as audio editors write it
        if let Some(l) = self.loop_start { o.extend(b"smpl"); for v in [60, 0, 0, 1_000_000_000 / self.rate.max(1), 60, 0, 0, 0, 1, 0, 0, 0, l, (self.data.len() as u32).saturating_sub(1), 0, 0] { o.extend(v.to_le_bytes()); } }
        o
    }
    pub fn seconds(&self) -> f32 { self.data.len() as f32 / self.rate as f32 }
    pub fn pack(&self) -> Result<Vec<u8>, String> { encode(&[0, 1].map(|c| self.data.iter().map(|x| x[c]).collect()), self.rate, self.loop_start) }
    /// The loudest sample in each of `n` equal parts, for drawing.
    pub fn outline(&self, n: usize) -> Vec<f32> {
        let step = (self.data.len() / n.max(1)).max(1);
        self.data.chunks(step).take(n).map(|c| c.iter().step_by(3).map(|x| x[0].unsigned_abs().max(x[1].unsigned_abs())).max().unwrap_or(0) as f32 / 32768.).collect()
    }
}
struct Voice { s: Arc<Sound>, at: Arc<AtomicUsize>, right: bool, volume: Arc<AtomicU32> }
impl Iterator for Voice {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let mut i = self.at.load(Relaxed);
        if i >= self.s.data.len() { i = self.s.loop_start? as usize; self.at.store(i, Relaxed); }
        let v = self.s.data.get(i)?[self.right as usize] as f32 / 32768. * f32::from_bits(self.volume.load(Relaxed));
        if self.right { _ = self.at.compare_exchange(i, i + 1, Relaxed, Relaxed); }
        self.right = !self.right;
        Some(v)
    }
}
impl Source for Voice {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> rodio::ChannelCount { rodio::ChannelCount::new(2).unwrap() }
    fn sample_rate(&self) -> rodio::SampleRate { rodio::SampleRate::new(self.s.rate).unwrap() }
    fn total_duration(&self) -> Option<std::time::Duration> { None }
}
/// The speaker: one song at a time.
#[derive(Default)]
pub struct Speaker { out: Option<rodio::MixerDeviceSink>, player: Option<rodio::Player>, at: Arc<AtomicUsize>, volume: Arc<AtomicU32> }
impl Speaker {
    pub fn volume(&self, v: f32) { self.volume.store(v.to_bits(), Relaxed); }
    pub fn play(&mut self, s: Arc<Sound>, from: usize) -> Result<(), String> {
        if self.out.is_none() {
            let mut o = rodio::DeviceSinkBuilder::open_default_sink().map_err(|_| "Windows has no speaker to play on".to_owned())?;
            o.log_on_drop(false);
            self.out = Some(o);
        }
        self.at = Arc::new(AtomicUsize::new(from));
        let p = rodio::Player::connect_new(self.out.as_ref().unwrap().mixer());
        p.append(Voice { s, at: self.at.clone(), right: false, volume: self.volume.clone() });
        self.player = Some(p);
        Ok(())
    }
    pub fn stop(&mut self) { self.player = None; }
    pub fn playing(&self) -> bool { self.player.as_ref().is_some_and(|p| !p.empty()) }
    pub fn at(&self) -> usize { self.at.load(Relaxed) }
    pub fn seek(&self, to: usize) { self.at.store(to, Relaxed); }
}
