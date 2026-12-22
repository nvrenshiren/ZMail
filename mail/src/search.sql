-- Use the messages table as external content. The index does not duplicate stored bodies.
CREATE VIRTUAL TABLE mailSearch USING fts5(subject, body, sender, address, recipient, cc, content='messages', content_rowid='rowid', tokenize='trigram');
CREATE TRIGGER search_insert AFTER INSERT ON messages BEGIN
    INSERT INTO mailSearch(rowid,subject,body,sender,address,recipient,cc)
    VALUES(new.rowid,new.subject,new.body,new.sender,new.address,new.recipient,new.cc);
END;
CREATE TRIGGER search_delete AFTER DELETE ON messages BEGIN
    INSERT INTO mailSearch(mailSearch,rowid,subject,body,sender,address,recipient,cc)
    VALUES('delete',old.rowid,old.subject,old.body,old.sender,old.address,old.recipient,old.cc);
END;
CREATE TRIGGER search_update AFTER UPDATE OF subject,body,sender,address,recipient,cc ON messages BEGIN
    INSERT INTO mailSearch(mailSearch,rowid,subject,body,sender,address,recipient,cc)
    VALUES('delete',old.rowid,old.subject,old.body,old.sender,old.address,old.recipient,old.cc);
    INSERT INTO mailSearch(rowid,subject,body,sender,address,recipient,cc)
    VALUES(new.rowid,new.subject,new.body,new.sender,new.address,new.recipient,new.cc);
END;
INSERT INTO mailSearch(mailSearch) VALUES('rebuild');
PRAGMA user_version=4;
