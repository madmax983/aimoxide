//! Random histories of a small world, compared with a simple model of it.
//!
//! The model recomputes everything from scratch and knows nothing of streams;
//! the clients know only what their streams told them.  Whatever happened, a
//! client that has caught up must show what the model says.

#![allow(clippy::unwrap_used, reason = "this is all test code")]

#[path = "world/client.rs"]
mod client;
#[path = "world/model.rs"]
mod model;
#[path = "world/op.rs"]
mod op;

use aim_core::{
    AwayText, Bot, Config, Edit, Error, Hub, ImText, Profile, Resume, ScreenName, SessionToken,
    StreamId, Style, TypingState,
};
use client::Client;
use model::{Model, PEOPLE};
use op::{op, typed, Op, Return, NAMES};
use proptest::collection::vec;
use proptest::prelude::*;

const START: u64 = 1_000_000_000;
const GRACE: u64 = 20_000;
/// One session as the test drives it: its token, its stream if it has one,
/// and the client at the other end.
struct Seat {
    token: SessionToken,
    stream: Option<StreamId>,
    client: Client,
}

struct World {
    hub: Hub,
    model: Model,
    seats: Vec<Option<Seat>>,
    dead: Vec<SessionToken>,
    now: u64,
    tokens: u8,
    outbox: usize,
}

impl World {
    fn new(outbox: usize) -> Self {
        let bot = Bot {
            name: typed(PEOPLE, false),
            profile: Profile::default(),
        };
        let config = Config {
            bot: Some(bot),
            outbox,
            grace_ms: GRACE,
            ..Config::default()
        };
        Self {
            hub: Hub::new(config, START),
            model: Model::new(NAMES.map(|name| ScreenName::parse(name).unwrap()), START),
            seats: (0..PEOPLE).map(|_| None).collect(),
            dead: Vec::new(),
            now: START,
            tokens: 0,
            outbox,
        }
    }

    fn token(&self, p: usize) -> Option<SessionToken> {
        self.seats[p].as_ref().map(|seat| seat.token)
    }

    /// Reads the stream of `p` until it is empty or over.
    fn catch_up(&mut self, p: usize) -> bool {
        let Some(seat) = &mut self.seats[p] else {
            return true;
        };
        let Some(stream) = seat.stream else {
            return true;
        };
        loop {
            let batch = self.hub.poll(stream, seat.client.last(), self.now);
            assert!(batch.events.len() <= self.outbox + 2);
            seat.client
                .check_gaps(&batch.events, batch.open, self.outbox);
            seat.client.receive(&batch.events);
            if !batch.open || batch.events.is_empty() {
                return batch.open;
            }
        }
    }

    /// The session of `p` has ended.  Its stream still hears why.
    fn ended(&mut self, p: usize, reason: &str) {
        let had_stream = self.seats[p]
            .as_ref()
            .is_some_and(|seat| seat.stream.is_some());
        let open = self.catch_up(p);
        let seat = self.seats[p].take().unwrap();
        assert_eq!(open, !had_stream);
        assert_eq!(seat.client.bye(), had_stream.then_some(reason));
        if had_stream {
            self.model.check_ims(p, &seat.client);
        }
        self.dead.push(seat.token);
        self.model.sign_off(p);
    }

    fn sign_on(&mut self, p: usize) {
        self.tokens += 1;
        let token = SessionToken::new([self.tokens; 32]);
        self.hub
            .sign_on(self.model.account(p).clone(), token, self.now)
            .unwrap();
        if self.seats[p].is_some() {
            self.ended(p, "signed_on_elsewhere");
        }
        self.model.sign_on(p, self.now);
        self.seats[p] = Some(Seat {
            token,
            stream: None,
            client: Client::default(),
        });
    }

