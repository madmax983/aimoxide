//! The numbers of `docs/design.md`: rate limits and list sizes.

use aim_rules::bucket::Rate;

/// The most buddies on one list.
pub const MAX_BUDDIES: usize = 500;
/// The most groups on one list.
pub const MAX_GROUPS: usize = 50;
/// The most people one person can block.
pub const MAX_BLOCKS: usize = 500;

/// Instant messages, for a sender who has not been warned.
pub(crate) const IM_RATE: Rate = Rate::new(10, 1_000);
/// Everything else a session posts.
pub(crate) const REQUEST_RATE: Rate = Rate::new(60, 200);
/// Sign-ons from one client address.
pub(crate) const SIGN_ON_RATE: Rate = Rate::new(10, 6_000);
/// Registrations from one client address.
pub(crate) const REGISTRATION_RATE: Rate = Rate::new(5, 600_000);
