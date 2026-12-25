use serde_json::{json, Value};

use super::*;

fn name(text: &str) -> ScreenName {
    ScreenName::parse(text).unwrap()
}

#[track_caller]
fn check(event: &Event, kind: &str, data: &Value) {
    assert_eq!(event.kind(), kind);
    let line = event.data().unwrap();
    assert!(!line.contains('\n'));
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap(), *data);
}

fn me() -> Me {
    Me {
        screen_name: name("Sk8er Boi"),
        warning: 0,
        away_message: None,
        idle_since: None,
        privacy: Privacy::Buddies,
        profile: Profile::default(),
        signed_on_at: 5,
    }
}

fn me_json() -> Value {
    json!({
        "screenName": "Sk8er Boi", "warning": 0, "awayMessage": null, "idleSince": null,
        "privacy": "buddies", "profile": "", "signedOnAt": 5,
    })
}

fn groups() -> Vec<GroupView> {
    let buddies = vec![Buddy::offline(name("mom1950"))];
    vec![GroupView {
        name: GroupName::parse("Family").unwrap(),
        buddies,
    }]
}

fn groups_json() -> Value {
    json!([{"name": "Family", "buddies": [{
        "screenName": "mom1950", "status": "offline", "awayMessage": null, "idleSince": null,
        "warning": 0, "signedOnAt": null,
    }]}])
}

#[test]
fn hello() {
    let mut hello = Hello {
        me: me(),
        groups: groups(),
        blocked: vec![name("Bad Guy")],
        server_time: 9,
        motd: None,
        missed: false,
    };
    let mut expected = json!({
        "me": me_json(), "groups": groups_json(), "blocked": ["Bad Guy"],
        "serverTime": 9, "motd": null, "missed": false,
    });
    check(&Event::Hello(Box::new(hello.clone())), "hello", &expected);
    (hello.motd, hello.missed) = (Some("Hi!".into()), true);
    (expected["motd"], expected["missed"]) = (json!("Hi!"), json!(true));
    check(&Event::Hello(Box::new(hello)), "hello", &expected);
}

#[test]
fn own_state() {
    let away = AwayText::parse("brb\nmom needs the phone").unwrap();
    let me = Me {
        away_message: Some(away),
        idle_since: Some(3),
        warning: 20,
        ..me()
    };
    let mut expected = me_json();
    expected["awayMessage"] = json!("brb\nmom needs the phone");
    expected["idleSince"] = json!(3);
    expected["warning"] = json!(20);
    check(&Event::Me(me), "self", &expected);
}

#[test]
fn roster() {
    let roster = Roster {
        groups: groups(),
        blocked: vec![],
    };
    check(
        &Event::Roster(roster),
        "roster",
        &json!({"groups": groups_json(), "blocked": []}),
    );
}

#[test]
fn presence() {
    let buddy = Buddy {
        screen_name: name("Mom 1950"),
        status: Status::Away,
        away_message: Some(AwayText::parse("gardening").unwrap()),
        idle_since: Some(2),
        warning: 10,
        signed_on_at: Some(1),
    };
    let expected = json!({
        "screenName": "Mom 1950", "status": "away", "awayMessage": "gardening", "idleSince": 2,
        "warning": 10, "signedOnAt": 1,
    });
    check(&Event::Presence(buddy), "presence", &expected);
    assert_eq!(serde_json::to_value(Status::Online).unwrap(), "online");
}

#[test]
fn im() {
    let im = Im {
        id: 1,
        from: name("Mom 1950"),
        text: ImText::parse("dinner!").unwrap(),
        style: Style::default(),
        auto: true,
        at: 8,
        warning: 10,
    };
    let style = serde_json::to_value(Style::default()).unwrap();
    let expected = json!({
        "id": 1, "from": "Mom 1950", "text": "dinner!", "style": style, "auto": true, "at": 8,
        "warning": 10,
    });
    let event = Event::Im(im);
    assert!(!format!("{event:?}").contains("dinner"));
    check(&event, "im", &expected);
}

#[test]
fn typing() {
    for (state, text) in [
        (TypingState::Typing, "typing"),
        (TypingState::Paused, "paused"),
        (TypingState::Stopped, "stopped"),
    ] {
        let event = Event::Typing(Typing {
            from: name("Mom 1950"),
            state,
        });
        check(
            &event,
            "typing",
            &json!({"from": "Mom 1950", "state": text}),
        );
        assert_eq!(
            serde_json::from_value::<TypingState>(text.into()).unwrap(),
            state
        );
    }
}

#[test]
fn warned() {
    let event = |by| Event::Warned(Warned { level: 30, by });
    check(&event(None), "warned", &json!({"level": 30, "by": null}));
    check(
        &event(Some(name("Mom 1950"))),
        "warned",
        &json!({"level": 30, "by": "Mom 1950"}),
    );
}

#[test]
fn notice() {
    let text = ImText::parse("Upgrade at noon").unwrap();
    check(
        &Event::Notice { text },
        "notice",
        &json!({"text": "Upgrade at noon"}),
    );
}

#[test]
fn bye() {
    for (reason, text) in [
        (ByeReason::SignedOnElsewhere, "signed_on_elsewhere"),
        (ByeReason::Replaced, "replaced"),
        (ByeReason::SignedOff, "signed_off"),
        (ByeReason::Kicked, "kicked"),
        (ByeReason::ServerShutdown, "server_shutdown"),
    ] {
        let bye = Bye::from(reason);
        assert!(bye.message.ends_with('.'));
        let expected = json!({"reason": text, "message": bye.message});
        check(&Event::Bye(bye), "bye", &expected);
    }
}
