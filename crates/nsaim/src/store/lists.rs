//! The buddy and block lists of one account.  Written whole: they are short,
//! and what the Hub has computed is what is stored.

use aim_core::{Account, Group, GroupName, ScreenName};
use rusqlite::{params, Connection};

use super::{Result, StoreError};

pub(super) fn write_groups(db: &Connection, id: i64, account: &Account) -> Result<()> {
    // The buddies go with their groups.
    db.prepare_cached("DELETE FROM \"groups\" WHERE account = ?1")?
        .execute([id])?;
    let mut add_group =
        db.prepare_cached("INSERT INTO \"groups\" (account, name, pos) VALUES (?1, ?2, ?3)")?;
    let mut add_buddy = db.prepare_cached(
        "INSERT INTO buddies (account, key, name, grp, pos) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for (pos, group) in account.groups().iter().enumerate() {
        let grp = group.name.as_str();
        add_group.execute(params![id, grp, pos])?;
        for (pos, buddy) in group.buddies.iter().enumerate() {
            add_buddy.execute(params![id, buddy.key().as_str(), buddy.as_str(), grp, pos])?;
        }
    }
    Ok(())
}

pub(super) fn write_blocks(db: &Connection, id: i64, account: &Account) -> Result<()> {
    db.prepare_cached("DELETE FROM blocks WHERE account = ?1")?
        .execute([id])?;
    let mut add =
        db.prepare_cached("INSERT INTO blocks (account, key, name) VALUES (?1, ?2, ?3)")?;
    for name in account.blocks() {
        add.execute(params![id, name.key().as_str(), name.as_str()])?;
    }
    Ok(())
}

pub(super) fn read_groups(db: &Connection, id: i64) -> Result<Vec<Group>> {
    let mut groups =
        db.prepare_cached("SELECT name FROM \"groups\" WHERE account = ?1 ORDER BY pos")?;
    let mut buddies =
        db.prepare_cached("SELECT name FROM buddies WHERE account = ?1 AND grp = ?2 ORDER BY pos")?;
    let names: Vec<String> = groups
        .query_map([id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut list = Vec::with_capacity(names.len());
    for name in names {
        let rows = buddies.query_map(params![id, name], |row| row.get(0))?;
        list.push(Group {
            buddies: screen_names(rows)?,
            name: GroupName::parse(&name).map_err(|_| StoreError::Invalid("group name"))?,
        });
    }
    Ok(list)
}

pub(super) fn read_blocks(db: &Connection, id: i64) -> Result<Vec<ScreenName>> {
    let mut blocks = db.prepare_cached("SELECT name FROM blocks WHERE account = ?1")?;
    let rows = blocks.query_map([id], |row| row.get(0))?;
    screen_names(rows)
}

fn screen_names(rows: impl Iterator<Item = rusqlite::Result<String>>) -> Result<Vec<ScreenName>> {
    rows.map(|name| ScreenName::parse(&name?).map_err(|_| StoreError::Invalid("name on a list")))
        .collect()
}
