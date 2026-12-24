use super::*;

use tokio::time::Instant;

use crate::live::tests::{name, sign_on, token};

fn key(text: &str) -> NameKey {
    name(text).key().clone()
}

fn text(text: &str) -> Option<ImText> {
    ImText::clipped(text)
}

#[test]
fn longer_answers_take_longer_to_type() {
    for (length, ms) in [(2, 600), (100, 1_000), (2_000, 1_500)] {
        let text = text(&"x".repeat(length)).unwrap();
        assert_eq!(time_to_type(&text), Duration::from_millis(ms));
    }
}

/// The scripts of later questions may be done first.
#[tokio::test(start_paused = true)]
async fn answers_come_in_the_order_of_the_questions() {
    let config = aim_core::Config {
        bot: Some(aim_core::Bot {
            name: name("SmarterCrab"),
            profile: aim_core::Profile::default(),
        }),
        ..aim_core::Config::default()
    };
    let live = Arc::new(Live::new(config, 0));
    let (queue, amy) = (Queue::default(), key("Amy"));
    sign_on(&live, "Amy", 1);
    let (mut stream, first) = live.attach(&token(1), None, None).unwrap();
    stream.wrote(first[0].id);
    let mut turns: Vec<_> = (0..4).map(|_| queue.turn(&amy)).collect();
    let mut tasks = Vec::new();
    let began = Instant::now();
    // The third has no answer, which must not let the fourth overtake.
    for answer in [Some("four"), None, Some("two"), Some("one")] {
        let answer = answer.and_then(text);
        let turn = turns.pop().unwrap();
        tasks.push(tokio::spawn(deliver(
            Arc::clone(&live),
            amy.clone(),
            turn,
            answer,
        )));
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    queue.prune();
    assert_eq!(queue.lock().len(), 1);
    for task in tasks {
        task.await.unwrap();
    }
    // 1000 for the first, 500 for each of the others.
    let took = began.elapsed().as_millis();
    assert!((2_000..2_020).contains(&took), "{took}");
    let texts: Vec<_> = stream
        .poll()
        .events
        .into_iter()
        .filter_map(|e| match &*e.event {
            aim_core::Event::Im(im) => Some(im.text.as_str().to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["one", "two", "four"]);
    queue.prune();
    assert!(queue.lock().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_lost_turn_holds_nobody_up() {
    let (queue, amy) = (Queue::default(), key("Amy"));
    drop(queue.turn(&amy));
    let mut turn = queue.turn(&amy);
    assert!(!turn.come().await);
    // Others have queues of their own.
    assert!(!queue.turn(&key("Bob")).come().await);
}

mod script {
    use ns_script::ScriptEngine;
    use nsd::{Nsd, NsdOptions};

    use super::*;

    fn with_interp(f: impl FnOnce(&dyn Interp)) {
        // The engine is the server's, so that this crate names no other.
        let dir = tempfile::tempdir().unwrap();
        let mut options = NsdOptions::from_text("ns_section ns/servers\nns_param s s");
        options.home = Some(dir.path().to_owned());
        options.log_memory = true;
        let nsd = Nsd::new(options).unwrap();
        let engine: &dyn ScriptEngine = &*nsd.global.engine;
        let interp = engine.create_interp().unwrap();
        f(&*interp);
        drop(interp);
        nsd.shutdown();
    }

    fn question(text: &str) -> Question {
        Question {
            from: ScreenName::parse("Amy Lee").unwrap(),
            text: ImText::parse(text).unwrap(),
            turn: Queue::default().turn(&key("Amy Lee")),
        }
    }

    #[test]
    fn text_is_a_word_and_errors_do_not_quote_it() {
        with_interp(|interp| {
            assert_eq!(
                evaluate(interp, &question("hi")),
                Err("no such procedure".into())
            );
            interp
                .eval("namespace eval aimbot {}; proc aimbot::reply {from text} { return <$from:$text> }")
                .unwrap();
            let nasty = "[exit] $x {\\ \"; error 1";
            assert_eq!(
                evaluate(interp, &question(nasty)),
                Ok(format!("<Amy Lee:{nasty}>"))
            );

            interp
                .eval("proc aimbot::inner t { expr {1 + $t} }\nproc aimbot::reply {from text} {\n  aimbot::inner $text\n}")
                .unwrap();
            let secret = "sekrit\n    (procedure \"sekrit\" line 1)";
            let problem = evaluate(interp, &question(secret)).unwrap_err();
            assert_eq!(
                problem,
                "script error, aimbot::inner line 1, aimbot::reply line 2"
            );
        });
    }
}
