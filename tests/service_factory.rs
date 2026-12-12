//! A server started through `HttpServiceFactory` must serve its connections.
//!
//! `HttpServiceFactory::start` passes each connection's socket number to
//! `may::coroutine::Builder::id`. Since `may` 0.3.52 an id that does not name
//! a worker is rejected, so with fewer workers than the socket number the
//! spawn failed and the accept loop ended on the first connection.

use may_minihttp::{HttpService, HttpServiceFactory, Request, Response};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

struct Hello;

impl HttpService for Hello {
    fn call(&mut self, _req: Request, rsp: &mut Response) -> io::Result<()> {
        rsp.body("hello");
        Ok(())
    }
}

struct Factory;

impl HttpServiceFactory for Factory {
    type Service = Hello;

    fn new_service(&self, _id: usize) -> Hello {
        Hello
    }
}

fn get(addr: &str) -> io::Result<String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut stream = loop {
        match TcpStream::connect(addr) {
            Ok(stream) => break stream,
            Err(e) if Instant::now() > deadline => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")?;
    let mut buf = [0u8; 512];
    let n = stream.read(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf[..n]).into_owned())
}

#[test]
fn factory_serves_connections_with_fewer_workers_than_sockets() {
    // Every socket number is at least 3 (after stdin, stdout and stderr), so
    // with two workers no connection's socket number names a worker.
    may::config().set_workers(2);

    let addr = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().to_string()
    };
    let _server = Factory.start(&addr).unwrap();

    for i in 0..8 {
        let response = get(&addr).unwrap_or_else(|e| panic!("connection {i}: no response: {e}"));
        assert!(
            response.starts_with("HTTP/1.1 200"),
            "connection {i}: unexpected response: {response:?}"
        );
    }
}
