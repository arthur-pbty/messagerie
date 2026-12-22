-- Clés du serveur. Sans elles, plus aucun mot de passe ne fonctionne.
CREATE TABLE secrets (
    name  TEXT PRIMARY KEY,
    value BLOB NOT NULL
) STRICT;

-- vault, key_by_password, key_by_recovery et profile sont chiffrés par les apps.
CREATE TABLE accounts (
    id              TEXT PRIMARY KEY,
    opaque_record   BLOB NOT NULL,
    identity_key    BLOB NOT NULL,
    vault           BLOB NOT NULL,
    key_by_password BLOB NOT NULL,
    key_by_recovery BLOB NOT NULL,
    recovery_hash   BLOB NOT NULL,
    profile         BLOB NOT NULL,
    created_at      INTEGER NOT NULL
) STRICT;

-- name est chiffré par les apps.
CREATE TABLE devices (
    id           BLOB PRIMARY KEY,
    account_id   TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    certificate  BLOB NOT NULL,
    name         BLOB NOT NULL,
    token_hash   BLOB NOT NULL UNIQUE,
    created_at   INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL
) STRICT;

CREATE INDEX devices_by_account ON devices (account_id);
