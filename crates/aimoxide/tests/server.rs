//! The shipped binary, configuration, pages and bot, together.

#![allow(clippy::unwrap_used, reason = "helpers outside #[test] functions")]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_aimoxide");

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

/// A copy of what the container ships: config and home.
fn install() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(repo().join("nsconfig.tcl"), dir.path().join("nsconfig.tcl")).unwrap();
    for part in ["servers/aim/pages", "modules/tcl/nsaim"] {
        copy_dir(
            &repo().join("home").join(part),
            &dir.path().join("home").join(part),
        );
    }
    let out = run(&[
        "--install-home",
        &dir.path().join("home").display().to_string(),
    ]);
    assert!(out.status.success(), "{out:?}");
    dir
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().unwrap()
}

struct Server {
    child: Child,
    port: u16,
    dir: tempfile::TempDir,
}

impl Server {
    fn start() -> Self {
        let dir = install();
        // Free at this moment; the server binds it a moment later.
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let log = std::fs::File::create(dir.path().join("log")).unwrap();
        let child = Command::new(BIN)
            .arg("-t")
            .arg(dir.path().join("nsconfig.tcl"))
            .env("PORT", port.to_string())
            .env("AIMOXIDE_DATA", dir.path())
            .env("AIMOXIDE_MOTD", "hello {there} [exit]")
            .env("AIMOXIDE_CLIENT_IP", "X-Test-Ip")
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .unwrap();
        let mut s = Self { child, port, dir };
        let deadline = Instant::now() + Duration::from_secs(20);
        while TcpStream::connect(("127.0.0.1", port)).is_err() {
            assert!(
                s.child.try_wait().unwrap().is_none(),
                "server died: {}",
                s.log()
            );
            assert!(
                Instant::now() < deadline,
                "server did not start: {}",
                s.log()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        s
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("log")).unwrap_or_default()
    }

    fn connect(&self, request: &str) -> TcpStream {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        s
    }

    /// Head, with header names in lower case, and body.
    fn request(&self, request: &str) -> (String, String) {
        let mut raw = String::new();
        self.connect(request).read_to_string(&mut raw).unwrap();
        let (head, body) = raw.split_once("\r\n\r\n").unwrap();
        let head = head
            .lines()
            .map(|l| match l.split_once(':') {
                Some((k, v)) => format!("{}:{v}\n", k.to_ascii_lowercase()),
                None => format!("{l}\n"),
            })
            .collect();
        (head, body.to_owned())
    }

    fn get(&self, url: &str) -> (String, String) {
        self.request(&format!(
            "GET {url} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
        ))
    }

    fn post(&self, url: &str, cookie: &str, json: &str) -> (String, String) {
        self.request(&format!(
            "POST {url} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nX-Aimoxide: 1\r\nCookie: {cookie}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{json}",
            json.len()
        ))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn command_line() {
    let out = run(&["-V"]);
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("aimoxide "));
    let out = run(&["-h"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("Usage: aimoxide"));
    for (args, want) in [
        (&["-z"][..], "unknown option"),
        (&[][..], "required -t"),
        (&["-u", "nobody", "-t", "x"][..], "not supported"),
        (&["-t", "/nonexistent.tcl"][..], "nonexistent"),
    ] {
        let out = run(args);
        assert!(!out.status.success(), "{args:?}");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(err.contains(want), "{args:?}: {err}");
    }
}

#[test]
fn config_check_loads_the_modules() {
    let dir = install();
    let config = dir.path().join("nsconfig.tcl");
    let check = |registration: &str| {
        Command::new(BIN)
            .args(["-c", "-t"])
            .arg(&config)
            .env("AIMOXIDE_DATA", dir.path())
            .env("PORT", "0")
            .env("AIMOXIDE_REGISTRATION", registration)
            .output()
            .unwrap()
    };
    let out = check("open");
    assert!(out.status.success(), "{out:?}");
    // An invite-only server without a code would be open or closed by accident.
    assert!(!check("invite").status.success());
}

#[test]
fn pages_bot_and_shutdown() {
    let mut srv = Server::start();

    assert_eq!(srv.get("/healthz").1, "ok");
    let (head, body) = srv.get("/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("content-type: text/html"), "{head}");
    assert!(
        head.contains("content-security-policy: default-src 'none'"),
        "{head}"
    );
    assert!(body.contains("/js/main.js"), "{body}");
    let (head, _) = srv.get("/js/main.js");
    assert!(head.contains("content-type: text/javascript"), "{head}");
    let (_, first) = srv.get("/about.adp");
    let (_, second) = srv.get("/about.adp");
    assert!(
        first.contains("aria-label=\"1\"") && second.contains("aria-label=\"2\""),
        "{second}"
    );
    assert!(!first.contains("<%"), "{first}");

    let account = r#"{"screenName":"Sk8er Boi","password":"password123"}"#;
    let (head, body) = srv.post("/api/register", "", account);
    assert!(head.starts_with("HTTP/1.1 200"), "{head} {body}");
    let (head, _) = srv.post("/api/signon", "", account);
    let cookie = head
        .lines()
        .find_map(|l| l.strip_prefix("set-cookie: "))
        .and_then(|c| c.split(';').next())
        .unwrap()
        .to_owned();

    let stream = srv.connect(&format!(
        "GET /api/stream HTTP/1.1\r\nHost: x\r\nCookie: {cookie}\r\n\r\n"
    ));
    let mut events = BufReader::new(stream).lines().map_while(Result::ok);
    let hello = events.find(|l| l.starts_with("data: ")).unwrap();
    assert!(hello.contains("hello {there} [exit]"), "{hello}");

    // The real bot.tcl, asked in the server's own words.
    let mut ask = |text: &str| {
        let (head, body) = srv.post(
            "/api/im",
            &cookie,
            &format!(r#"{{"to":"smartercrab","text":"{text}"}}"#),
        );
        assert!(head.starts_with("HTTP/1.1 200"), "{head} {body}");
        events
            .find(|l| l.starts_with("data: ") && l.contains("\"text\""))
            .unwrap()
    };
    assert!(ask("help").contains("8ball"));
    assert!(ask("who").contains("Cozy"));
    assert!(ask("what time is it").contains("The server says"));
    assert!(ask("knock").contains("Knock knock!"));
    assert!(ask("[ns_shutdown] $env(HOME) nope").contains("Tough crowd"));

    // Whoever leaves in the middle of a joke is not heckled later.
    assert!(ask("knock").contains("Knock knock!"));
    assert!(ask("help").contains("8ball"));

    // SIGTERM is how Fly stops a machine: say goodbye, then exit cleanly.
    let pid = srv.child.id().to_string();
    assert!(Command::new("kill")
        .args(["-TERM", &pid])
        .status()
        .unwrap()
        .success());
    let bye = events.find(|l| l.contains("server_shutdown"));
    assert!(bye.is_some(), "{}", srv.log());
    let deadline = Instant::now() + Duration::from_secs(12);
    let status = loop {
        if let Some(s) = srv.child.try_wait().unwrap() {
            break s;
        }
        assert!(Instant::now() < deadline, "still running: {}", srv.log());
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "{status}: {}", srv.log());
    let log = srv.log();
    assert!(
        !log.contains("knock") && !log.contains("password123"),
        "{log}"
    );
}

/// Each password costs 19 MiB to check.  The allocator used to keep several
/// times that for every thread that checked one, because the sessions left
/// behind broke up the space, and a small machine ran out of memory after
/// forty sign-ons.
#[cfg(target_os = "linux")]
#[test]
fn passwords_do_not_pile_up_in_memory() {
    let srv = &Server::start();
    std::thread::scope(|s| {
        for thread in 0..4 {
            s.spawn(move || {
                for i in 0..10 {
                    let json =
                        format!(r#"{{"screenName":"Guest {thread}{i}","password":"password123"}}"#);
                    for url in ["register", "signon"] {
                        let (head, body) = srv.request(&format!(
                            "POST /api/{url} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\
                             X-Aimoxide: 1\r\nX-Test-Ip: 10.0.{thread}.{i}\r\n\
                             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{json}",
                            json.len()
                        ));
                        assert!(head.starts_with("HTTP/1.1 200"), "{head} {body}");
                    }
                }
            });
        }
    });
    let status = std::fs::read_to_string(format!("/proc/{}/status", srv.child.id())).unwrap();
    let line = status.lines().find(|l| l.starts_with("VmRSS:")).unwrap();
    let kib: usize = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    println!("{} MiB after 80 passwords", kib / 1024);
    assert!(kib < 85 * 1024, "{} MiB after 80 passwords", kib / 1024);
}
