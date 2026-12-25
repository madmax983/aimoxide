//! What a person keeps between sessions: the buddy list, the block list,
//! privacy and profile.  Changes are pure; storing them is up to the caller.

mod edit;

use std::collections::{BTreeMap, HashMap};

use aim_rules::visibility::{self, permits};
use serde::{Deserialize, Serialize};

use crate::limits::{MAX_BLOCKS, MAX_BUDDIES, MAX_GROUPS};
use crate::name::{NameKey, ScreenName};
use crate::text::{GroupName, Profile};

pub use edit::{Edit, ListError};

/// Who may see a person and send them messages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Privacy {
    /// Everyone who is not blocked.
    #[default]
    Everyone,
    /// Only people on the buddy list who are not blocked.
    Buddies,
}

impl Privacy {
    /// The name used in JSON, for storage.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Buddies => "buddies",
        }
    }

    /// Reads [`as_str`](Self::as_str) back.
    pub fn parse(text: &str) -> Option<Self> {
        [Self::Everyone, Self::Buddies]
            .into_iter()
            .find(|p| p.as_str() == text)
    }
}

impl From<Privacy> for visibility::Privacy {
    fn from(privacy: Privacy) -> Self {
        match privacy {
            Privacy::Everyone => Self::Everyone,
            Privacy::Buddies => Self::Buddies,
        }
    }
}

/// One group of the buddy list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// Its name, unique on the list.
    pub name: GroupName,
    /// Its buddies in order, spelled the way the owner typed them.
    pub buddies: Vec<ScreenName>,
}

/// A person's stored settings.  A buddy is in exactly one group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    name: ScreenName,
    groups: Vec<Group>,
    /// Everyone in `groups`.
    listed: HashMap<NameKey, ScreenName>,
    blocks: BTreeMap<NameKey, ScreenName>,
    privacy: Privacy,
    profile: Profile,
    member_since: u64,
}

