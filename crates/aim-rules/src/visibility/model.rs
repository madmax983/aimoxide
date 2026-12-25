//! Visibility as a relation between two people's settings.

use vstd::prelude::*;

use super::Privacy;

verus! {

pub open spec fn spec_permits(privacy: Privacy, on_buddy_list: bool, blocked: bool) -> bool {
    !blocked && (privacy is Buddies ==> on_buddy_list)
}

pub open spec fn spec_visible(a_permits_b: bool, b_permits_a: bool) -> bool {
    a_permits_b && b_permits_a
}

/// One person's settings towards one other person.
pub ghost struct Stance {
    pub privacy: Privacy,
    pub on_buddy_list: bool,
    pub blocked: bool,
}

pub open spec fn sees(a: Stance, b: Stance) -> bool {
    spec_visible(
        spec_permits(a.privacy, a.on_buddy_list, a.blocked),
        spec_permits(b.privacy, b.on_buddy_list, b.blocked),
    )
}

/// A sees B exactly when B sees A.
pub proof fn lemma_symmetric(a: Stance, b: Stance)
    ensures
        sees(a, b) == sees(b, a),
{
}

/// A block in either direction hides both people from each other.
pub proof fn lemma_block_hides_both(a: Stance, b: Stance)
    requires
        a.blocked || b.blocked,
    ensures
        !sees(a, b),
        !sees(b, a),
{
}

/// Someone who shows only to buddies is never seen by, and never sees, a
/// person who is not on their list.
pub proof fn lemma_buddies_only(a: Stance, b: Stance)
    requires
        a.privacy is Buddies,
        !a.on_buddy_list,
    ensures
        !sees(a, b),
        !sees(b, a),
{
}

} // verus!
