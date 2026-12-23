-- Augmente à chaque nouveauté : un appareil ne redemande que ce qui a changé.
ALTER TABLE accounts ADD COLUMN version INTEGER NOT NULL DEFAULT 0;

-- card est scellée par le secret du lien, sealed_secret par la clé du compte.
CREATE TABLE invitations (
    id            BLOB PRIMARY KEY,
    account_id    TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    card          BLOB NOT NULL,
    sealed_secret BLOB NOT NULL,
    expires_at    INTEGER NOT NULL
) STRICT;

CREATE INDEX invitations_by_account ON invitations (account_id);

-- last_change est le numéro du dernier changement de clés. group_info est
-- l'état public du groupe, avec lequel un nouvel appareil peut entrer.
CREATE TABLE conversations (
    id          BLOB PRIMARY KEY,
    last_seq    INTEGER NOT NULL DEFAULT 0,
    last_change INTEGER NOT NULL DEFAULT 0,
    group_info  BLOB
) STRICT;

-- La discussion vue par chacun des deux comptes. friend_id n'est pas un lien :
-- le compte de l'ami peut disparaître. contact est scellé par la clé du compte.
-- card et sealed_secret attendent qu'un appareil les transforme en contact.
CREATE TABLE participants (
    conversation_id BLOB NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    account_id      TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    friend_id       TEXT NOT NULL,
    status          TEXT NOT NULL CHECK (status IN ('friends', 'removed', 'left', 'deleted')),
    contact         BLOB,
    card            BLOB,
    sealed_secret   BLOB,
    read_seq        INTEGER NOT NULL DEFAULT 0,
    version         INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, account_id)
) STRICT;

CREATE INDEX participants_by_account ON participants (account_id, version);

-- Les appareils qui peuvent lire les prochains messages.
CREATE TABLE group_members (
    conversation_id BLOB NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    device_id       BLOB NOT NULL,
    PRIMARY KEY (conversation_id, device_id)
) STRICT;

-- mls est effacé après 30 jours : l'historique reste dans copies.
CREATE TABLE entries (
    conversation_id BLOB NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    seq             INTEGER NOT NULL,
    kind            TEXT NOT NULL CHECK (kind IN ('start', 'change', 'message')),
    account_id      TEXT NOT NULL,
    device_id       BLOB NOT NULL,
    message_id      BLOB,
    mls             BLOB,
    created_at      INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, seq),
    UNIQUE (conversation_id, message_id)
) STRICT;

CREATE INDEX entries_to_empty ON entries (created_at) WHERE mls IS NOT NULL;

-- Une copie de chaque message par compte, scellée pour lui seul.
CREATE TABLE copies (
    conversation_id BLOB NOT NULL,
    seq             INTEGER NOT NULL,
    account_id      TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    content         BLOB NOT NULL,
    PRIMARY KEY (conversation_id, seq, account_id),
    FOREIGN KEY (conversation_id, seq) REFERENCES entries (conversation_id, seq) ON DELETE CASCADE
) STRICT;

CREATE INDEX copies_by_account ON copies (account_id);
