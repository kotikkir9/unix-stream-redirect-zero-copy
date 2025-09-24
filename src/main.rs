use std::{
    fs::OpenOptions,
    io::{Write, stdin, stdout},
    net::{TcpListener, TcpStream},
    os::fd::{AsFd, AsRawFd},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use nix::fcntl::SpliceFFlags;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        eprintln!("Please provide in which mode the program should start: server | client");
        std::process::exit(1);
    }

    match args[1].as_str() {
        "server" => server(),
        "client" => client(),
        invalid => {
            eprintln!("Invalid mode \"{invalid}\".");
            std::process::exit(1);
        }
    }
}

fn server() {
    let server = TcpListener::bind("0.0.0.0:8080").unwrap();
    println!("Listening on 0.0.0.0:8080...");

    loop {
        let (mut stream, addr) = server.accept().unwrap();
        println!("Accepted connection from {}", addr);

        stream.set_nonblocking(true).unwrap();

        loop {
            match stream.write_all(b"Hello from server!\n") {
                Ok(_) => {
                    let unix_ts = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_secs();

                    println!("{unix_ts}: message sent to the client!");
                }
                Err(err) => {
                    eprintln!("Stream write error: {:?}", err);
                    break;
                }
            }

            thread::sleep(Duration::from_secs(1));
        }
    }
}

fn client() {
    let stdin = stdin();
    let mut stdout = stdout();
    let mut buffer = String::new();
    let mut stream = TcpStream::connect("localhost:8080").unwrap();

    loop {
        buffer.clear();
        stdout.write_all(b"> ").unwrap();
        stdout.flush().unwrap();
        stdin.read_line(&mut buffer).unwrap();

        match buffer.trim() {
            "bytes" => check_bytes_available(&mut stream),
            "flush" => flush_buffer(&mut stream),
            "exit" => {
                drop(stream);
                break;
            }
            _ => (),
        }
    }
}

fn flush_buffer(stream: &mut TcpStream) {
    const FILE: &str = "/dev/null";

    let dest = OpenOptions::new()
        .create(true)
        .write(true)
        .open(FILE)
        .unwrap();

    let (r, w) = nix::unistd::pipe().unwrap();

    let n =
        nix::fcntl::splice(stream.as_fd(), None, &w, None, 65536, SpliceFFlags::empty()).unwrap();

    if n == 0 {
        return;
    }

    let mut remaining = n;

    while remaining > 0 {
        let written = nix::fcntl::splice(
            &r,
            None,
            dest.as_fd(),
            None,
            remaining,
            SpliceFFlags::empty(),
        )
        .unwrap();

        println!("{} written to file", written);

        if written == 0 {
            break;
        }

        remaining -= written;
    }

    println!("{} bytes moved from TCP receive buffer", n);
}

fn check_bytes_available(stream: &mut TcpStream) {
    let mut count: nix::libc::c_int = 0;
    let fd = stream.as_raw_fd();
    let ret = unsafe { nix::libc::ioctl(fd, nix::libc::FIONREAD, &mut count) };

    if ret == -1 {
        println!("error: {}", std::io::Error::last_os_error());
    } else {
        println!("{} bytes available", count);
    }
}
