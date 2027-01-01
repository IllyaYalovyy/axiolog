CREATE TABLE nodes(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    block INTEGER REFERENCES blocks(id) ON DELETE CASCADE,
    kind TEXT NOT NULL, title TEXT NOT NULL, line INTEGER, body TEXT,
    anchor TEXT, symbol TEXT UNIQUE, redirect INTEGER
);
CREATE INDEX node_owner ON nodes(block,line);
CREATE INDEX definitions ON nodes(anchor) WHERE anchor IS NOT NULL;
CREATE INDEX resolved ON nodes(redirect) WHERE redirect IS NOT NULL;
CREATE VIRTUAL TABLE node_search USING fts5(title,body,anchor);
CREATE TABLE edges(
    src INTEGER REFERENCES nodes(id) ON DELETE CASCADE,
    verb TEXT NOT NULL,
    dst INTEGER REFERENCES nodes(id) ON DELETE CASCADE,
    PRIMARY KEY(src,verb,dst)
);
CREATE INDEX incoming ON edges(dst,verb,src);
CREATE TABLE dirty(key TEXT PRIMARY KEY);
CREATE TABLE abandoned(id INTEGER PRIMARY KEY);
CREATE TRIGGER node_created AFTER INSERT ON nodes BEGIN
    INSERT INTO node_search(rowid,title,body,anchor) VALUES(NEW.id,NEW.title,NEW.body,NEW.anchor);
    INSERT OR IGNORE INTO dirty SELECT '^'||NEW.anchor WHERE NEW.anchor IS NOT NULL;
    INSERT OR IGNORE INTO dirty SELECT NEW.symbol WHERE NEW.symbol LIKE '^%';
END;
CREATE TRIGGER node_removed AFTER DELETE ON nodes BEGIN
    DELETE FROM node_search WHERE rowid=OLD.id;
    INSERT OR IGNORE INTO dirty SELECT '^'||OLD.anchor WHERE OLD.anchor IS NOT NULL;
END;
CREATE TRIGGER edge_removed AFTER DELETE ON edges BEGIN
    INSERT OR IGNORE INTO abandoned VALUES(OLD.dst);
END;
