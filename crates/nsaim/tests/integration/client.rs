//! A small browser: HTTP requests with a cookie, and event streams.

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::server::ADDRESS_HEADER;

pub(crate) const PASSWORD: &str = "correct horse";

/// Nothing in these tests takes this long unless it is broken.
const PATIENCE: Duration = Duration::from_secs(20);

pub(crate) struct Answer {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) text: String,
}

impl Answer {
    fn parse(raw: &str) -> Self {
        let (head, text) = raw.split_once("\r\n\r\n").unwrap_or((raw, ""));
        let mut lines = head.lines();
        let status = lines.next().and_then(|line| line.split(' ').nth(1));
        Self {
            status: status.and_then(|s| s.parse().ok()).unwrap_or(0),
            headers: lines
                .filter_map(|line| line.split_once(':'))
                .map(|(k, v)| (k.to_ascii_lowercase(), v.trim().to_owned()))
                .collect(),
            text: text.to_owned(),
        }
    }

    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }

    pub(crate) fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or_else(|e| panic!("{e}: {}", self.text))
    }

    /// The body of a success.
    #[track_caller]
    pub(crate) fn ok(&self) -> Value {
        assert_eq!(self.status, 200, "{}", self.text);
        self.json()
    }

    /// Checks that this is an error with a message to show.
    #[track_caller]
    pub(crate) fn is(&self, status: u16, code: &str) {
        assert_eq!(self.status, status, "{}", self.text);
        let body = self.json();
        assert_eq!(body["error"], code, "{body}");
        assert_ne!(body["message"].as_str().unwrap(), "");
        assert_eq!(self.header("content-type"), Some("application/json"));
        assert_eq!(self.header("cache-control"), Some("no-store"));
    }
}

pub(crate) struct Browser {
    port: u16,
    address: String,
    /// `name=value`
    pub(crate) cookie: RefCell<Option<String>>,
}

impl Browser {
    pub(crate) const fn new(port: u16, address: String) -> Self {
        Self {
            port,
            address,
            cookie: RefCell::new(None),
        }
    }

    /// Another window of this browser.
    pub(crate) fn clone_window(&self) -> Self {
        Self {
            port: self.port,
            address: self.address.clone(),
            cookie: self.cookie.clone(),
        }
    }

    pub(crate) fn connect(&self, request: &str) -> TcpStream {
        let mut socket = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        socket.write_all(request.as_bytes()).unwrap();
        socket
    }

    /// Sends exactly this and reads until the server closes.
    pub(crate) fn raw(&self, request: &str) -> Answer {
        let mut raw = Vec::new();
        self.connect(request).read_to_end(&mut raw).unwrap();
        Answer::parse(&String::from_utf8(raw).unwrap())
    }

    fn head(&self, method: &str, path: &str, headers: &str) -> String {
        let cookie = self.cookie.borrow();
        let cookie = cookie
            .as_ref()
            .map(|cookie| format!("Cookie: other=1; {cookie}\r\n"))
            .unwrap_or_default();
        format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\
             {ADDRESS_HEADER}: {}\r\n{cookie}{headers}",
            self.address
        )
    }

    pub(crate) fn request(&self, method: &str, path: &str, headers: &str, body: &str) -> Answer {
        let head = self.head(method, path, headers);
        let answer = self.raw(&format!(
            "{head}Content-Length: {}\r\n\r\n{body}",
            body.len()
        ));
        if let Some(cookie) = answer.header("set-cookie") {
            let pair = cookie.split(';').next().unwrap();
            let gone = pair.ends_with('=');
            *self.cookie.borrow_mut() = (!gone).then(|| pair.to_owned());
        }
        answer
    }

    pub(crate) fn get(&self, path: &str) -> Answer {
        self.request("GET", path, "", "")
    }

    /// Posts to `/api/{what}` as the web client does.
    pub(crate) fn post(&self, what: &str, body: &Value) -> Answer {
        self.post_text(what, &body.to_string())
    }

    pub(crate) fn post_text(&self, what: &str, body: &str) -> Answer {
        let headers = "X-Aimoxide: 1\r\nContent-Type: application/json\r\n";
        self.request("POST", &format!("/api/{what}"), headers, body)
    }

    pub(crate) fn register(&self, name: &str) -> Answer {
        self.post(
            "register",
            &json!({ "screenName": name, "password": PASSWORD }),
        )
    }

    pub(crate) fn sign_on(&self, name: &str) -> Answer {
        self.sign_on_with(name, PASSWORD)
    }

    pub(crate) fn sign_on_with(&self, name: &str, password: &str) -> Answer {
        self.post(
            "signon",
            &json!({ "screenName": name, "password": password }),
        )
    }

    /// Opens the event stream, resuming after `last` if given.
    pub(crate) fn stream(&self, last: Option<&str>) -> Stream {
        self.stream_at("/api/stream", last)
    }

    /// The same as a page that was loaded again, which has seen `last`.
    pub(crate) fn stream_since(&self, last: &str) -> Stream {
        self.stream_at(&format!("/api/stream?after={last}"), None)
    }

    pub(crate) fn stream_at(&self, path: &str, last: Option<&str>) -> Stream {
        let resume = last.map_or_else(String::new, |id| format!("Last-Event-ID: {id}\r\n"));
        let head = self.head("GET", path, &resume);
        let mut stream = Stream {
            lines: BufReader::new(self.connect(&format!("{head}\r\n"))),
            mark: String::new(),
            last: 0,
            head: String::new(),
        };
        while !stream.head.ends_with("\r\n\r\n") {
            let n = stream.lines.read_line(&mut stream.head).unwrap();
            assert!(n > 0, "{}", stream.head);
        }
        stream
    }
}

