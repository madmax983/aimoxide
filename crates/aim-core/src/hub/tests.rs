//! Tests of each rule, through the Hub's public methods and with streams
//! that behave like the ones in `nsaim`.

mod edit;
mod presence;
mod signon;
mod stream;
mod talk;
mod typing;
mod warn;

use std::collections::HashMap;

use super::*;
use crate::account::{Edit, Privacy};
use crate::event::{Buddy, TypingState};
use crate::style::Style;
use crate::text::{AwayText, GroupName, ImText};

/// A time of day in the life of the server.
const NOON: u64 = 1_000_000_000;

fn name(text: &str) -> ScreenName {
    ScreenName::parse(text).unwrap()
}

fn key(text: &str) -> NameKey {
    name(text).key().clone()
}

fn text(text: &str) -> ImText {
    ImText::parse(text).unwrap()
}

/// A token that differs with the number.
fn token(number: u64) -> SessionToken {
    let mut bytes = [0; 32];
    bytes[..8].copy_from_slice(&number.to_be_bytes());
    SessionToken::new(bytes)
}

fn add(buddy: &str) -> Edit {
    Edit::AddBuddy {
        name: name(buddy),
        group: GroupName::parse("Buddies").unwrap(),
    }
}

fn block(who: &str) -> Edit {
    Edit::Block { name: name(who) }
}

fn unblock(who: &str) -> Edit {
    Edit::Unblock { name: name(who) }
}

/// An account with buddies, and without the bot.
fn account(who: &str, buddies: &[&str]) -> Account {
    let mut account = Account::new(name(who), None, 5);
    for buddy in buddies {
        account.apply(&add(buddy)).unwrap();
    }
    account
}

/// An event in a form that is quick to read and compare.
fn line(event: &Event) -> String {
    match event {
        Event::Hello(hello) => {
            let missed = if hello.missed { " missed" } else { "" };
            format!("hello{missed} {}", buddies(&hello.groups))
        }
        Event::Me(me) => {
            let away = me.away_message.as_ref().map_or("", AwayText::as_str);
            format!(
                "self {}% [{away}] {:?}",
                me.warning,
                me.idle_since.map(|at| at - NOON)
            )
        }
        Event::Roster(roster) => {
            let blocked: Vec<_> = roster.blocked.iter().map(ScreenName::as_str).collect();
            format!("roster {} blocked {blocked:?}", buddies(&roster.groups))
        }
        Event::Presence(buddy) => format!("presence {}", buddy_line(buddy)),
        Event::Im(im) => {
            let auto = if im.auto { "auto " } else { "" };
            format!("{auto}im {}: {}", im.from, im.text.as_str())
        }
        Event::Typing(typing) => format!("{} {:?}", typing.from, typing.state),
        Event::Warned(warned) => {
            format!(
                "warned {}% by {:?}",
                warned.level,
                warned.by.as_ref().map(ScreenName::as_str)
            )
        }
        Event::Notice { text } => format!("notice {}", text.as_str()),
        Event::Bye(bye) => format!("bye {:?}", bye.reason),
    }
}

fn buddies(groups: &[crate::event::GroupView]) -> String {
    let lines: Vec<_> = groups
        .iter()
        .flat_map(|g| &g.buddies)
        .map(buddy_line)
        .collect();
    format!("[{}]", lines.join(", "))
}

fn buddy_line(buddy: &Buddy) -> String {
    let away = buddy
        .away_message
        .as_ref()
        .map(|away| format!(" '{}'", away.as_str()));
    let idle = buddy
        .idle_since
        .map(|since| format!(" idle {}", since - NOON));
    let warning = (buddy.warning > 0).then(|| format!(" {}%", buddy.warning));
    let details: String = [away, idle, warning].into_iter().flatten().collect();
    format!("{} {:?}{details}", buddy.screen_name, buddy.status)
}

struct Client {
    token: SessionToken,
    stream: StreamId,
    written: u64,
    /// Events that arrived with the attach and have not been looked at.
    first: Vec<Numbered>,
}

/// A Hub with a clock and well-behaved clients.
struct World {
    hub: Hub,
    now: u64,
    tokens: u64,
    clients: HashMap<String, Client>,
}

