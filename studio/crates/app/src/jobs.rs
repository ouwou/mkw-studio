//! Work off the UI thread.
use std::sync::mpsc::{Receiver, TryRecvError, channel};

pub struct Job<T> {
    pub name: String,
    rx: Receiver<T>,
}
impl<T: Send + 'static> Job<Result<T, String>> {
    pub fn start(ctx: &egui::Context, name: impl Into<String>, work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| Err("Something went wrong inside the studio while doing this.".into()));
            _ = tx.send(r);
            ctx.request_repaint();
        });
        Self { name: name.into(), rx }
    }
}
/// Takes the finished result out of an optional job.
pub fn finished<T: Send + 'static>(job: &mut Option<Job<Result<T, String>>>) -> Option<Result<T, String>> {
    let r = match job.as_ref()?.rx.try_recv() {
        Ok(x) => x,
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => Err("This stopped before it finished.".into()),
    };
    *job = None;
    Some(r)
}
