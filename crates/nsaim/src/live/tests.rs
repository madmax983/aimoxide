use std::time::Instant;

use aim_core::{Event, ImText, Style};

use super::*;

pub(crate) fn name(text: &str) -> ScreenName {
    ScreenName::parse(text).unwrap()
}

pub(crate) const fn token(n: u8) -> SessionToken {
    SessionToken::new([n; 32])
}

/// Signed on with the token `n`.
pub(crate) fn sign_on(live: &Live, who: &str, n: u8) {
    let account = Account::new(name(who), None, 0);
    live.sign_on(account, token(n), None).unwrap();
}

pub(crate) fn live() -> Arc<Live> {
    Arc::new(Live::new(Config::default(), now_ms()))
}

pub(crate) fn im(live: &Live, from: u8, to: &str, text: &str) {
    let text = ImText::parse(text).unwrap();
    live.with(|hub, now| hub.im(&token(from), &name(to), text, Style::default(), now))
        .unwrap();
}

fn kinds(events: &[Numbered]) -> Vec<&'static str> {
    events.iter().map(|e| e.event.kind()).collect()
}

#[tokio::test]
async fn a_wakeup_before_the_wait_is_not_lost() {
    let live = live();
    sign_on(&live, "Amy", 1);
    sign_on(&live, "Bob", 2);
    let (mut stream, first) = live.attach(&token(1), None, None).unwrap();
    assert_eq!(kinds(&first), ["hello"]);
    stream.wrote(first[0].id);
    assert_eq!(stream.poll().events, []);
    im(&live, 2, "amy", "hi");
    tokio::time::timeout(Duration::from_secs(5), stream.woken())
        .await
        .unwrap();
    assert_eq!(kinds(&stream.poll().events), ["im"]);
}

#[test]
fn a_dropped_stream_is_detached_and_forgotten() {
    let live = live();
    sign_on(&live, "Amy", 1);
    sign_on(&live, "Bob", 2);
    let (stream, _) = live.attach(&token(1), None, None).unwrap();
    assert_eq!(live.lock().streams.len(), 1);
    drop(stream);
    assert!(live.lock().streams.is_empty());
    let grace = Config::default().grace_ms;
    let gone = live.with(|hub, now| hub.tick(now + grace));
    assert_eq!(gone.len(), 2);
}

#[test]
fn a_resumed_stream_starts_where_the_client_was() {
    let live = live();
    sign_on(&live, "Amy", 1);
    sign_on(&live, "Bob", 2);
    im(&live, 2, "amy", "hi");
    let (mut stream, first) = live.attach(&token(1), None, None).unwrap();
    let last = first.last().unwrap().id;
    stream.wrote(last);
    let id = stream.event_id(last);
    drop(stream);
    let (stream, first) = live.attach(&token(1), Some(&id), None).unwrap();
    assert_eq!(first, []);
    // Ending the session must not repeat what the client has.
    live.with(|hub, now| hub.sign_off(&token(1), now)).unwrap();
    let batch = stream.poll();
    assert_eq!(kinds(&batch.events), ["bye"]);
    assert!(!batch.open);
}

#[test]
fn signing_on_as_someone_else_ends_the_browsers_older_session() {
    let live = live();
    sign_on(&live, "Amy", 1);
    let bob = Account::new(name("Bob"), None, 0);
    live.sign_on(bob, token(2), Some(token(1))).unwrap();
    assert_eq!(live.whoami(&token(1)), None);
    assert_eq!(live.whoami(&token(2)), Some(name("Bob")));
}

#[test]
fn shutdown_waits_for_goodbyes_but_not_for_ever() {
    let live = live();
    sign_on(&live, "Amy", 1);
    let (stream, _) = live.attach(&token(1), None, None).unwrap();
    let began = Instant::now();
    live.shutdown(Duration::from_millis(50));
    assert!(began.elapsed() >= Duration::from_millis(50));

    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        let events = stream.poll().events;
        matches!(*events.last().unwrap().event, Event::Bye(_))
    });
    let began = Instant::now();
    live.shutdown(Duration::from_secs(30));
    assert!(began.elapsed() < Duration::from_secs(20));
    assert!(writer.join().unwrap());

    let late = Account::new(name("Late"), None, 0);
    assert_eq!(
        live.sign_on(late, token(3), None),
        Err(SignOnError::Closing)
    );
}
