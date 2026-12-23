//! A thread that does what it is given, in order.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{io, thread};

use tracing::warn;

/// How long the application may stay after its window for what is left to do.
const PATIENCE: Duration = Duration::from_secs(3);

type Job = Box<dyn FnOnce() + Send>;

pub struct Worker {
    /// `None` once the worker is dropped.
    jobs: Option<Sender<Job>>,
    left: Arc<AtomicUsize>,
    /// Closes when the thread has ended.
    end: Mutex<Receiver<()>>,
}

impl Worker {
    pub fn new(name: &str) -> io::Result<Self> {
        let (jobs, given) = mpsc::channel::<Job>();
        let (ended, end) = mpsc::channel::<()>();
        let left = Arc::new(AtomicUsize::new(0));
        let still_left = Arc::clone(&left);
        thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                for job in given {
                    job();
                    still_left.fetch_sub(1, Ordering::Relaxed);
                }
                drop(ended);
            })?;
        Ok(Self {
            jobs: Some(jobs),
            left,
            end: Mutex::new(end),
        })
    }

    pub fn run(&self, job: impl FnOnce() + Send + 'static) {
        self.left.fetch_add(1, Ordering::Relaxed);
        if let Some(jobs) = &self.jobs {
            // The thread lasts as long as this sender.
            let _ = jobs.send(Box::new(job));
        }
    }

    /// Waits until what it was given so far is done.
    pub fn catch_up(&self) {
        let (done, is_done) = mpsc::channel();
        self.run(move || {
            // Nobody else sends it.
            let _ = done.send(());
        });
        // It is over, one way or the other.
        let _ = is_done.recv();
    }

    /// Whether all is done.
    pub fn is_idle(&self) -> bool {
        self.left.load(Ordering::Relaxed) == 0
    }
}

/// Waits for what is left to do, within reason.
impl Drop for Worker {
    fn drop(&mut self) {
        self.jobs = None;
        let end = self.end.get_mut().unwrap_or_else(PoisonError::into_inner);
        if end.recv_timeout(PATIENCE) == Err(RecvTimeoutError::Timeout) {
            warn!("the application closes before all is done");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_given_is_done_in_order_and_before_the_end() -> io::Result<()> {
        let (done, is_done) = mpsc::channel();
        let worker = Worker::new("test")?;
        assert!(worker.is_idle());
        for index in 0..3 {
            let done = done.clone();
            worker.run(move || {
                thread::sleep(Duration::from_millis(20));
                let _ = done.send(index);
            });
        }
        assert!(!worker.is_idle());
        drop(worker);
        assert_eq!(is_done.try_iter().collect::<Vec<_>>(), [0, 1, 2]);
        Ok(())
    }
}
