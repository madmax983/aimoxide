use tokio::io::{duplex, DuplexStream};
use tokio::time::Instant;

use super::*;
use crate::live::tests::{im, live, sign_on, token};
use crate::live::Live;

/// Reads until `end` has arrived.
async fn read_until(client: &mut DuplexStream, end: &str) -> String {
    let mut text = Vec::new();
    while !String::from_utf8_lossy(&text).contains(end) {
        let mut chunk = [0; 1024];
        let n = client.read(&mut chunk).await.unwrap();
        assert!(n > 0, "closed after {}", String::from_utf8_lossy(&text));
        text.extend_from_slice(&chunk[..n]);
    }
    String::from_utf8(text).unwrap()
}

fn start(
    live: &std::sync::Arc<Live>,
    buffer: usize,
) -> (DuplexStream, tokio::task::JoinHandle<()>) {
    let (client, server) = duplex(buffer);
    let (stream, first) = live.attach(&token(1), None, None).unwrap();
    (client, tokio::spawn(run(stream, server, first)))
}

fn world() -> std::sync::Arc<Live> {
    let live = live();
    sign_on(&live, "Amy", 1);
    sign_on(&live, "Bob", 2);
    live
}

/// Whether a stream is attached to Amy's session: without one it expires.
fn is_attached(live: &Live) -> bool {
    let gone = live.with(|hub, now| hub.tick(now + 1_000_000));
    gone.iter().all(|name| name.as_str() != "Amy")
}

#[tokio::test]
async fn events_have_the_documented_form() {
    let live = world();
    let (mut client, task) = start(&live, 4096);
    let hello = read_until(&mut client, "}\n\n").await;
    assert!(
        hello.starts_with("retry: 2000\n\nid: ")
            && hello.contains("-0\nevent: hello\ndata: {\"me\":"),
        "{hello}"
    );
    im(&live, 2, "amy", "two\nlines");
    let event = read_until(&mut client, "\n\n").await;
    assert!(event.contains("-1\nevent: im\ndata: {"), "{event}");
    assert!(event.contains(r"two\nlines"), "{event}");
    assert_eq!(event.lines().count(), 4, "{event}");

    live.with(|hub, now| hub.sign_off(&token(1), now)).unwrap();
    let bye = read_until(&mut client, "\n\n").await;
    assert!(bye.contains("event: bye\n"), "{bye}");
    assert_eq!(client.read(&mut [0; 8]).await.unwrap(), 0);
    drop(client);
    task.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_quiet_stream_has_a_heartbeat() {
    let live = world();
    let (mut client, _task) = start(&live, 4096);
    read_until(&mut client, "}\n\n").await;
    for _ in 0..3 {
        let began = Instant::now();
        assert_eq!(read_until(&mut client, "\n\n").await, HEARTBEAT);
        assert_eq!(began.elapsed().as_secs(), 15);
    }
}

#[tokio::test(start_paused = true)]
async fn a_client_that_leaves_is_noticed_at_once() {
    let live = world();
    let (mut client, task) = start(&live, 4096);
    read_until(&mut client, "}\n\n").await;
    // Chatter is not a reason to stop.
    client.write_all(b"hello?").await.unwrap();
    tokio::task::yield_now().await;
    let began = Instant::now();
    drop(client);
    task.await.unwrap();
    assert!(began.elapsed().as_secs() < 1);
    assert!(!is_attached(&live));
}

#[tokio::test(start_paused = true)]
async fn a_client_that_reads_nothing_is_given_up() {
    let live = world();
    let (client, task) = start(&live, 16);
    let began = Instant::now();
    task.await.unwrap();
    assert_eq!(began.elapsed().as_secs(), 30);
    assert!(!is_attached(&live));
    drop(client);
}

#[tokio::test(start_paused = true)]
async fn after_a_goodbye_the_stream_is_free_before_the_client_closes() {
    let live = world();
    let (mut client, task) = start(&live, 4096);
    read_until(&mut client, "}\n\n").await;
    live.with(|hub, now| hub.sign_off(&token(1), now)).unwrap();
    read_until(&mut client, "event: bye").await;
    // The paused clock stands still while a blocking task runs, so the linger
    // cannot end before this does.
    let real = std::time::Instant::now();
    tokio::task::spawn_blocking(move || live.shutdown(Duration::from_secs(20)))
        .await
        .unwrap();
    assert!(real.elapsed().as_secs() < 10);
    let began = Instant::now();
    task.await.unwrap();
    assert!(began.elapsed() <= LINGER);
}
