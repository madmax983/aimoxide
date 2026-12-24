//! Who can see whom.  Presence, IMs, typing, info and warnings all require
//! two people to be [`visible`] to each other.

use vstd::prelude::*;

verus! {

/// Who may see a person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Privacy {
    /// Anyone who is not blocked.
    #[default]
    Everyone,
    /// Only people on the buddy list who are not blocked.
    Buddies,
}

/// Whether the owner of these settings permits another person, given whether
/// that person is on the owner's buddy list and whether the owner blocks them.
pub fn permits(privacy: Privacy, on_buddy_list: bool, blocked: bool) -> (permitted: bool)
    ensures
        permitted == spec_permits(privacy, on_buddy_list, blocked),
        blocked ==> !permitted,
        privacy is Buddies && !on_buddy_list ==> !permitted,
        privacy is Everyone && !blocked ==> permitted,
{
    !blocked && match privacy {
        Privacy::Everyone => true,
        Privacy::Buddies => on_buddy_list,
    }
}

/// Whether two people are visible to each other, given whether each
/// [`permits`] the other.
pub fn visible(a_permits_b: bool, b_permits_a: bool) -> (seen: bool)
    ensures
        seen == spec_visible(a_permits_b, b_permits_a),
{
    a_permits_b && b_permits_a
}

} // verus!

// The specifications and theorems; a cargo build has none of this.
#[cfg(verus_keep_ghost)]
mod model;
#[cfg(verus_keep_ghost)]
pub use model::*;

#[cfg(test)]
mod tests;
