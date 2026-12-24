//! A client that believes whatever its stream says.

use std::collections::{BTreeMap, BTreeSet};

use aim_core::{Numbered, ScreenName};
use serde_json::{json, Value};

/// The state of one client, built from events alone.
#[derive(Default)]
pub(crate) struct Client {
    /// `me`, `groups` and `blocked`; null before the first `hello`.
    view: Value,
    last: Option<u64>,
    typists: BTreeSet<String>,
    bye: Option<String>,
    /// Handed to the stream with the attach and not written yet.
    offered: Vec<Numbered>,
    /// IMs from people by number, over all reloads of this session.
    pub(crate) ims: BTreeMap<u64, Value>,
    /// Whether something was written that never arrived.  Only a client that
    /// says where it was gets it.
    pub(crate) robbed: bool,
    /// Whether a `hello` ever said that events were lost.
    pub(crate) missed: bool,
}

fn key(name: &Value) -> String {
    ScreenName::parse(name.as_str().unwrap())
        .unwrap()
        .key()
        .to_string()
}

impl Client {
    /// The page is loaded again, but remembers how far it was.
    pub(crate) fn reload(&mut self) {
        self.view = Value::Null;
        self.typists.clear();
        self.offered.clear();
    }

    /// Another page: all is forgotten, but for the test's records.
    pub(crate) fn forget(&mut self) {
        let (ims, missed) = (std::mem::take(&mut self.ims), self.missed);
        *self = Self {
            ims,
            missed,
            ..Self::default()
        };
    }

    pub(crate) fn offer(&mut self, events: Vec<Numbered>) {
        self.offered = events;
    }

    pub(crate) fn take_offer(&mut self) -> Vec<Numbered> {
        std::mem::take(&mut self.offered)
    }

    /// The number the stream reports as written; it writes its first batch
    /// before it asks.
    pub(crate) fn last(&mut self) -> u64 {
        let offered = self.take_offer();
        self.receive(&offered);
        self.last.unwrap_or(0)
    }

    pub(crate) fn resume_point(&self) -> Option<u64> {
        self.last
    }

    pub(crate) fn bye(&self) -> Option<&str> {
        self.bye.as_deref()
    }

    pub(crate) fn view(&self) -> &Value {
        &self.view
    }

    pub(crate) fn typists(&self) -> &BTreeSet<String> {
        &self.typists
    }

    /// A session that is over has no snapshot to offer for lost events: what
    /// is left of them just comes before the `bye`.
    pub(crate) fn allow_gap(&mut self, events: &[Numbered]) {
        if let Some(first) = events.first() {
            if first.event.kind() != "bye" && self.last.is_none_or(|last| last + 1 < first.id) {
                self.last = Some(first.id - 1);
                self.missed = true;
            }
        }
    }

    pub(crate) fn receive(&mut self, events: &[Numbered]) {
        for numbered in events {
            let data = serde_json::from_str(&numbered.event.data().unwrap()).unwrap();
            self.apply(numbered.id, numbered.event.kind(), data);
        }
    }

    fn apply(&mut self, id: u64, kind: &str, data: Value) {
        assert_eq!(self.bye, None, "{kind} after the bye");
        if kind == "hello" {
            assert!(
                self.last.is_none_or(|last| id >= last),
                "{id} after {:?}",
                self.last
            );
        } else {
            assert_eq!(Some(id), self.last.map(|last| last + 1), "{kind}");
        }
        self.last = Some(id);
        match kind {
            "hello" => {
                self.missed |= data["missed"] == true;
                self.view = json!({
                    "me": data["me"], "groups": data["groups"], "blocked": data["blocked"],
                });
                self.typists.clear();
            }
            "self" => self.view["me"] = data,
            "roster" => {
                self.view["groups"] = data["groups"].clone();
                self.view["blocked"] = data["blocked"].clone();
            }
            "presence" => self.presence(&data),
            "im" => {
                assert!(data["warning"].as_u64().unwrap() <= 100);
                if data["from"] != "SmarterCrab" {
                    self.ims.insert(data["id"].as_u64().unwrap(), data);
                }
            }
            "typing" => {
                let from = data["from"].as_str().unwrap().to_owned();
                if data["state"] == "stopped" {
                    self.typists.remove(&from);
                } else {
                    self.typists.insert(from);
                }
            }
            "warned" => assert!((1..=100).contains(&data["level"].as_u64().unwrap())),
            "notice" => assert_eq!(data["text"], "notice"),
            "bye" => self.bye = Some(data["reason"].as_str().unwrap().to_owned()),
            other => panic!("unknown event {other}"),
        }
    }

    fn presence(&mut self, data: &Value) {
        assert!(data["warning"].as_u64().unwrap() <= 100);
        let who = key(&data["screenName"]);
        for group in self.view["groups"].as_array_mut().unwrap() {
            for buddy in group["buddies"].as_array_mut().unwrap() {
                if key(&buddy["screenName"]) == who {
                    *buddy = data.clone();
                }
            }
        }
    }
}
