//! What is true, computed the simple way.

use std::collections::{BTreeMap, BTreeSet};

use aim_core::{Account, AwayText, ScreenName};
use aim_rules::warning::Level;
use serde_json::{json, Value};

use crate::client::Client;

/// How many of the names belong to people; the next is the bot's.
pub(crate) const PEOPLE: usize = 5;

struct Session {
    signed_on_at: u64,
    away: Option<AwayText>,
    idle_since: Option<u64>,
    detached_since: Option<u64>,
    level: u8,
    answered: BTreeSet<usize>,
    evidence: BTreeSet<usize>,
    /// The IMs that must arrive, by number: sender and whether automatic.
    ims: BTreeMap<u64, (usize, bool)>,
}

pub(crate) struct Model {
    names: [ScreenName; PEOPLE + 2],
    accounts: Vec<Account>,
    sessions: Vec<Option<Session>>,
    levels: [Level; PEOPLE],
    started_at: u64,
}

impl Model {
    pub(crate) fn new(names: [ScreenName; PEOPLE + 2], started_at: u64) -> Self {
        let account = |name: &ScreenName| Account::new(name.clone(), Some(&names[PEOPLE]), 1);
        Self {
            accounts: names[..PEOPLE].iter().map(account).collect(),
            names,
            sessions: (0..PEOPLE).map(|_| None).collect(),
            levels: [Level::new(); PEOPLE],
            started_at,
        }
    }

    pub(crate) fn account(&self, p: usize) -> &Account {
        &self.accounts[p]
    }

    pub(crate) fn set_account(&mut self, p: usize, account: Account) {
        self.accounts[p] = account;
    }

    pub(crate) fn level(&self, p: usize, now: u64) -> u8 {
        self.levels[p].at(now)
    }

    pub(crate) fn online(&self) -> Vec<&str> {
        (0..PEOPLE)
            .filter(|p| self.sessions[*p].is_some())
            .map(|p| self.names[p].as_str())
            .collect()
    }

    pub(crate) fn sign_on(&mut self, p: usize, now: u64) {
        self.sessions[p] = Some(Session {
            signed_on_at: now,
            away: None,
            idle_since: None,
            detached_since: Some(now),
            level: self.level(p, now),
            answered: BTreeSet::new(),
            evidence: BTreeSet::new(),
            ims: BTreeMap::new(),
        });
    }

    pub(crate) fn sign_off(&mut self, p: usize) {
        self.sessions[p] = None;
    }

    pub(crate) fn attach(&mut self, p: usize) {
        if let Some(session) = &mut self.sessions[p] {
            session.detached_since = None;
        }
    }

    pub(crate) fn detach(&mut self, p: usize, now: u64) {
        self.sessions[p].as_mut().unwrap().detached_since = Some(now);
    }

    pub(crate) fn expired(&self, now: u64, grace: u64) -> Vec<usize> {
        let is_over =
            |session: &Session| session.detached_since.is_some_and(|at| at + grace <= now);
        (0..PEOPLE)
            .filter(|p| self.sessions[*p].as_ref().is_some_and(is_over))
            .collect()
    }

    pub(crate) fn tick(&mut self, now: u64) {
        for p in 0..PEOPLE {
            let level = self.level(p, now);
            if let Some(session) = &mut self.sessions[p] {
                session.level = level;
            }
        }
    }

    /// Whether `q` is signed on and the two permit each other.
    pub(crate) fn reaches(&self, p: usize, q: usize) -> bool {
        let permits = |a: usize, b: usize| self.accounts[a].permits(self.names[b].key());
        match q {
            PEOPLE => permits(p, q),
            q if q > PEOPLE => false,
            q => self.sessions[q].is_some() && (p == q || (permits(p, q) && permits(q, p))),
        }
    }

    pub(crate) fn away(&mut self, p: usize, message: Option<AwayText>) {
        let session = self.sessions[p].as_mut().unwrap();
        if session.away != message {
            session.away = message;
            session.answered.clear();
        }
    }

    pub(crate) fn idle(&mut self, p: usize, seconds: Option<u64>, now: u64) {
        let session = self.sessions[p].as_mut().unwrap();
        session.idle_since = seconds.map(|seconds| {
            let since = (now - seconds * 1_000).max(session.signed_on_at);
            session.idle_since.unwrap_or(since)
        });
    }

    pub(crate) fn im(&mut self, p: usize, q: usize, id: u64) {
        if q >= PEOPLE {
            return;
        }
        let recipient = self.sessions[q].as_mut().unwrap();
        recipient.ims.insert(id, (p, false));
        recipient.evidence.insert(p);
        if recipient.away.is_some() && recipient.answered.insert(p) && p != q {
            self.sessions[p]
                .as_mut()
                .unwrap()
                .ims
                .insert(id + 1, (q, true));
        }
    }

    pub(crate) fn warn(
        &mut self,
        p: usize,
        q: usize,
        anonymous: bool,
        now: u64,
    ) -> Result<u8, &'static str> {
        if !self.reaches(p, q) {
            return Err("not_online");
        }
        if p == q || q == PEOPLE || !self.sessions[p].as_mut().unwrap().evidence.remove(&q) {
            return Err("forbidden");
        }
        let level = self.levels[q].raise(now, anonymous);
        self.sessions[q].as_mut().unwrap().level = level;
        Ok(level)
    }

    /// What the client of `p` has to show.
    pub(crate) fn view(&self, p: usize) -> Value {
        let session = self.sessions[p].as_ref().unwrap();
        let account = &self.accounts[p];
        let groups: Vec<_> = account
            .groups()
            .iter()
            .map(|group| {
                let buddies: Vec<_> = group.buddies.iter().map(|b| self.buddy(p, b)).collect();
                json!({"name": group.name, "buddies": buddies})
            })
            .collect();
        json!({
            "me": {
                "screenName": self.names[p], "warning": session.level,
                "awayMessage": session.away, "idleSince": session.idle_since,
                "privacy": account.privacy(), "profile": account.profile(),
                "signedOnAt": session.signed_on_at,
            },
            "groups": groups,
            "blocked": account.blocks().collect::<Vec<_>>(),
        })
    }

    fn buddy(&self, p: usize, listed: &ScreenName) -> Value {
        let q = self
            .names
            .iter()
            .position(|name| name.key() == listed.key())
            .unwrap();
        if !self.reaches(p, q) {
            return json!({
                "screenName": listed, "status": "offline", "awayMessage": null,
                "idleSince": null, "warning": 0, "signedOnAt": null,
            });
        }
        let Some(session) = self.sessions.get(q).and_then(Option::as_ref) else {
            return json!({
                "screenName": self.names[q], "status": "online", "awayMessage": null,
                "idleSince": null, "warning": 0, "signedOnAt": self.started_at,
            });
        };
        json!({
            "screenName": self.names[q],
            "status": if session.away.is_some() { "away" } else { "online" },
            "awayMessage": session.away, "idleSince": session.idle_since,
            "warning": session.level, "signedOnAt": session.signed_on_at,
        })
    }

    /// Nothing arrived that was not sent to `p`, and nothing is missing
    /// unless the client was told so.
    pub(crate) fn check_ims(&self, p: usize, client: &Client) {
        let sent = &self.sessions[p].as_ref().unwrap().ims;
        for (id, im) in &client.ims {
            let (from, auto) = sent[id];
            assert_eq!(
                (&im["from"], &im["auto"]),
                (&json!(self.names[from]), &json!(auto))
            );
        }
        if !client.missed {
            assert_eq!(client.ims.len(), sent.len());
        }
    }
}
