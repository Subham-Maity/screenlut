//! What a monitor still has to do. Reading everything takes ten seconds and more, because each
//! question needs its time. So what the user wants always goes first, and reading can be stopped.

use super::targets::Target;
use super::Feature;
use std::collections::VecDeque;
use std::sync::mpsc::Receiver;
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum Job {
    Read,
    Set(Feature, i32),
    /// Every old value that is changed now, and these
    Restore(Vec<(Feature, i32)>),
    /// Everything a profile wants
    Apply(Vec<(Feature, i32)>),
    /// Windows gave the display another name
    Moved(Target),
}

/// A slider sends many values. Only the one it stops at is written.
const QUIET: Duration = Duration::from_millis(300);

pub struct Queue {
    inbox: Receiver<Job>,
    waiting: VecDeque<Job>,
    /// A slider may still be moving
    moving: bool,
}

impl Queue {
    pub fn new(inbox: Receiver<Job>) -> Self {
        Self {
            inbox,
            waiting: VecDeque::new(),
            moving: false,
        }
    }

    /// The newest wish wins. What it makes pointless is dropped.
    pub fn add(&mut self, job: Job) {
        match &job {
            Job::Read => self.waiting.retain(|j| !matches!(j, Job::Read)),
            Job::Set(feature, _) => {
                self.moving = true;
                self.waiting
                    .retain(|j| !matches!(j, Job::Set(f, _) if f == feature));
            }
            Job::Apply(_) => self
                .waiting
                .retain(|j| !matches!(j, Job::Set(..) | Job::Apply(_))),
            Job::Restore(_) => self
                .waiting
                .retain(|j| !matches!(j, Job::Set(..) | Job::Apply(_))),
            Job::Moved(_) => {}
        }
        self.waiting.push_back(job);
    }

    fn take_in(&mut self) {
        while let Ok(job) = self.inbox.try_recv() {
            self.add(job);
        }
    }

    /// Something more important than reading is waiting.
    pub fn is_urgent(&mut self) -> bool {
        self.take_in();
        self.waiting.iter().any(|j| !matches!(j, Job::Read))
    }

    /// Waits for the next thing to do. `None` at the end of the program.
    pub fn next(&mut self) -> Option<Job> {
        loop {
            self.take_in();
            let first = |j: &Job| !matches!(j, Job::Read);
            let Some(at) = self.waiting.iter().position(first) else {
                if let Some(read) = self.waiting.pop_front() {
                    return Some(read);
                }
                let job = self.inbox.recv().ok()?;
                self.add(job);
                continue;
            };
            if self.moving && matches!(self.waiting[at], Job::Set(..)) {
                match self.inbox.recv_timeout(QUIET) {
                    Ok(job) => self.add(job),
                    Err(_) => self.moving = false,
                }
                continue;
            }
            return self.waiting.remove(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn order(jobs: Vec<Job>) -> Vec<String> {
        let (send, inbox) = channel();
        for job in jobs {
            send.send(job).unwrap();
        }
        drop(send);
        let mut queue = Queue::new(inbox);
        std::iter::from_fn(|| queue.next())
            .map(|job| format!("{job:?}"))
            .collect()
    }

    #[test]
    fn wishes_go_before_reading() {
        let profile = Job::Apply(vec![(Feature::Brightness, 31)]);
        assert_eq!(
            order(vec![Job::Read, Job::Restore(vec![]), Job::Read, profile]),
            ["Restore([])", "Apply([(Brightness, 31)])", "Read"]
        );
    }

    #[test]
    fn only_the_newest_wish_counts() {
        let profile = |value| Job::Apply(vec![(Feature::Brightness, value)]);
        let slider = |value| Job::Set(Feature::Contrast, value);
        assert_eq!(
            order(vec![
                slider(1),
                profile(1),
                profile(2),
                slider(2),
                slider(3)
            ]),
            ["Apply([(Brightness, 2)])", "Set(Contrast, 3)"]
        );
        // After a reset nothing of the time before it may come back
        assert_eq!(
            order(vec![profile(1), slider(1), Job::Restore(vec![])]),
            ["Restore([])"]
        );
    }

    #[test]
    fn a_wish_is_noticed_while_reading() {
        let (send, inbox) = channel();
        let mut queue = Queue::new(inbox);
        send.send(Job::Read).unwrap();
        assert!(!queue.is_urgent());
        send.send(Job::Apply(vec![])).unwrap();
        assert!(queue.is_urgent());
        assert!(matches!(queue.next(), Some(Job::Apply(_))));
        assert!(!queue.is_urgent());
    }
}
