BEGIN IMMEDIATE;
CREATE TABLE IF NOT EXISTS projects(
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    root TEXT NOT NULL UNIQUE COLLATE NOCASE,
    category TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS tasks(
    id INTEGER PRIMARY KEY,
    project INTEGER NOT NULL REFERENCES projects(id),
    title TEXT NOT NULL COLLATE NOCASE,
    state TEXT NOT NULL,
    rev INTEGER NOT NULL DEFAULT 0,
    created TEXT NOT NULL,
    last_progress TEXT,
    last_file_change TEXT,
    last_commit TEXT,
    status_changed TEXT NOT NULL,
    UNIQUE(project,title)
);
CREATE TABLE IF NOT EXISTS bindings(
    task INTEGER NOT NULL REFERENCES tasks(id),
    thread TEXT NOT NULL,
    granted TEXT NOT NULL,
    revoked TEXT,
    activity TEXT,
    activity_kind TEXT,
    last_turn TEXT,
    PRIMARY KEY(task,thread)
);
CREATE INDEX IF NOT EXISTS by_thread ON bindings(thread,revoked);
CREATE TABLE IF NOT EXISTS events(
    id INTEGER PRIMARY KEY,
    task INTEGER NOT NULL REFERENCES tasks(id),
    thread TEXT,
    at TEXT NOT NULL,
    kind TEXT NOT NULL,
    summary TEXT NOT NULL,
    detail TEXT NOT NULL,
    signature TEXT,
    oid TEXT,
    FOREIGN KEY(task,thread) REFERENCES bindings(task,thread),
    UNIQUE(task,signature)
);
CREATE INDEX IF NOT EXISTS by_task ON events(task,id);
PRAGMA user_version=1;
COMMIT;
