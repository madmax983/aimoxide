//! One person's session.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use aim_rules::bucket::Bucket;
use aim_rules::outbox::Outbox;
use aim_rules::session::{Lifecycle, Phase};

use super::stream::StreamId;
use crate::account::Account;
use crate::event::{Buddy, Event, GroupView, Me, Roster, Status};
use crate::limits::REQUEST_RATE;
use crate::name::{NameKey, ScreenName};
use crate::text::AwayText;
use crate::token::SessionToken;

/// What waits in an outbox.
///
/// It may wait there long after it was sent, for a client that lost it.  So
/// what can be large and looked up again is only a mark, which becomes an
/// event when it is handed out: five hundred buddies take some 50 kB, and
/// every change of the list would keep them all once more.
pub(super) enum Queued {
    Event(Arc<Event>),
    /// The person's own state has changed.
    Me,
    /// Their lists have changed.
    Roster,
}

pub(super) struct Session {
    pub(super) serial: u64,
    pub(super) token: SessionToken,
    pub(super) account: Account,
    pub(super) signed_on_at: u64,
    pub(super) away: Option<AwayText>,
    pub(super) idle_since: Option<u64>,
    /// The warning level as last announced; the true one falls by itself.
    pub(super) level: u8,
    /// Who has had the automatic answer in this away period.
    pub(super) answered: HashSet<NameKey>,
    /// Who has sent an IM since this person last warned them.
    pub(super) evidence: HashSet<NameKey>,
    /// Whom this person has a typing notice open with, and who has one open
    /// with them.  Each entry has its mirror in the other session, except
    /// that the bot has no session.
    pub(super) typing_to: BTreeSet<NameKey>,
    pub(super) typing_from: BTreeMap<NameKey, ScreenName>,
    /// The view of every buddy, as last told to the client.
    pub(super) views: HashMap<NameKey, Buddy>,
    pub(super) life: Lifecycle,
    pub(super) outbox: Outbox<Queued>,
    /// The last event known to have been written to a stream.
    pub(super) sent: u64,
    /// The highest number given to a stream; `None` before the first.  A
    /// client that claims to have seen more is remembering another session.
    pub(super) handed: Option<u64>,
    requests: Bucket,
}

impl Session {
    pub(super) fn new(
        serial: u64,
        token: SessionToken,
        account: Account,
        level: u8,
        outbox: usize,
        now_ms: u64,
    ) -> Self {
        Self {
            serial,
            token,
            account,
            signed_on_at: now_ms,
            away: None,
            idle_since: None,
            level,
            answered: HashSet::new(),
            evidence: HashSet::new(),
            typing_to: BTreeSet::new(),
            typing_from: BTreeMap::new(),
            views: HashMap::new(),
            life: Lifecycle::new(now_ms),
            outbox: Outbox::new(outbox),
            sent: 0,
            handed: None,
            requests: Bucket::new(now_ms, REQUEST_RATE),
        }
    }

    pub(super) const fn key(&self) -> &NameKey {
        self.account.name().key()
    }

    pub(super) fn may_request(&mut self, now_ms: u64) -> bool {
        self.requests.try_take(now_ms, REQUEST_RATE)
    }

    /// The attached stream.
    pub(super) fn stream(&self) -> Option<StreamId> {
        match self.life.phase() {
            Phase::Attached { stream } => Some(StreamId {
                session: self.serial,
                number: stream,
            }),
            Phase::Detached { .. } | Phase::Gone => None,
        }
    }

    /// Queues an event and returns the stream that is to be woken.
    pub(super) fn push(&mut self, event: Queued) -> Option<StreamId> {
        self.outbox.push(event)?;
        self.stream()
    }

    pub(super) fn me(&self) -> Me {
        Me {
            screen_name: self.account.name().clone(),
            warning: self.level,
            away_message: self.away.clone(),
            idle_since: self.idle_since,
            privacy: self.account.privacy(),
            profile: self.account.profile().clone(),
            signed_on_at: self.signed_on_at,
        }
    }

    /// What someone who can see this person sees.
    pub(super) fn buddy(&self) -> Buddy {
        Buddy {
            screen_name: self.account.name().clone(),
            status: if self.away.is_some() {
                Status::Away
            } else {
                Status::Online
            },
            away_message: self.away.clone(),
            idle_since: self.idle_since,
            warning: self.level,
            signed_on_at: Some(self.signed_on_at),
        }
    }

    pub(super) fn roster(&self) -> Roster {
        Roster {
            groups: self.groups(),
            blocked: self.blocked(),
        }
    }

    pub(super) fn groups(&self) -> Vec<GroupView> {
        let view = |buddy: &ScreenName| {
            self.views
                .get(buddy.key())
                .cloned()
                .unwrap_or_else(|| Buddy::offline(buddy.clone()))
        };
        self.account
            .groups()
            .iter()
            .map(|group| GroupView {
                name: group.name.clone(),
                buddies: group.buddies.iter().map(view).collect(),
            })
            .collect()
    }

    pub(super) fn blocked(&self) -> Vec<ScreenName> {
        self.account.blocks().cloned().collect()
    }
}
