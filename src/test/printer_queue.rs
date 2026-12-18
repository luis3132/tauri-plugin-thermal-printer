use crate::printer_queue::PrinterQueues;
use std::io::ErrorKind;
use std::sync::mpsc;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

/// Waits until `printer` has `jobs` jobs, so each test controls the arrival order.
fn wait_for_jobs(queues: &PrinterQueues, printer: &str, jobs: usize) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while queues.jobs(printer) != jobs {
        assert!(Instant::now() < deadline, "the job never joined the queue");
        thread::yield_now();
    }
}

#[test]
fn jobs_for_one_printer_run_one_at_a_time_and_in_order() {
    let queues = PrinterQueues::new();
    let printed = Mutex::new(Vec::new());

    thread::scope(|scope| {
        let first = queues.wait_turn("AA:BB").unwrap();
        for job in 1..=4 {
            let (queues, printed) = (&queues, &printed);
            scope.spawn(move || {
                let _turn = queues.wait_turn("AA:BB").unwrap();
                printed.lock().unwrap().push((job, "start"));
                thread::yield_now();
                printed.lock().unwrap().push((job, "end"));
            });
            wait_for_jobs(queues, "aa:bb", job + 1);
        }
        assert!(printed.lock().unwrap().is_empty(), "nobody starts early");
        drop(first);
    });

    let expected: Vec<_> = (1..=4)
        .flat_map(|job| [(job, "start"), (job, "end")])
        .collect();
    assert_eq!(*printed.lock().unwrap(), expected);
    assert_eq!(queues.jobs("aa:bb"), 0, "finished queues are removed");
}

#[test]
fn different_printers_do_not_wait_for_each_other() {
    let queues = PrinterQueues::with_timeout(Duration::ZERO);
    let _a = queues.wait_turn("AA:BB").unwrap();
    assert!(queues.wait_turn("192.168.1.50:9100").is_ok());
}

#[test]
fn the_same_printer_is_recognized_whatever_the_case() {
    let queues = PrinterQueues::with_timeout(Duration::ZERO);
    let _turn = queues.wait_turn("AA:BB").unwrap();
    assert!(queues.wait_turn(" aa:bb").is_err());
}

#[test]
fn a_stuck_job_does_not_block_later_ones_forever() {
    let queues = PrinterQueues::with_timeout(Duration::from_millis(20));
    let stuck = queues.wait_turn("printer").unwrap();

    let err = queues.wait_turn("printer").err().unwrap();
    assert_eq!(err.kind(), ErrorKind::TimedOut);
    assert_eq!(queues.jobs("printer"), 1, "the job that gave up has left");

    drop(stuck);
    assert!(queues.wait_turn("printer").is_ok());
}

#[test]
fn a_job_that_panics_frees_the_printer() {
    let queues = PrinterQueues::with_timeout(Duration::ZERO);
    let (sender, receiver) = mpsc::channel();
    thread::scope(|scope| {
        let job = scope.spawn(|| {
            let _turn = queues.wait_turn("printer").unwrap();
            sender.send(()).unwrap();
            panic!("expected by the test");
        });
        receiver.recv().unwrap();
        assert!(job.join().is_err());
    });
    assert!(queues.wait_turn("printer").is_ok());
}
