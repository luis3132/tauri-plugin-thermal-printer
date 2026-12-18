use crate::network::{
    print, print_with_timeout, read_status, read_status_with_timeout, NetworkAddress,
};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

fn parse(identifier: &str) -> Option<String> {
    NetworkAddress::parse(identifier).map(|address| address.to_string())
}

/// A printer on localhost that handles one connection with `serve`.
fn with_printer<T: Send>(
    host: &str,
    serve: impl FnOnce(TcpStream) -> T + Send,
    job: impl FnOnce(&NetworkAddress),
) -> T {
    let listener = TcpListener::bind((host.trim_matches(['[', ']']), 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let address = NetworkAddress::parse(&format!("{host}:{port}")).unwrap();
    thread::scope(|scope| {
        let printer = scope.spawn(move || serve(listener.accept().unwrap().0));
        job(&address);
        printer.join().unwrap()
    })
}

fn read_all(mut stream: TcpStream) -> Vec<u8> {
    let mut received = Vec::new();
    stream.read_to_end(&mut received).unwrap();
    received
}

#[test]
fn addresses_with_a_port_are_network_printers() {
    for identifier in [
        "192.168.1.50:9100",
        "printer.local:9100",
        "EPSON_TM-T20:9100",
        "localhost:1",
        "[fe80::1]:9100",
        "[fe80::1%wlan0]:65535",
    ] {
        assert_eq!(parse(identifier).as_deref(), Some(identifier));
    }
    assert_eq!(
        parse(" 10.0.0.7:9100\n").as_deref(),
        Some("10.0.0.7:9100"),
        "spaces around are ignored"
    );
}

#[test]
fn other_identifiers_are_not_network_printers() {
    for identifier in [
        "",
        "TM-T20II",
        "192.168.1.50",
        "192.168.1.50:",
        "192.168.1.50:+9100",
        "192.168.1.50:0",
        "192.168.1.50:65536",
        "192.168.1.300:9100",
        ":9100",
        "a..b:9100",
        "My printer:9100",
        // Without brackets there is no way to tell the port from the address.
        "fe80::1:9100",
        "[printer]:9100",
        "00:11:22:33:44:55",
        "VID:1155/PID:22339",
        "BLE:5E3A1B2C-0000-4000-8000-00805F9B34FB",
        "\\\\server\\printer",
        "usb://EPSON/TM-T20II",
    ] {
        assert_eq!(parse(identifier), None, "{identifier}");
    }
}

#[test]
fn the_whole_job_arrives() {
    let job: Vec<u8> = (0..3_000_000u32).map(|i| i as u8).collect();
    for host in ["127.0.0.1", "localhost"] {
        let received = with_printer(host, read_all, |address| print(address, &job).unwrap());
        assert!(received == job, "{} bytes arrived", received.len());
    }
}

#[test]
fn prints_over_ipv6() {
    if TcpListener::bind("[::1]:0").is_err() {
        eprintln!("skipped: this machine has no IPv6");
        return;
    }
    let received = with_printer("[::1]", read_all, |address| print(address, b"hi").unwrap());
    assert_eq!(received, b"hi");
}

/// Unread data makes the system reset the connection, and the end of the job is lost.
#[test]
fn a_printer_that_talks_back_gets_the_whole_job() {
    let job = vec![7; 200_000];
    let received = with_printer(
        "127.0.0.1",
        |mut stream| {
            stream.write_all(&[0x14, 0, 0, 0x0F]).unwrap();
            thread::sleep(Duration::from_millis(100));
            read_all(stream)
        },
        |address| print(address, &job).unwrap(),
    );
    assert!(received == job, "{} bytes arrived", received.len());
}

#[test]
fn a_printer_that_stops_reading_fails_instead_of_hanging() {
    let (done, wait) = std::sync::mpsc::channel::<()>();
    with_printer(
        "127.0.0.1",
        move |stream| {
            let _ = wait.recv();
            drop(stream);
        },
        |address| {
            let job = vec![0; 50_000_000];
            let err = print_with_timeout(address, &job, Duration::from_millis(200)).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::TimedOut);
            assert!(err.to_string().contains("stopped accepting data"), "{err}");
            drop(done);
        },
    );
}

#[test]
fn a_printer_that_is_off_is_reported_with_its_address() {
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let address = NetworkAddress::parse(&format!("127.0.0.1:{port}")).unwrap();
    let err = print(&address, b"x").unwrap_err().to_string();
    let expected = format!("Could not connect to the network printer 127.0.0.1:{port}: ");
    assert!(err.starts_with(&expected), "{err}");
}

/// Reads status requests and answers each one with what `answer` gives for it.
fn answer_status(mut stream: TcpStream, answer: impl Fn(u8) -> Vec<u8>) {
    let mut request = [0; 3];
    while stream.read_exact(&mut request).is_ok() {
        assert_eq!(request[..2], [0x10, 0x04]);
        stream.write_all(&answer(request[2])).unwrap();
    }
}

#[test]
fn reads_every_status_answer() {
    with_printer(
        "127.0.0.1",
        // Other data before the answer: XON and the start of an automatic report.
        |stream| {
            answer_status(stream, |request| {
                vec![
                    0x11,
                    0x14,
                    [0x1A, 0x16, 0x12, 0x72][usize::from(request) - 1],
                ]
            })
        },
        |address| {
            let replies = read_status(address).unwrap();
            assert_eq!(replies, [Some(0x1A), Some(0x16), Some(0x12), Some(0x72)]);
        },
    );
}

#[test]
fn status_requests_without_an_answer_are_skipped() {
    with_printer(
        "127.0.0.1",
        |stream| {
            answer_status(stream, |request| match request {
                1 | 4 => vec![0x12],
                _ => vec![],
            })
        },
        |address| {
            let replies = read_status_with_timeout(address, Duration::from_millis(200)).unwrap();
            assert_eq!(replies, [Some(0x12), None, None, Some(0x12)]);
        },
    );
}

#[test]
fn a_printer_that_hangs_up_has_no_status() {
    with_printer(
        "127.0.0.1",
        |mut stream| {
            stream.read_exact(&mut [0; 3]).unwrap();
        },
        |address| assert!(read_status(address).is_err()),
    );
}