#[derive(Debug)]
pub(crate) struct Event {
    pub(crate) kind: String,
    pub(crate) data: Value,
}

pub(crate) struct Stream {
    lines: BufReader<TcpStream>,
    /// The session's part of the event ids.
    mark: String,
    /// The number of the last event.
    pub(crate) last: u64,
    pub(crate) head: String,
}

impl Stream {
    /// The id of the last event, to resume after it.
    pub(crate) fn id(&self) -> String {
        format!("{}-{}", self.mark, self.last)
    }

    /// The next line without its end; `None` when the server has closed.
    pub(crate) fn line(&mut self) -> Option<String> {
        let mut line = String::new();
        let n = self.lines.read_line(&mut line).unwrap();
        (n > 0).then(|| line.trim_end_matches('\n').to_owned())
    }

    /// The next event; `None` when the server has closed.
    pub(crate) fn next(&mut self) -> Option<Event> {
        let (mut id, mut kind) = (None, None);
        let asked = Instant::now();
        loop {
            let line = self.line()?;
            // The comments that keep the connection alive go on for ever.
            assert!(asked.elapsed() < Duration::from_secs(40), "no event");
            match line.split_once(": ") {
                Some(("id", value)) => {
                    let (mark, number) = value.split_once('-').unwrap();
                    mark.clone_into(&mut self.mark);
                    id = Some(number.parse().unwrap());
                }
                Some(("event", value)) => kind = Some(value.to_owned()),
                Some(("data", value)) => {
                    self.last = id.unwrap();
                    return Some(Event {
                        kind: kind.unwrap(),
                        data: serde_json::from_str(value).unwrap(),
                    });
                }
                _ => {}
            }
        }
    }

    /// The next event, which has to be of this kind.
    #[track_caller]
    pub(crate) fn expect(&mut self, kind: &str) -> Value {
        let event = self
            .next()
            .unwrap_or_else(|| panic!("closed before {kind}"));
        assert_eq!(event.kind, kind, "{event:?}");
        event.data
    }

    /// The next event of this kind; the ones before it do not matter.
    #[track_caller]
    pub(crate) fn find(&mut self, kind: &str) -> Value {
        loop {
            let event = self
                .next()
                .unwrap_or_else(|| panic!("closed before {kind}"));
            if event.kind == kind {
                return event.data;
            }
        }
    }

    /// Expects a `bye` and then the end.
    #[track_caller]
    pub(crate) fn expect_bye(&mut self, reason: &str) -> Value {
        let bye = self.find("bye");
        assert_eq!(bye["reason"], reason, "{bye}");
        assert!(self.next().is_none());
        bye
    }
}

/// Someone signed on.
pub(crate) struct Person {
    pub(crate) browser: Browser,
    pub(crate) name: String,
}

impl Person {
    pub(crate) fn new(browser: Browser, name: &str) -> Self {
        Self {
            browser,
            name: name.to_owned(),
        }
    }

    /// A fresh stream, past its `hello`.
    #[track_caller]
    pub(crate) fn stream(&self) -> Stream {
        let mut stream = self.browser.stream(None);
        stream.expect("hello");
        stream
    }

    #[track_caller]
    pub(crate) fn post(&self, what: &str, body: &Value) -> Value {
        self.browser.post(what, body).ok()
    }

    #[track_caller]
    pub(crate) fn im(&self, to: &Self, text: &str) -> Value {
        self.post("im", &json!({ "to": to.name, "text": text }))
    }

    #[track_caller]
    pub(crate) fn add(&self, buddy: &str) {
        let body = json!({ "action": "add", "screenName": buddy, "group": "Buddies" });
        self.post("buddies", &body);
    }
}
