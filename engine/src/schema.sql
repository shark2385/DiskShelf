-- The current file tree and its aggregates are replaced atomically per root.
CREATE TABLE IF NOT EXISTS roots (
    id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE
);
CREATE TABLE IF NOT EXISTS entries (
    id INTEGER PRIMARY KEY,
    scope INTEGER NOT NULL REFERENCES roots,
    path TEXT NOT NULL, parent TEXT NOT NULL, name TEXT NOT NULL,
    kind TEXT NOT NULL, dir INTEGER NOT NULL, empty INTEGER NOT NULL DEFAULT 0,
    bytes INTEGER NOT NULL, allocated INTEGER, modified INTEGER NOT NULL, created INTEGER NOT NULL,
    files INTEGER NOT NULL DEFAULT 0, dirs INTEGER NOT NULL DEFAULT 0, depth INTEGER NOT NULL,
    identity TEXT, links INTEGER, stamp TEXT, sha256 TEXT,
    UNIQUE(scope,path)
);
CREATE UNIQUE INDEX IF NOT EXISTS distinct_files ON entries(scope,identity) WHERE identity IS NOT NULL;
CREATE INDEX IF NOT EXISTS children ON entries(scope,parent,bytes);
CREATE INDEX IF NOT EXISTS size ON entries(scope,bytes,dir);
CREATE INDEX IF NOT EXISTS types ON entries(scope,kind,bytes);
CREATE INDEX IF NOT EXISTS depths ON entries(scope,depth) WHERE dir;
CREATE TABLE IF NOT EXISTS snapshots (
    id INTEGER PRIMARY KEY, scope INTEGER NOT NULL REFERENCES roots, at INTEGER NOT NULL,
    bytes INTEGER NOT NULL, allocated INTEGER, files INTEGER NOT NULL,
    dirs INTEGER NOT NULL, skipped INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS timeline ON snapshots(scope,id);
CREATE TABLE IF NOT EXISTS buckets (
    snapshot INTEGER NOT NULL REFERENCES snapshots ON DELETE CASCADE,
    kind TEXT NOT NULL, bytes INTEGER NOT NULL, files INTEGER NOT NULL,
    PRIMARY KEY (snapshot, kind)
);
CREATE INDEX IF NOT EXISTS empties ON entries(scope,path) WHERE dir AND empty;
CREATE TABLE IF NOT EXISTS directory_sizes (
    snapshot INTEGER NOT NULL REFERENCES snapshots ON DELETE CASCADE,
    name TEXT NOT NULL, bytes INTEGER NOT NULL, files INTEGER NOT NULL,
    PRIMARY KEY(snapshot,name)
);
CREATE TABLE IF NOT EXISTS directory_summary (
    snapshot INTEGER PRIMARY KEY REFERENCES snapshots ON DELETE CASCADE,
    total INTEGER NOT NULL
);
PRAGMA user_version = 2;