impl Account {
    /// The groups of a new account; the bot, if any, is in the first.
    const FIRST_GROUPS: [&'static str; 3] = ["Buddies", "Family", "Co-Workers"];

    /// The account of someone who has just registered.
    pub fn new(name: ScreenName, bot: Option<&ScreenName>, member_since: u64) -> Self {
        let mut groups: Vec<Group> = Self::FIRST_GROUPS
            .iter()
            .filter_map(|name| GroupName::parse(name).ok())
            .map(|name| Group {
                name,
                buddies: Vec::new(),
            })
            .collect();
        if let Some(first) = groups.first_mut() {
            first.buddies.extend(bot.cloned());
        }
        let nobody = std::iter::empty();
        Self::restore(
            name,
            groups,
            nobody,
            Privacy::default(),
            Profile::default(),
            member_since,
        )
    }

    /// An account from storage.  The size limits are not applied, and of
    /// groups or buddies that appear twice only the first counts.
    pub fn restore(
        name: ScreenName,
        groups: Vec<Group>,
        blocks: impl IntoIterator<Item = ScreenName>,
        privacy: Privacy,
        profile: Profile,
        member_since: u64,
    ) -> Self {
        let mut account = Self {
            name,
            groups: Vec::with_capacity(groups.len()),
            listed: HashMap::new(),
            blocks: blocks
                .into_iter()
                .map(|name| (name.key().clone(), name))
                .collect(),
            privacy,
            profile,
            member_since,
        };
        for mut group in groups {
            if account.group(&group.name).is_none() {
                group.buddies.retain(|buddy| account.note_listed(buddy));
                account.groups.push(group);
            }
        }
        account
    }

    /// The screen name in the spelling it was registered with.
    pub const fn name(&self) -> &ScreenName {
        &self.name
    }

    /// The buddy list, in order.
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// Everyone on the buddy list, in order.
    pub fn buddies(&self) -> impl Iterator<Item = &ScreenName> {
        self.groups.iter().flat_map(|group| &group.buddies)
    }

    /// The blocked people, ordered by key, spelled the way the owner typed them.
    pub fn blocks(&self) -> impl Iterator<Item = &ScreenName> {
        self.blocks.values()
    }

    /// Who may see this person.
    pub const fn privacy(&self) -> Privacy {
        self.privacy
    }

    /// The profile.
    pub const fn profile(&self) -> &Profile {
        &self.profile
    }

    /// When the account was registered.
    pub const fn member_since(&self) -> u64 {
        self.member_since
    }

    /// Whether someone is on the buddy list.
    pub fn lists(&self, key: &NameKey) -> bool {
        self.listed.contains_key(key)
    }

    /// The name of a buddy as the owner typed it.
    pub(crate) fn listed_as(&self, key: &NameKey) -> Option<&ScreenName> {
        self.listed.get(key)
    }

    /// Whether these settings permit someone to see this person.  They see
    /// each other only when both permit it.
    pub fn permits(&self, key: &NameKey) -> bool {
        permits(
            self.privacy.into(),
            self.lists(key),
            self.blocks.contains_key(key),
        )
    }

    /// Makes one change, or none at all when it returns an error.
    pub fn apply(&mut self, edit: &Edit) -> Result<(), ListError> {
        match edit {
            Edit::AddBuddy { name, group } => self.add_buddy(name, group),
            Edit::RemoveBuddy { name } => self.take_buddy(name).map(drop),
            Edit::MoveBuddy { name, group } => self.move_buddy(name, group),
            Edit::AddGroup { group } => self.add_group(group).map(drop),
            Edit::RemoveGroup { group } => self.remove_group(group),
            Edit::RenameGroup { group, to } => self.rename_group(group, to),
            Edit::Block { name } => self.block(name),
            Edit::Unblock { name } => {
                self.blocks.remove(name.key());
                Ok(())
            }
            Edit::SetPrivacy(privacy) => {
                self.privacy = *privacy;
                Ok(())
            }
            Edit::SetProfile(profile) => {
                self.profile = profile.clone();
                Ok(())
            }
        }
    }

    /// Indexes a buddy.  Returns whether they are new.
    fn note_listed(&mut self, buddy: &ScreenName) -> bool {
        self.listed
            .insert(buddy.key().clone(), buddy.clone())
            .is_none()
    }

    fn group(&self, name: &GroupName) -> Option<usize> {
        self.groups.iter().position(|group| group.name == *name)
    }

    fn existing_group(&self, name: &GroupName) -> Result<usize, ListError> {
        self.group(name)
            .ok_or_else(|| ListError::NoSuchGroup(name.clone()))
    }

    fn add_buddy(&mut self, name: &ScreenName, group: &GroupName) -> Result<(), ListError> {
        if self.lists(name.key()) {
            return Err(ListError::AlreadyListed(name.clone()));
        }
        if self.listed.len() >= MAX_BUDDIES {
            return Err(ListError::TooManyBuddies);
        }
        let index = match self.group(group) {
            Some(index) => index,
            None => self.add_group(group)?,
        };
        self.groups[index].buddies.push(name.clone());
        self.note_listed(name);
        Ok(())
    }

    /// Removes a buddy and returns the name as it was on the list.
    fn take_buddy(&mut self, name: &ScreenName) -> Result<ScreenName, ListError> {
        for group in &mut self.groups {
            if let Some(at) = group.buddies.iter().position(|b| b.key() == name.key()) {
                self.listed.remove(name.key());
                return Ok(group.buddies.remove(at));
            }
        }
        Err(ListError::NotListed(name.clone()))
    }

    fn move_buddy(&mut self, name: &ScreenName, group: &GroupName) -> Result<(), ListError> {
        let index = self.existing_group(group)?;
        if self.groups[index]
            .buddies
            .iter()
            .any(|b| b.key() == name.key())
        {
            return Ok(());
        }
        let buddy = self.take_buddy(name)?;
        self.note_listed(&buddy);
        self.groups[index].buddies.push(buddy);
        Ok(())
    }

    /// Adds an empty group and returns its index.
    fn add_group(&mut self, name: &GroupName) -> Result<usize, ListError> {
        if self.group(name).is_some() {
            return Err(ListError::GroupExists(name.clone()));
        }
        if self.groups.len() >= MAX_GROUPS {
            return Err(ListError::TooManyGroups);
        }
        self.groups.push(Group {
            name: name.clone(),
            buddies: Vec::new(),
        });
        Ok(self.groups.len() - 1)
    }

    fn remove_group(&mut self, name: &GroupName) -> Result<(), ListError> {
        let index = self.existing_group(name)?;
        if !self.groups[index].buddies.is_empty() {
            return Err(ListError::GroupNotEmpty(name.clone()));
        }
        self.groups.remove(index);
        Ok(())
    }

    fn rename_group(&mut self, name: &GroupName, to: &GroupName) -> Result<(), ListError> {
        let index = self.existing_group(name)?;
        if self.group(to).is_some_and(|other| other != index) {
            return Err(ListError::GroupExists(to.clone()));
        }
        self.groups[index].name = to.clone();
        Ok(())
    }

    fn block(&mut self, name: &ScreenName) -> Result<(), ListError> {
        if name.key() == self.name.key() {
            return Err(ListError::BlockSelf);
        }
        if self.blocks.contains_key(name.key()) {
            return Ok(());
        }
        if self.blocks.len() >= MAX_BLOCKS {
            return Err(ListError::TooManyBlocks);
        }
        self.blocks.insert(name.key().clone(), name.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests;
