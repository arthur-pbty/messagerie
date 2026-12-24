-- about est le message que cette entrée change, ou auquel elle réagit. erased :
-- ce message a été supprimé pour tous.
ALTER TABLE entries ADD COLUMN about BLOB;
ALTER TABLE entries ADD COLUMN erased INTEGER NOT NULL DEFAULT 0;

CREATE INDEX entries_about ON entries (conversation_id, about) WHERE about IS NOT NULL;

-- Augmente quand ce compte change chez lui ce que le journal ne dit pas.
ALTER TABLE participants ADD COLUMN revision INTEGER NOT NULL DEFAULT 0;

-- La réaction de author_id à un message, scellée pour account_id. Elle disparaît
-- avec la copie du message.
CREATE TABLE reactions (
    conversation_id BLOB NOT NULL,
    seq             INTEGER NOT NULL,
    account_id      TEXT NOT NULL,
    author_id       TEXT NOT NULL,
    content         BLOB NOT NULL,
    PRIMARY KEY (conversation_id, seq, account_id, author_id),
    FOREIGN KEY (conversation_id, seq, account_id)
        REFERENCES copies (conversation_id, seq, account_id) ON DELETE CASCADE
) STRICT;

-- Un fichier joint. message_id est vide tant que son message n'est pas parti.
-- account_id n'est pas un lien : les amis gardent les photos d'un compte supprimé.
CREATE TABLE files (
    id              BLOB PRIMARY KEY,
    conversation_id BLOB NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    account_id      TEXT NOT NULL,
    size            INTEGER NOT NULL,
    message_id      BLOB,
    created_at      INTEGER NOT NULL
) STRICT;

CREATE INDEX files_by_conversation ON files (conversation_id);
CREATE INDEX files_by_account ON files (account_id);

CREATE TABLE chunks (
    file_id BLOB NOT NULL REFERENCES files (id) ON DELETE CASCADE,
    place   INTEGER NOT NULL,
    content BLOB NOT NULL,
    PRIMARY KEY (file_id, place)
) STRICT;

-- Un message programmé par account_id. Une fois annulé, il garde son numéro
-- quelque temps : un appareil peut encore le déposer, si notre réponse s'est
-- perdue. at est alors l'heure de l'annulation.
CREATE TABLE scheduled (
    conversation_id BLOB NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    message_id      BLOB NOT NULL,
    account_id      TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    device_id       BLOB NOT NULL,
    at              INTEGER NOT NULL,
    state           TEXT NOT NULL CHECK (state IN ('waiting', 'missed', 'cancelled')),
    PRIMARY KEY (conversation_id, message_id)
) STRICT;

CREATE INDEX scheduled_due ON scheduled (at) WHERE state = 'waiting';
CREATE INDEX scheduled_by_account ON scheduled (account_id);

CREATE TABLE scheduled_copies (
    conversation_id BLOB NOT NULL,
    message_id      BLOB NOT NULL,
    account_id      TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    content         BLOB NOT NULL,
    PRIMARY KEY (conversation_id, message_id, account_id),
    FOREIGN KEY (conversation_id, message_id)
        REFERENCES scheduled (conversation_id, message_id) ON DELETE CASCADE
) STRICT;

CREATE INDEX scheduled_copies_by_account ON scheduled_copies (account_id);
