//! The Chrome DevTools Protocol over `--remote-debugging-pipe`. Chromium reads
//! JSON commands from its file descriptor 3 and writes responses and events to
//! its file descriptor 4. A NUL byte ends each message.
//!
//! Both tools, `ui-fixtures` and `web-test`, include this file by path.

use std::{
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, RawFd},
        raw::c_int,
        unix::process::CommandExt,
    },
    process::{Child, Command},
    sync::{
        Arc, Mutex,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::Duration,
};

use serde_json::{Value, json};

unsafe extern "C" {
    fn dup2(old: c_int, new: c_int) -> c_int;
    fn fcntl(fd: c_int, command: c_int, ...) -> c_int;
}

/// Linux's `F_DUPFD_CLOEXEC`.
const F_DUPFD_CLOEXEC: c_int = 1030;

/// Reads one message. `buffer` keeps what was read past its end for the next
/// call. Fails at the end of the stream.
pub fn read_message(reader: &mut impl Read, buffer: &mut Vec<u8>) -> Result<Value, String> {
    loop {
        if let Some(end) = buffer.iter().position(|&byte| byte == 0) {
            let message: Vec<u8> = buffer.drain(..=end).collect();
            return serde_json::from_slice(&message[..end])
                .map_err(|error| format!("bad message from Chromium: {error}"));
        }
        let mut chunk = [0; 65536];
        let read = reader
            .read(&mut chunk)
            .map_err(|error| format!("cannot read from Chromium: {error}"))?;
        if read == 0 {
            return Err("Chromium closed the pipe (did it time out or crash?)".into());
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
}

/// Writes `message` with the NUL byte that ends it.
pub fn write_message(writer: &mut impl Write, message: &Value) -> Result<(), String> {
    let mut bytes = serde_json::to_vec(message).expect("a JSON value always serializes");
    bytes.push(0);
    writer
        .write_all(&bytes)
        .and_then(|()| writer.flush())
        .map_err(|error| format!("cannot write to Chromium: {error}"))
}

/// A connection to a browser. Commands go to `writer`. Responses and events
/// come from `reader`.
pub struct Connection<R, W> {
    reader: R,
    writer: W,
    buffer: Vec<u8>,
    next_id: u64,
    /// Events read while waiting for a response, oldest first.
    events: Vec<Value>,
    /// The ids of the animations that the `Animation` domain reported. They
    /// include those in user-agent shadow trees, which `getAnimations` leaves
    /// out.
    pub animations: Vec<String>,
}

impl<R: Read, W: Write> Connection<R, W> {
    pub fn new(reader: R, writer: W) -> Self {
        Self {
            reader,
            writer,
            buffer: Vec::new(),
            next_id: 0,
            events: Vec::new(),
            animations: Vec::new(),
        }
    }

    /// Keeps the id of the animation if `message` is an event about one.
    fn note_animation(&mut self, message: &Value) {
        let id = match message["method"].as_str() {
            Some("Animation.animationCreated") => &message["params"]["id"],
            Some("Animation.animationStarted") => &message["params"]["animation"]["id"],
            _ => return,
        };
        if let Some(id) = id.as_str()
            && !self.animations.iter().any(|known| known == id)
        {
            self.animations.push(id.to_owned());
        }
    }

    /// Sends a command and returns its result. It goes to the page of
    /// `session`, or without one to the browser.
    pub fn send(
        &mut self,
        method: &str,
        params: Value,
        session: Option<&str>,
    ) -> Result<Value, String> {
        self.next_id += 1;
        let id = self.next_id;
        let mut message = json!({ "id": id, "method": method, "params": params });
        if let Some(session) = session {
            message["sessionId"] = session.into();
        }
        write_message(&mut self.writer, &message)?;
        loop {
            let message = read_message(&mut self.reader, &mut self.buffer)?;
            self.note_animation(&message);
            if message["id"].is_null() {
                self.events.push(message);
            } else if message["id"] == id {
                if !message["error"].is_null() {
                    return Err(format!("{method} failed: {}", message["error"]));
                }
                return Ok(message["result"].clone());
            }
        }
    }

    /// Attaches to the browser's first page and returns the id of the session,
    /// for [`send`](Self::send).
    pub fn attach_to_page(&mut self) -> Result<String, String> {
        let targets = self.send("Target.getTargets", json!({}), None)?;
        let targets = &targets["targetInfos"];
        let page = targets
            .as_array()
            .ok_or_else(|| format!("expected a list, found {targets}"))?
            .iter()
            .find(|target| target["type"] == "page")
            .and_then(|target| target["targetId"].as_str())
            .ok_or("Chromium has no page")?;
        let attached = self.send(
            "Target.attachToTarget",
            json!({ "targetId": page, "flatten": true }),
            None,
        )?;
        let session = attached["sessionId"]
            .as_str()
            .ok_or("Chromium gave no session")?;
        Ok(session.to_owned())
    }

    /// Waits for the event `method` and drops the events up to it. An event
    /// that came while a command waited for its response counts too.
    pub fn wait_for(&mut self, method: &str) -> Result<Value, String> {
        if let Some(index) = self
            .events
            .iter()
            .position(|event| event["method"] == method)
        {
            let event = self.events[index]["params"].clone();
            self.events.drain(..=index);
            return Ok(event);
        }
        self.events.clear();
        loop {
            let message = read_message(&mut self.reader, &mut self.buffer)?;
            self.note_animation(&message);
            if message["method"] == method {
                return Ok(message["params"].clone());
            }
        }
    }
}

/// A browser started with `--remote-debugging-pipe`. It is killed if it runs
/// longer than its time, and when this is dropped.
pub struct Browser {
    pub connection: Connection<io::PipeReader, io::PipeWriter>,
    child: Arc<Mutex<Child>>,
    stop: Sender<()>,
}

impl Browser {
    /// Starts `command` with the pipes on its file descriptors 3 and 4, and
    /// kills it after `timeout`, which ends any read from it.
    pub fn start(mut command: Command, timeout: Duration) -> Result<Browser, String> {
        let io = |error: io::Error| format!("cannot start Chromium: {error}");
        let (commands, to_browser) = io::pipe().map_err(io)?;
        let (from_browser, responses) = io::pipe().map_err(io)?;
        let (commands_fd, responses_fd): (RawFd, RawFd) =
            (commands.as_raw_fd(), responses.as_raw_fd());
        // SAFETY: between fork and exec only `fcntl` and `dup2` run, which
        // are async-signal-safe. Both descriptors are first copied to numbers
        // from 10 on, so that moving one to 3 cannot overwrite the other.
        // `dup2` clears close-on-exec on 3 and 4.
        unsafe {
            command.pre_exec(move || {
                let read = fcntl(commands_fd, F_DUPFD_CLOEXEC, 10);
                let write = fcntl(responses_fd, F_DUPFD_CLOEXEC, 10);
                if read < 0 || write < 0 || dup2(read, 3) < 0 || dup2(write, 4) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn().map_err(io)?;
        // These are Chromium's ends. They are closed here so that a read ends
        // when Chromium exits.
        drop((commands, responses));
        let child = Arc::new(Mutex::new(child));
        let (stop, stopped) = mpsc::channel();
        let watched = Arc::clone(&child);
        thread::spawn(move || {
            if stopped.recv_timeout(timeout) == Err(RecvTimeoutError::Timeout) {
                let _ = watched.lock().unwrap().kill();
            }
        });
        Ok(Browser {
            connection: Connection::new(from_browser, to_browser),
            child,
            stop,
        })
    }

    /// Asks the browser to close and waits until it has exited.
    pub fn close(mut self) -> Result<(), String> {
        let closed = self.connection.send("Browser.close", json!({}), None);
        // The thread that kills the browser after its time still runs, so
        // this ends.
        let status = loop {
            if let Some(status) = self
                .child
                .lock()
                .unwrap()
                .try_wait()
                .map_err(|e| e.to_string())?
            {
                break status;
            }
            thread::sleep(Duration::from_millis(20));
        };
        let _ = self.stop.send(());
        closed?;
        if !status.success() {
            return Err(format!("Chromium failed: {status}"));
        }
        Ok(())
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        let mut child = self.child.lock().unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reader that gives at most `step` bytes at a time.
    struct Pieces {
        bytes: Vec<u8>,
        at: usize,
        step: usize,
    }

    impl Read for Pieces {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            let end = (self.at + self.step).min(self.bytes.len());
            let count = (end - self.at).min(out.len());
            out[..count].copy_from_slice(&self.bytes[self.at..self.at + count]);
            self.at += count;
            Ok(count)
        }
    }

    #[test]
    fn messages_end_with_a_nul_and_are_read_back_whatever_the_reads_split() {
        let messages = [
            json!({ "id": 1, "result": { "a": "b\u{0}c" } }),
            json!({}),
            json!([1, "é"]),
        ];
        let mut bytes = Vec::new();
        for message in &messages {
            write_message(&mut bytes, message).unwrap();
        }
        assert_eq!(bytes.iter().filter(|&&byte| byte == 0).count(), 3);
        for step in [1, 2, 7, 1000] {
            let mut reader = Pieces {
                bytes: bytes.clone(),
                at: 0,
                step,
            };
            let mut buffer = Vec::new();
            for message in &messages {
                assert_eq!(
                    &read_message(&mut reader, &mut buffer).unwrap(),
                    message,
                    "{step}"
                );
            }
            let error = read_message(&mut reader, &mut buffer).unwrap_err();
            assert!(error.contains("closed the pipe"), "{error}");
        }
        let mut bad = Pieces {
            bytes: b"{\"a\":\0".to_vec(),
            at: 0,
            step: 9,
        };
        assert!(
            read_message(&mut bad, &mut Vec::new())
                .unwrap_err()
                .starts_with("bad message")
        );
    }

    #[test]
    fn a_command_returns_its_own_result_and_keeps_the_events_before_it() {
        let mut replies = Vec::new();
        for message in [
            json!({ "method": "Page.loadEventFired", "params": { "t": 1 } }),
            json!({ "id": 7, "result": { "stale": true } }),
            json!({ "id": 1, "result": { "value": 3 } }),
            json!({ "id": 2, "error": { "message": "no" } }),
            json!({ "method": "Other", "params": {} }),
            json!({ "method": "Page.frameNavigated", "params": { "t": 2 } }),
        ] {
            write_message(&mut replies, &message).unwrap();
        }
        let reader = Pieces {
            bytes: replies,
            at: 0,
            step: 5,
        };
        let mut connection = Connection::new(reader, Vec::new());
        let result = connection
            .send("A.b", json!({ "x": 1 }), Some("s"))
            .unwrap();
        assert_eq!(result, json!({ "value": 3 }));
        let error = connection.send("C.d", json!({}), None).unwrap_err();
        assert_eq!(error, "C.d failed: {\"message\":\"no\"}");
        assert_eq!(
            connection.wait_for("Page.loadEventFired").unwrap(),
            json!({ "t": 1 })
        );
        assert_eq!(
            connection.wait_for("Page.frameNavigated").unwrap(),
            json!({ "t": 2 })
        );
        let sent: Vec<Value> = connection
            .writer
            .split(|&byte| byte == 0)
            .filter(|message| !message.is_empty())
            .map(|message| serde_json::from_slice(message).unwrap())
            .collect();
        assert_eq!(
            sent,
            [
                json!({ "id": 1, "method": "A.b", "params": { "x": 1 }, "sessionId": "s" }),
                json!({ "id": 2, "method": "C.d", "params": {} }),
            ]
        );
    }

    #[test]
    fn the_animations_that_events_name_are_noted_once_also_while_waiting() {
        let mut replies = Vec::new();
        for message in [
            json!({ "method": "Animation.animationCreated", "params": { "id": "1" } }),
            json!({ "id": 1, "result": {} }),
            json!({ "method": "Animation.animationStarted", "params": { "animation": { "id": "1" } } }),
            json!({ "method": "Animation.animationStarted", "params": { "animation": { "id": "2" } } }),
            json!({ "method": "Page.loadEventFired", "params": {} }),
        ] {
            write_message(&mut replies, &message).unwrap();
        }
        let reader = Pieces {
            bytes: replies,
            at: 0,
            step: 7,
        };
        let mut connection = Connection::new(reader, Vec::new());
        connection.send("A.b", json!({}), None).unwrap();
        assert_eq!(connection.animations, ["1"]);
        connection.wait_for("Page.loadEventFired").unwrap();
        assert_eq!(connection.animations, ["1", "2"]);
    }
}
