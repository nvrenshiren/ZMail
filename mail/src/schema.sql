CREATE TABLE IF NOT EXISTS accounts (
 email TEXT PRIMARY KEY, config TEXT NOT NULL, credential TEXT NOT NULL UNIQUE,
 validity INTEGER, lastUid INTEGER NOT NULL DEFAULT 0, synced INTEGER
);
CREATE TABLE IF NOT EXISTS agents (
 id TEXT PRIMARY KEY,
 name TEXT NOT NULL, digest BLOB NOT NULL UNIQUE, draft INTEGER NOT NULL, UNIQUE(name)
);
CREATE TABLE IF NOT EXISTS messages (
 id TEXT PRIMARY KEY, account TEXT NOT NULL REFERENCES accounts(email) ON DELETE CASCADE,
 remote TEXT, folder TEXT NOT NULL CHECK(folder IN ('inbox','archive','drafts','pending','rejected','trash','sending','failed','sent')),
 prior TEXT, sender TEXT NOT NULL, address TEXT NOT NULL, recipient TEXT NOT NULL,
 cc TEXT NOT NULL, bcc TEXT NOT NULL, subject TEXT NOT NULL, body TEXT NOT NULL,
 time INTEGER NOT NULL, unread INTEGER NOT NULL, starred INTEGER NOT NULL, todo INTEGER NOT NULL,
 label TEXT NOT NULL, agent TEXT NOT NULL, grantId TEXT, UNIQUE(account,remote)
);
CREATE INDEX IF NOT EXISTS by_folder ON messages(folder,account,time DESC);
CREATE TABLE IF NOT EXISTS attachments (
 id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE, pos INTEGER NOT NULL,
 name TEXT NOT NULL, data BLOB NOT NULL, PRIMARY KEY(id,pos)
);
CREATE TABLE IF NOT EXISTS audit (
 seq INTEGER PRIMARY KEY, time INTEGER NOT NULL, account TEXT NOT NULL REFERENCES accounts(email) ON DELETE CASCADE,
 actor TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL
);
PRAGMA user_version=1;