impl World {
    fn with(config: Config) -> Self {
        Self {
            hub: Hub::new(config, NOON),
            now: NOON,
            tokens: 0,
            clients: HashMap::new(),
        }
    }

    fn new() -> Self {
        Self::with(Config::default())
    }

    fn with_bot() -> Self {
        let bot = Bot {
            name: name("SmarterCrab"),
            profile: Profile::parse("*click*").unwrap(),
        };
        Self::with(Config {
            bot: Some(bot),
            ..Config::default()
        })
    }

    /// Signs on without a stream.
    fn sign_on(&mut self, account: Account) -> Result<SessionToken, Error> {
        self.tokens += 1;
        let token = token(self.tokens);
        self.hub.sign_on(account, token, self.now).map(|()| token)
    }

    /// Signs on, attaches a stream and reads the first `hello`.
    fn on(&mut self, who: &str, buddies: &[&str]) {
        let token = self.sign_on(account(who, buddies)).unwrap();
        self.attach(who, token, Resume::Fresh);
        let first = self.read(who);
        assert!(first[0].starts_with("hello ["), "{first:?}");
        assert_eq!(first.len(), 1, "{first:?}");
    }

    fn attach(&mut self, who: &str, token: SessionToken, resume: Resume) {
        let attached = self.hub.attach(&token, resume, self.now).unwrap();
        let client = Client {
            token,
            stream: attached.stream,
            written: match resume {
                Resume::After(seen) => seen,
                Resume::Fresh | Resume::Since(_) => 0,
            },
            first: attached.events,
        };
        self.clients.insert(who.to_owned(), client);
    }

    /// Everything a stream receives now.
    fn read(&mut self, who: &str) -> Vec<String> {
        let client = self.clients.get_mut(who).unwrap();
        let mut lines = Vec::new();
        let mut batch = Batch {
            events: std::mem::take(&mut client.first),
            open: true,
        };
        loop {
            lines.extend(batch.events.iter().map(|event| line(&event.event)));
            if let Some(last) = batch.events.last() {
                client.written = last.id;
            }
            if !batch.open {
                break;
            }
            batch = self.hub.poll(client.stream, client.written, self.now);
            if batch.open && batch.events.is_empty() {
                break;
            }
        }
        lines
    }

    /// Reads and forgets what everyone has received so far.
    fn quiet(&mut self) {
        let names: Vec<_> = self.clients.keys().cloned().collect();
        for name in names {
            self.read(&name);
        }
        let _ = self.hub.take_wakes();
    }

    fn token(&self, who: &str) -> SessionToken {
        self.clients[who].token
    }

    fn edit(&mut self, who: &str, edit: &Edit) {
        self.hub
            .prepare(&self.clients[who].token, edit, self.now)
            .unwrap();
        self.hub.apply(&self.clients[who].token, edit).unwrap();
    }

    fn im(&mut self, from: &str, to: &str, message: &str) -> Result<Sent, Error> {
        let token = self.token(from);
        self.hub
            .im(&token, &name(to), text(message), Style::default(), self.now)
    }

    fn typing(&mut self, from: &str, to: &str, state: TypingState) {
        let token = self.token(from);
        self.hub.typing(&token, &name(to), state, self.now).unwrap();
    }

    fn away(&mut self, who: &str, message: Option<&str>) {
        let token = self.token(who);
        let message = message.map(|message| AwayText::parse(message).unwrap());
        self.hub.away(&token, message, self.now).unwrap();
    }

    fn warn(&mut self, who: &str, target: &str, anonymous: bool) -> Result<u8, Error> {
        let token = self.token(who);
        self.hub
            .warn(&token, &name(target), anonymous, self.now)
            .map(|warning| warning.level)
    }

    fn sign_off(&mut self, who: &str) {
        let token = self.token(who);
        self.hub.sign_off(&token, self.now).unwrap();
    }

    /// Lets time pass, with a tick at the end.
    fn wait(&mut self, ms: u64) -> Vec<ScreenName> {
        self.now += ms;
        self.hub.tick(self.now)
    }
}
