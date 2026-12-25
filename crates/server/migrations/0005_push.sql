-- Où réveiller chaque appareil dont l'app est fermée.
-- call_until : la dernière fois, c'était pour un appel, qui sonne jusque-là.
CREATE TABLE subscriptions (
    device_id  BLOB PRIMARY KEY REFERENCES devices (id) ON DELETE CASCADE,
    endpoint   TEXT NOT NULL UNIQUE,
    auth       TEXT NOT NULL,
    call_until INTEGER NOT NULL DEFAULT 0
) STRICT;

-- Les comptes à réveiller, inscrits en même temps que ce qui les concerne.
CREATE TABLE wakes (
    account_id TEXT PRIMARY KEY REFERENCES accounts (id) ON DELETE CASCADE,
    call       INTEGER NOT NULL
) STRICT;
