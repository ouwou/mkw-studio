//! Things that take their time. A task is written from top to bottom, and waits where it has to:
//!
//! ```ignore
//! task::run(async move {
//!     announce!("{who} is falling asleep");
//!     task::wait(3.).await;
//!     while who.speed() > 1. { who.set_speed(who.speed() * 0.9); task::frame().await; }
//!     task::until(|| who.place() == 1).await;
//!     who.start(Power::Star);
//! });
//! task::after(5., || sound::play(Sound::ALARM));
//! ```
//!
//! A task begun during a race ends with it, and stands still while the game is paused. It can't hold on to the mod itself (`self`),
//! only to copies: what both need goes into an `Rc<Cell<…>>`, or into the mod's own frames.
use crate::{boxed::Box, host, race, time::{self, Timer}, vec::Vec};
use core::{future::Future, pin::Pin, task::{Context, Poll, Waker}};

struct Task { id: u32, owner: u32, race: bool, work: Pin<Box<dyn Future<Output = ()>>> }
static mut TASKS: Vec<Task> = Vec::new();
static mut NEXT: u32 = 1;
static mut STOPPED: Vec<u32> = Vec::new();
fn tasks() -> &'static mut Vec<Task> { unsafe { &mut *&raw mut TASKS } }
fn stopped() -> &'static mut Vec<u32> { unsafe { &mut *&raw mut STOPPED } }

/// A task that was begun. Dropping this doesn't end it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Handle(u32);
impl Handle {
    /// Ends it where it is.
    pub fn stop(self) { if self.0 != 0 { stopped().push(self.0); } }
}
fn begin(work: Pin<Box<dyn Future<Output = ()>>>) -> Handle {
    unsafe {
        let id = NEXT;
        NEXT += 1;
        tasks().push(Task { id, owner: host::who(), race: race::active(), work });
        Handle(id)
    }
}
/// Begins a task: `task::run(async move { … })`. Its first part runs in this frame, after the mod's own functions.
pub fn run(work: impl Future<Output = ()> + 'static) -> Handle { begin(Box::pin(work)) }
/// Does something so many seconds from now.
pub fn after(seconds: f32, f: impl FnOnce() + 'static) -> Handle { let t = Timer::seconds(seconds); run(async move { until_over(t).await; f() }) }
/// Does something every so many seconds, the first time after that long, until it answers `false`.
pub fn every<R: Again>(seconds: f32, mut f: impl FnMut() -> R + 'static) -> Handle { run(async move { loop { wait(seconds).await; if !f().again() { break; } } }) }
/// What [`every`] may be given back: nothing to go on for good, or whether to go on.
pub trait Again { #[doc(hidden)] fn again(self) -> bool; }
impl Again for () { fn again(self) -> bool { true } }
impl Again for bool { fn again(self) -> bool { self } }

/// Waits so many seconds: `task::wait(2.).await`.
pub async fn wait(seconds: f32) { until_over(Timer::seconds(seconds)).await }
async fn until_over(t: Timer) { until(move || !t.running()).await }
/// Waits for the next frame.
pub async fn frame() { let now = time::clock(); until(move || time::clock() != now).await }
/// Waits until something is so. It's looked at once a frame.
pub fn until<F: FnMut() -> bool + Unpin>(f: F) -> Until<F> { Until(f) }
#[doc(hidden)]
pub struct Until<F>(F);
impl<F: FnMut() -> bool + Unpin> Future for Until<F> {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context) -> Poll<()> { if (self.0)() { Poll::Ready(()) } else { Poll::Pending } }
}

/// Carries every task on by one frame.
pub(crate) fn go_on() {
    let (racing, paused) = (race::active(), race::paused());
    let mut waiting = core::mem::take(tasks());
    waiting.retain_mut(|t| {
        if t.race && !racing || stopped().contains(&t.id) { return false; }
        if t.race && paused { return true; }
        let mut done = false;
        // a task that fails takes its mod with it, and isn't asked again
        host::guarded(t.owner, || done = t.work.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_ready()) && !done
    });
    stopped().clear();
    // those begun meanwhile come after
    waiting.append(tasks());
    *tasks() = waiting;
}
pub(crate) fn race_over() { tasks().retain(|t| !t.race) }
