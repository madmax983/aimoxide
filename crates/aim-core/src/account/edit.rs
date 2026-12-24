//! The changes a person can make to their account, and why not.

use super::Privacy;
use crate::limits::{MAX_BLOCKS, MAX_BUDDIES, MAX_GROUPS};
use crate::name::ScreenName;
use crate::text::{GroupName, Profile};

/// One change to an [`Account`](super::Account).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Adds a buddy at the end of a group, creating the group if needed.
    AddBuddy {
        /// Whom to add.
        name: ScreenName,
        /// Where to.
        group: GroupName,
    },
    /// Removes a buddy.
    RemoveBuddy {
        /// Whom to remove.
        name: ScreenName,
    },
    /// Moves a buddy to the end of another, existing group.
    MoveBuddy {
        /// Whom to move.
        name: ScreenName,
        /// Where to.
        group: GroupName,
    },
    /// Adds an empty group at the end of the list.
    AddGroup {
        /// Its name.
        group: GroupName,
    },
    /// Removes an empty group.
    RemoveGroup {
        /// Its name.
        group: GroupName,
    },
    /// Renames a group in place.
    RenameGroup {
        /// Its present name.
        group: GroupName,
        /// Its new name.
        to: GroupName,
    },
    /// Blocks someone.  Blocking them again changes nothing.
    Block {
        /// Whom to block.
        name: ScreenName,
    },
    /// Unblocks someone.  It is no error when they were not blocked.
    Unblock {
        /// Whom to unblock.
        name: ScreenName,
    },
    /// Changes who may see this person.
    SetPrivacy(Privacy),
    /// Replaces the profile.
    SetProfile(Profile),
}

/// Why an [`Edit`] is not possible.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ListError {
    /// The buddy to add is on the list already.
    #[error("{0} is already on your Buddy List.")]
    AlreadyListed(ScreenName),
    /// The buddy to remove or move is not on the list.
    #[error("{0} is not on your Buddy List.")]
    NotListed(ScreenName),
    /// There is no group of that name.
    #[error("You have no group named {0}.")]
    NoSuchGroup(GroupName),
    /// There is a group of that name already.
    #[error("You already have a group named {0}.")]
    GroupExists(GroupName),
    /// The group to remove has buddies in it.
    #[error("The group {0} is not empty. Move or remove its buddies first.")]
    GroupNotEmpty(GroupName),
    /// The buddy list is full.
    #[error("Your Buddy List is full. The limit is {MAX_BUDDIES} buddies.")]
    TooManyBuddies,
    /// There are too many groups.
    #[error("You cannot have more than {MAX_GROUPS} groups.")]
    TooManyGroups,
    /// The block list is full.
    #[error("You cannot block more than {MAX_BLOCKS} people.")]
    TooManyBlocks,
    /// Someone tried to block themselves.
    #[error("You cannot block yourself.")]
    BlockSelf,
}

impl ListError {
    /// The error code of the HTTP API.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NotListed(_) | Self::NoSuchGroup(_) => "not_found",
            Self::AlreadyListed(_) | Self::GroupExists(_) | Self::GroupNotEmpty(_) => "conflict",
            Self::TooManyBuddies | Self::TooManyGroups | Self::TooManyBlocks => "limit_reached",
            Self::BlockSelf => "bad_request",
        }
    }
}
