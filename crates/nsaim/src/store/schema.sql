CREATE TABLE accounts (
    id          INTEGER PRIMARY KEY,
    key         TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    pwhash      TEXT NOT NULL,
    profile     TEXT NOT NULL,
    privacy     TEXT NOT NULL,
    banned      INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL,
    last_signon INTEGER
) STRICT;

CREATE TABLE "groups" (
    account INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    name    TEXT NOT NULL,
    pos     INTEGER NOT NULL,
    PRIMARY KEY (account, name)
) STRICT, WITHOUT ROWID;

CREATE TABLE buddies (
    account INTEGER NOT NULL,
    key     TEXT NOT NULL,
    name    TEXT NOT NULL,
    grp     TEXT NOT NULL,
    pos     INTEGER NOT NULL,
    PRIMARY KEY (account, key),
    FOREIGN KEY (account, grp) REFERENCES "groups" (account, name) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE INDEX buddies_by_group ON buddies (account, grp, pos);

CREATE TABLE blocks (
    account INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    key     TEXT NOT NULL,
    name    TEXT NOT NULL,
    PRIMARY KEY (account, key)
) STRICT, WITHOUT ROWID;
