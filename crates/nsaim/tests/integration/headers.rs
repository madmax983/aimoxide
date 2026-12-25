//! What every response carries, and the health check.

use crate::server::Server;

const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
                   connect-src 'self'; font-src 'self'; media-src 'self'; form-action 'self'; \
                   base-uri 'none'; frame-ancestors 'none'";

#[test]
fn every_response_has_the_security_headers() {
    let srv = Server::start();
    let browser = srv.browser();
    for (method, path, status) in [
        ("GET", "/index.html", 200),
        ("GET", "/count.adp", 200),
        ("GET", "/", 200),
        ("GET", "/nothing", 404),
        ("BREW", "/coffee", 404),
        ("GET", "/healthz", 200),
        ("GET", "/api/session", 200),
        ("GET", "/api/nothing", 404),
        ("POST", "/api/im", 403),
    ] {
        let answer = browser.request(method, path, "", "");
        assert_eq!(answer.status, status, "{method} {path}: {}", answer.text);
        for (name, want) in [
            ("content-security-policy", CSP),
            ("x-content-type-options", "nosniff"),
            ("referrer-policy", "no-referrer"),
        ] {
            assert_eq!(answer.header(name), Some(want), "{method} {path}");
        }
    }
}

#[test]
fn health_is_that_of_the_database() {
    let srv = Server::start();
    let browser = srv.browser();
    let answer = browser.get("/healthz");
    assert_eq!((answer.status, answer.text.as_str()), (200, "ok"));
    assert!(answer
        .header("content-type")
        .unwrap()
        .starts_with("text/plain"));
    srv.sql("ALTER TABLE accounts RENAME TO elsewhere");
    assert_eq!(browser.get("/healthz").status, 503);
    browser.sign_on("Amy").is(500, "server_error");
}
