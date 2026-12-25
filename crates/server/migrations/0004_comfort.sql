-- Le temps, en secondes, que durent les prochains messages. Vide : pour toujours.
ALTER TABLE conversations ADD COLUMN lasts INTEGER;
ALTER TABLE entries ADD COLUMN lasts INTEGER;

-- since : envoyée par ce compte, ou lue par lui. Vide tant qu'il ne l'a pas lue.
-- expires_at : quand un message éphémère disparaît, pour ce compte.
ALTER TABLE copies ADD COLUMN since INTEGER;
ALTER TABLE copies ADD COLUMN expires_at INTEGER;

UPDATE copies SET since = (SELECT created_at FROM entries
        WHERE entries.conversation_id = copies.conversation_id AND entries.seq = copies.seq)
    WHERE seq <= (SELECT read_seq FROM participants
            WHERE participants.conversation_id = copies.conversation_id
                AND participants.account_id = copies.account_id)
        OR account_id = (SELECT account_id FROM entries
            WHERE entries.conversation_id = copies.conversation_id AND entries.seq = copies.seq);

CREATE INDEX copies_unread ON copies (conversation_id, account_id) WHERE since IS NULL;
CREATE INDEX copies_to_expire ON copies (expires_at) WHERE expires_at IS NOT NULL;

-- shown_seq : jusqu'où l'ami peut savoir que ce compte a lu.
ALTER TABLE participants ADD COLUMN shown_seq INTEGER NOT NULL DEFAULT 0;
-- joined_seq : ce qui précède date d'avant, quand ce compte avait quitté la discussion.
ALTER TABLE participants ADD COLUMN joined_seq INTEGER NOT NULL DEFAULT 0;

-- presence : montrer quand on lit et quand on écrit. keep : le temps, en secondes,
-- que ce compte garde ses messages. Vide : toujours.
ALTER TABLE accounts ADD COLUMN presence INTEGER NOT NULL DEFAULT 1;
ALTER TABLE accounts ADD COLUMN keep INTEGER;
