use std::collections::{HashMap, VecDeque};
use std::io::{Error, ErrorKind};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long a job waits while the one at the front of its queue does not finish.
/// Long enough for a big image over a slow BLE link.
const STUCK_AFTER: Duration = Duration::from_secs(5 * 60);

/// One queue per printer, so that jobs sent at the same time to the same printer run
/// one after another, in order. Jobs for different printers do not wait for each other.
///
/// Every job sent directly to a printer opens its own connection: two at once compete for
/// it or mix on paper. Not needed on desktop for the system's printers, which already have
/// their own queue.
pub(crate) struct PrinterQueues {
    state: Mutex<State>,
    changed: Condvar,
    stuck_after: Duration,
}

#[derive(Default)]
struct State {
    next_job: u64,
    /// Jobs of each printer in order of arrival; the first one is printing.
    queues: HashMap<String, VecDeque<u64>>,
}

impl State {
    fn front(&self, printer: &str) -> Option<u64> {
        self.queues.get(printer)?.front().copied()
    }

    fn remove(&mut self, printer: &str, job: u64) {
        if let Some(queue) = self.queues.get_mut(printer) {
            queue.retain(|queued| *queued != job);
            if queue.is_empty() {
                self.queues.remove(printer);
            }
        }
    }
}

impl PrinterQueues {
    pub(crate) fn new() -> Self {
        Self::with_timeout(STUCK_AFTER)
    }

    pub(crate) fn with_timeout(stuck_after: Duration) -> Self {
        Self {
            state: Mutex::default(),
            changed: Condvar::new(),
            stuck_after,
        }
    }

    /// Blocks until it is this job's turn. The printer is busy until the returned value
    /// is dropped. Fails if the job at the front takes longer than the limit, so that one
    /// that never finishes does not block the printer's later jobs forever.
    pub(crate) fn wait_turn(&self, identifier: &str) -> std::io::Result<PrinterTurn<'_>> {
        // MAC addresses, BLE ids and paired names are all case-insensitive.
        let printer = identifier.trim().to_lowercase();

        let mut state = self.lock();
        let job = state.next_job;
        state.next_job += 1;
        state
            .queues
            .entry(printer.clone())
            .or_default()
            .push_back(job);

        loop {
            let front = state.front(&printer);
            if front == Some(job) {
                return Ok(PrinterTurn {
                    queues: self,
                    printer,
                    job,
                });
            }

            let (guard, wait) = self
                .changed
                .wait_timeout_while(state, self.stuck_after, |state| {
                    state.front(&printer) == front
                })
                .unwrap_or_else(PoisonError::into_inner);
            state = guard;
            if wait.timed_out() {
                state.remove(&printer, job);
                return Err(Error::new(
                    ErrorKind::TimedOut,
                    "The printer is still busy with a previous job",
                ));
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn jobs(&self, printer: &str) -> usize {
        self.lock().queues.get(printer).map_or(0, VecDeque::len)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The right to print on a printer. Dropping it lets the next job start.
pub(crate) struct PrinterTurn<'a> {
    queues: &'a PrinterQueues,
    printer: String,
    job: u64,
}

impl Drop for PrinterTurn<'_> {
    fn drop(&mut self) {
        self.queues.lock().remove(&self.printer, self.job);
        self.queues.changed.notify_all();
    }
}
