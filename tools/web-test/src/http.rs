//! As much of HTTP as a local browser needs.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
};

use crate::Result;

/// A request whose body is not read yet.
pub struct Request<'a> {
    pub method: String,
    pub path: String,
    /// The length of the body in bytes.
    pub length: usize,
    reader: BufReader<&'a TcpStream>,
}

impl<'a> Request<'a> {
    /// Reads a request up to its body. `None` if the browser opened the
    /// connection ahead of time and closed it without a request.
    pub fn read(stream: &'a TcpStream) -> Result<Option<Request<'a>>> {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let mut parts = line.split_whitespace();
        let method = parts.next().ok_or("no method")?.to_owned();
        let path = parts.next().ok_or("no path")?.to_owned();
        let mut length = 0;
        for header in reader.by_ref().lines() {
            let header = header?;
            if header.is_empty() {
                break;
            }
            if let Some(size) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                length = size.trim().parse()?;
            }
        }
        Ok(Some(Request {
            method,
            path,
            length,
            reader,
        }))
    }

    pub fn body(&mut self) -> Result<Vec<u8>> {
        let mut body = vec![0; self.length];
        self.reader.read_exact(&mut body)?;
        Ok(body)
    }
}

pub fn send_file(mut stream: &TcpStream, mime: &str, bytes: &[u8]) -> Result<()> {
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    )?;
    stream.write_all(bytes)?;
    Ok(())
}

pub fn send_not_found(mut stream: &TcpStream) -> Result<()> {
    stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n")?;
    Ok(())
}
