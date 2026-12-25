//! Threads that read what a view asks for: first what it cannot do without, and
//! when nobody waits, what it may ask for next.

use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

/// What the threads do, which the application decides.
pub trait Read: Send + Sync + 'static {
    /// Something that the view waits for, with the way to answer it.
    type Asked: Send;
    /// Something to have ready before it is asked for.
    type Ahead: Send;

    /// Whether it goes before the others.
    fn is_first(asked: &Self::Asked) -> bool;

    /// Whether the view still waits for it, asked just before it is read.
    fn is_wanted(asked: &Self::Asked) -> bool;

    fn answer(&self, asked: Self::Asked);

    fn prepare(&self, ahead: Self::Ahead);
}

/// How many threads there are.
#[derive(Debug, Clone, Copy)]
pub struct Count {
    pub threads: usize,
    /// How many of them answer at once what does not go first.
    pub others: usize,
}

/// The threads end with it, once they have done what they are doing.
pub struct Readers<R: Read>(Arc<Inner<R>>);

struct Inner<R: Read> {
    read: R,
    waiting: Mutex<Waiting<R>>,
    more: Condvar,
    others: usize,
}

struct Waiting<R: Read> {
    first: VecDeque<R::Asked>,
    others: VecDeque<R::Asked>,
    /// How many of the others are read now.
    others_read: usize,
    ahead: VecDeque<R::Ahead>,
    is_closed: bool,
}

enum Task<R: Read> {
    First(R::Asked),
    Other(R::Asked),
    Prepare(R::Ahead),
}

impl<R: Read> Readers<R> {
    pub fn open(read: R, count: Count) -> io::Result<Self> {
        let readers = Self(Arc::new(Inner {
            read,
            waiting: Mutex::new(Waiting {
                first: VecDeque::new(),
                others: VecDeque::new(),
                others_read: 0,
                ahead: VecDeque::new(),
                is_closed: false,
            }),
            more: Condvar::new(),
            others: count.others,
        }));
        for _ in 0..count.threads {
            let inner = Arc::clone(&readers.0);
            thread::Builder::new()
                .name("readers".to_owned())
                .spawn(move || {
                    while let Some(task) = inner.next() {
                        inner.perform(task);
                    }
                })?;
        }
        Ok(readers)
    }

    /// What the threads read from.
    pub fn read(&self) -> &R {
        &self.0.read
    }

    pub fn ask(&self, asked: R::Asked) {
        let mut waiting = self.0.lock();
        if R::is_first(&asked) {
            waiting.first.push_back(asked);
        } else {
            waiting.others.push_back(asked);
        }
        drop(waiting);
        self.0.more.notify_one();
    }

    /// Prepares these when there is nothing else to do; and nothing any more of
    /// what was to be prepared before.
    pub fn prepare(&self, ahead: impl IntoIterator<Item = R::Ahead>) {
        let ahead = ahead.into_iter().collect();
        self.0.lock().ahead = ahead;
        self.0.more.notify_all();
    }
}

impl<R: Read> Drop for Readers<R> {
    fn drop(&mut self) {
        self.0.lock().is_closed = true;
        self.0.more.notify_all();
    }
}

impl<R: Read> Inner<R> {
    fn lock(&self) -> MutexGuard<'_, Waiting<R>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What to do now; `None` once the readers are closed.
    fn next(&self) -> Option<Task<R>> {
        let mut waiting = self.lock();
        loop {
            if waiting.is_closed {
                return None;
            }
            if let Some(asked) = waiting.first.pop_front() {
                if R::is_wanted(&asked) {
                    return Some(Task::First(asked));
                }
            } else if waiting.others_read < self.others
                && let Some(asked) = waiting.others.pop_front()
            {
                if R::is_wanted(&asked) {
                    waiting.others_read += 1;
                    return Some(Task::Other(asked));
                }
            } else if let Some(ahead) = waiting.ahead.pop_front() {
                return Some(Task::Prepare(ahead));
            } else {
                waiting = self
                    .more
                    .wait(waiting)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    fn perform(&self, task: Task<R>) {
        match task {
            Task::First(asked) => self.read.answer(asked),
            Task::Prepare(ahead) => self.read.prepare(ahead),
            Task::Other(asked) => {
                self.read.answer(asked);
                self.lock().others_read -= 1;
                self.more.notify_one();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::time::Duration;

    use super::*;

    /// Tells what it reads, and waits to be let on when it is asked to stay.
    struct Told {
        done: Sender<&'static str>,
        gate: Mutex<Receiver<()>>,
    }

    impl Read for Told {
        type Asked = &'static str;
        type Ahead = &'static str;

        fn is_first(asked: &&'static str) -> bool {
            asked.starts_with("page")
        }

        fn is_wanted(asked: &&'static str) -> bool {
            !asked.ends_with("left")
        }

        fn answer(&self, asked: &'static str) {
            let _ = self.done.send(asked);
            if asked.ends_with("slow") {
                let gate = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
                let _ = gate.recv();
            }
        }

        fn prepare(&self, ahead: &'static str) {
            let _ = self.done.send(ahead);
        }
    }

    type Opened = (Readers<Told>, Receiver<&'static str>, Sender<()>);

    fn open(count: Count) -> io::Result<Opened> {
        let (done, told) = mpsc::channel();
        let (open, gate) = mpsc::channel();
        let gate = Mutex::new(gate);
        let readers = Readers::open(Told { done, gate }, count)?;
        Ok((readers, told, open))
    }

    #[test]
    fn what_goes_first_is_read_before_the_others_and_what_comes_next()
    -> Result<(), Box<dyn std::error::Error>> {
        let count = Count {
            threads: 1,
            others: 1,
        };
        let (readers, told, gate) = open(count)?;
        readers.ask("cover slow");
        assert_eq!(told.recv()?, "cover slow");
        readers.prepare(["forgotten"]);
        readers.prepare(["next 1", "next 2"]);
        for asked in ["cover", "cover left", "page 1", "page left", "page 2"] {
            readers.ask(asked);
        }
        gate.send(())?;
        let read: Vec<_> = told.iter().take(5).collect();
        assert_eq!(read, ["page 1", "page 2", "cover", "next 1", "next 2"]);
        drop(readers);
        assert!(told.recv().is_err(), "the threads have not ended");
        Ok(())
    }

    #[test]
    fn slow_covers_leave_a_thread_to_the_pages() -> Result<(), Box<dyn std::error::Error>> {
        let count = Count {
            threads: 2,
            others: 1,
        };
        let (readers, told, gate) = open(count)?;
        readers.ask("cover slow");
        readers.ask("cover");
        assert_eq!(told.recv()?, "cover slow");
        assert!(told.recv_timeout(Duration::from_millis(20)).is_err());
        readers.ask("page");
        assert_eq!(told.recv()?, "page");
        gate.send(())?;
        assert_eq!(told.recv()?, "cover");
        Ok(())
    }
}
