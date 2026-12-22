ALTER TABLE accounts ADD COLUMN nextAt INTEGER NOT NULL DEFAULT 0;
ALTER TABLE accounts ADD COLUMN error TEXT NOT NULL DEFAULT '';
ALTER TABLE accounts ADD COLUMN retries INTEGER NOT NULL DEFAULT 0;
ALTER TABLE messages RENAME TO oldMessages;
ALTER TABLE attachments RENAME TO oldAttachments;
CREATE TABLE messages (
 id TEXT PRIMARY KEY, account TEXT NOT NULL REFERENCES accounts(email) ON DELETE CASCADE,
 remote TEXT, folder TEXT NOT NULL CHECK(folder IN ('inbox','archive','drafts','pending','rejected','trash','sending','failed','sent','spam','later')),
 prior TEXT, sender TEXT NOT NULL, address TEXT NOT NULL, recipient TEXT NOT NULL,
 cc TEXT NOT NULL, bcc TEXT NOT NULL, subject TEXT NOT NULL, body TEXT NOT NULL,
 time INTEGER NOT NULL, unread INTEGER NOT NULL, starred INTEGER NOT NULL, todo INTEGER NOT NULL,
 label TEXT NOT NULL, agent TEXT NOT NULL, grantId TEXT, UNIQUE(account,remote)
);
INSERT INTO messages SELECT id,account,remote,folder,prior,sender,address,recipient,cc,bcc,subject,body,time,unread,starred,todo,label,agent,grantId FROM oldMessages;
CREATE TABLE attachments (
 id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE, pos INTEGER NOT NULL,
 name TEXT NOT NULL, data BLOB, size INTEGER NOT NULL, kind TEXT NOT NULL, format TEXT NOT NULL, PRIMARY KEY(id,pos)
);
INSERT INTO attachments SELECT id,pos,name,data,length(data),'other','' FROM oldAttachments;
DROP TABLE oldAttachments;
DROP TABLE oldMessages;
CREATE INDEX by_folder ON messages(folder,account,time DESC);
CREATE INDEX by_account ON messages(account,time DESC,id);
CREATE TABLE prefs (id INTEGER PRIMARY KEY CHECK(id=1), value TEXT NOT NULL);
CREATE TABLE cursors(account TEXT NOT NULL REFERENCES accounts(email) ON DELETE CASCADE, box TEXT NOT NULL, validity INTEGER NOT NULL, uid INTEGER NOT NULL, PRIMARY KEY(account,box));
PRAGMA user_version=2;
