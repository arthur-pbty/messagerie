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
