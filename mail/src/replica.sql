-- v3 keeps cached mail when a provider removes or renumbers a UID.
ALTER TABLE messages ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;
ALTER TABLE messages ADD COLUMN wire TEXT NOT NULL DEFAULT '';
ALTER TABLE messages ADD COLUMN threadKey TEXT NOT NULL DEFAULT '';
ALTER TABLE messages ADD COLUMN meta TEXT NOT NULL DEFAULT '{}';
CREATE INDEX by_wire ON messages(account,wire) WHERE wire<>'';
CREATE INDEX conversation ON messages(account,threadKey,time);
CREATE TABLE changes(
 id TEXT PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE,
 unread INTEGER, starred INTEGER, dest TEXT, upload TEXT,
 phase TEXT NOT NULL DEFAULT '', version INTEGER NOT NULL DEFAULT 0,
 issue TEXT NOT NULL DEFAULT ''
);
CREATE TABLE obsolete(
 account TEXT NOT NULL REFERENCES accounts(email) ON DELETE CASCADE,
 remote TEXT NOT NULL, replacement TEXT NOT NULL,
 PRIMARY KEY(account,remote)
);
CREATE TABLE conversations(
 id TEXT PRIMARY KEY, agent TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
 question TEXT NOT NULL, answer TEXT, sources TEXT NOT NULL DEFAULT '[]', time INTEGER NOT NULL
);
CREATE INDEX by_agent ON conversations(agent,time);
ALTER TABLE attachments ADD COLUMN cachedAt INTEGER NOT NULL DEFAULT 0;
UPDATE attachments SET cachedAt=unixepoch();
CREATE TRIGGER cache_time AFTER INSERT ON attachments BEGIN
 UPDATE attachments SET cachedAt=unixepoch() WHERE id=NEW.id AND pos=NEW.pos;
END;
PRAGMA user_version=3;