    fn attach(&mut self, p: usize, back: Return) {
        let Some(seat) = &mut self.seats[p] else {
            return;
        };
        let seen = seat.client.resume_point();
        let resume = match (back, seen) {
            // Without a hello this page has no event to resume after.
            (Return::Resumed, Some(seen)) if !seat.client.view().is_null() => Resume::After(seen),
            (Return::Fresh, _) if !seat.client.robbed => {
                seat.client.forget();
                Resume::Fresh
            }
            (_, Some(seen)) => {
                seat.client.reload();
                Resume::Since(seen)
            }
            (_, None) => Resume::Fresh,
        };
        seat.client.robbed = false;
        let attached = self.hub.attach(&seat.token, resume, self.now).unwrap();
        if let Some(older) = seat.stream.replace(attached.stream) {
            let batch = self.hub.poll(older, 0, self.now);
            assert!(!batch.open);
            assert_eq!(batch.events.len(), 1);
            assert!(batch.events[0]
                .event
                .data()
                .unwrap()
                .contains(r#""replaced""#));
        }
        assert!(attached.events.len() <= self.outbox + 1);
        seat.client.check_gaps(&attached.events, true, self.outbox);
        // The first batch is as mortal as any other.
        seat.client.offer(attached.events);
    }

    fn die(&mut self, p: usize, got: usize, sure: usize) {
        let Some(seat) = &mut self.seats[p] else {
            return;
        };
        let Some(stream) = seat.stream.take() else {
            return;
        };
        let known = seat.client.last();
        let mut events = seat.client.take_offer();
        if events.is_empty() {
            events = self.hub.poll(stream, known, self.now).events;
            seat.client.check_gaps(&events, true, self.outbox);
        }
        // `sure` were written, `got` arrived: a network can swallow the rest.
        let sure = events
            .iter()
            .take(sure)
            .map(|event| event.id)
            .next_back()
            .unwrap_or(known);
        events.truncate(got);
        // Without any event there is no resume point to return with.
        let arrived = events.last().map_or(known, |event| event.id);
        let sure = if seat.client.resume_point().is_none() && events.is_empty() {
            known
        } else {
            sure
        };
        seat.client.robbed |= sure > arrived;
        seat.client.receive(&events);
        self.hub.detach(stream, sure, self.now);
        self.model.detach(p, self.now);
    }

    fn im(&mut self, p: usize, q: usize) {
        let Some(token) = self.token(p) else { return };
        let to = typed(q, true);
        let text = ImText::parse("hi").unwrap();
        match self.hub.im(&token, &to, text, Style::default(), self.now) {
            Ok(sent) => {
                assert!(self.model.reaches(p, q), "{} to {}", NAMES[p], NAMES[q]);
                assert_eq!(sent.for_bot, q == PEOPLE);
                self.model.im(p, q, sent.id);
            }
            Err(Error::NotOnline(name)) => {
                assert!(!self.model.reaches(p, q));
                assert_eq!(name, to);
            }
            Err(Error::WarnedOut) => assert_eq!(self.model.level(p, self.now), 100),
            Err(error) => assert_eq!(error, Error::TooManyIms),
        }
    }

    fn warn(&mut self, p: usize, q: usize, anonymous: bool) {
        let Some(token) = self.token(p) else { return };
        let result = self.hub.warn(&token, &typed(q, false), anonymous, self.now);
        if result == Err(Error::TooManyRequests) {
            return;
        }
        let expected = self.model.warn(p, q, anonymous, self.now);
        assert_eq!(
            result
                .as_ref()
                .map(|warning| warning.level)
                .map_err(Error::code),
            expected
        );
    }

    fn edit(&mut self, p: usize, edit: &Edit) {
        let Some(token) = self.token(p) else { return };
        match self.hub.prepare(&token, edit, self.now) {
            Ok(account) => {
                self.hub.apply(&token, edit).unwrap();
                assert_eq!(self.hub.account(&token), Some(&account));
                self.model.set_account(p, account);
            }
            Err(Error::List(_)) => assert!(self.hub.apply(&token, edit).is_err()),
            Err(error) => assert_eq!(error, Error::TooManyRequests),
        }
    }

    fn wait(&mut self, ms: u64) {
        self.now += ms;
        let expected = self.model.expired(self.now, GRACE);
        let ended = self.hub.tick(self.now);
        let mut ended: Vec<_> = ended.iter().map(ScreenName::as_str).collect();
        ended.sort_unstable();
        assert_eq!(
            ended,
            expected.iter().map(|p| NAMES[*p]).collect::<Vec<_>>()
        );
        for p in expected {
            self.ended(p, "");
        }
        self.model.tick(self.now);
    }

    fn run(&mut self, op: Op) {
        let now = self.now;
        match op {
            Op::SignOn(p) => self.sign_on(p),
            Op::SignOff(p) => {
                if let Some(token) = self.token(p) {
                    self.hub.sign_off(&token, now).unwrap();
                    self.ended(p, "signed_off");
                }
            }
            Op::Kick(p) => {
                let online = self.seats[p].is_some();
                assert_eq!(self.hub.kick(typed(p, true).key(), None, now), online);
                if online {
                    self.ended(p, "kicked");
                }
            }
            Op::Attach(p, back) => {
                self.attach(p, back);
                self.model.attach(p);
            }
            Op::Die(p, got, sure) => self.die(p, got, sure),
            Op::CatchUp(p) => assert!(self.catch_up(p)),
            Op::Im(p, q) => self.im(p, q),
            Op::Typing(p, q, state) => {
                if let Some(token) = self.token(p) {
                    self.hub
                        .typing(&token, &typed(q, true), state, now)
                        .unwrap();
                }
            }
            Op::Away(p, message) => {
                let message = message.map(|n| AwayText::parse(&format!("away {n}")).unwrap());
                if let Some(token) = self.token(p) {
                    if self.hub.away(&token, message.clone(), now).is_ok() {
                        self.model.away(p, message);
                    }
                }
            }
            Op::Idle(p, seconds) => {
                if let Some(token) = self.token(p) {
                    if self.hub.idle(&token, seconds, now).is_ok() {
                        self.model.idle(p, seconds, now);
                    }
                }
            }
            Op::Warn(p, q, anonymous) => self.warn(p, q, anonymous),
            Op::Edit(p, edit) => self.edit(p, &edit),
            Op::BotReplies(p) => {
                let key = typed(p, false).key().clone();
                let text = ImText::parse("*click*").unwrap();
                let shown = self.hub.bot_typing(&key, TypingState::Typing);
                assert_eq!(
                    shown,
                    self.seats[p].is_some() && self.model.reaches(p, PEOPLE)
                );
                assert_eq!(self.hub.bot_reply(&key, text, Style::default(), now), shown);
            }
            Op::Broadcast => {
                let online = self.seats.iter().flatten().count();
                assert_eq!(self.hub.broadcast(ImText::parse("notice").unwrap()), online);
            }
            Op::Wait(ms) => self.wait(ms),
        }
    }

    fn check(&self) {
        let online = self.hub.online();
        assert_eq!(
            online.iter().map(ScreenName::as_str).collect::<Vec<_>>(),
            self.model.online()
        );
        for (p, seat) in self.seats.iter().enumerate() {
            if let Some(seat) = seat {
                assert_eq!(self.hub.whoami(&seat.token).unwrap().as_str(), NAMES[p]);
            }
        }
        assert!(self
            .dead
            .iter()
            .all(|token| self.hub.whoami(token).is_none()));
    }

    /// Lets everyone catch up, reconnecting those without a stream, and
    /// compares what they see.
    fn check_views(&mut self, back: Return) {
        for (p, name) in NAMES.iter().enumerate().take(PEOPLE) {
            if self.seats[p]
                .as_ref()
                .is_some_and(|seat| seat.stream.is_none())
            {
                self.run(Op::Attach(p, back));
            }
            assert!(self.catch_up(p));
            if let Some(seat) = &self.seats[p] {
                assert_eq!(seat.client.view(), &self.model.view(p), "{name}'s view");
                for typist in seat.client.typists() {
                    let q = NAMES.iter().position(|other| *other == typist).unwrap();
                    assert!(self.model.reaches(p, q), "{name} sees {typist} typing");
                }
                self.model.check_ims(p, &seat.client);
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 400, ..ProptestConfig::default() })]

    #[test]
    fn clients_see_the_world_as_it_is(
        outbox in prop_oneof![Just(256usize), 2..8usize],
        back in prop_oneof![Just(Return::Resumed), Just(Return::Fresh), Just(Return::Reloaded)],
        ops in vec(op(), 1..150),
    ) {
        let mut world = World::new(outbox);
        for (n, op) in ops.into_iter().enumerate() {
            world.run(op);
            world.check();
            if n % 40 == 39 {
                world.check_views(Return::Resumed);
            }
        }
        world.check_views(back);
    }
}
