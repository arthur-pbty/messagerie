-- silent : cet appareil sait se réveiller sans rien montrer. Un navigateur, lui, y est obligé.
ALTER TABLE subscriptions ADD COLUMN silent INTEGER NOT NULL DEFAULT 0;

-- call vaut aussi -1 : rien de neuf à annoncer, mais une annonce n'est peut-être plus vraie.
-- spared : l'appareil d'où vient ce réveil, qui le sait déjà.
ALTER TABLE wakes ADD COLUMN spared BLOB;
