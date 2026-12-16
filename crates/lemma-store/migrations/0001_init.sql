CREATE TABLE session_index (
    id BLOB PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    leaf_id BLOB,
    directory TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    file_size INTEGER NOT NULL,
    mtime_ns INTEGER NOT NULL
);
CREATE INDEX idx_session_index_updated_at ON session_index(updated_at);

CREATE TABLE session_drafts (
    session_id BLOB PRIMARY KEY NOT NULL REFERENCES session_index(id) ON DELETE CASCADE,
    text TEXT NOT NULL
);

CREATE TABLE new_session_draft (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    text TEXT NOT NULL
);

CREATE TABLE providers (
    id BLOB PRIMARY KEY NOT NULL,
    api_format TEXT NOT NULL,
    source TEXT NOT NULL DEFAULT 'custom',
    identifier TEXT NOT NULL,
    name TEXT NOT NULL,
    base_url TEXT NOT NULL,
    api_key TEXT NOT NULL,
    api_path TEXT NOT NULL,
    models_path TEXT NOT NULL,
    models TEXT NOT NULL,
    enabled INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE (source, identifier)
);

CREATE TABLE web_providers (
    id BLOB PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL UNIQUE,
    api_key TEXT NOT NULL,
    enabled INTEGER NOT NULL,
    search_rank INTEGER NOT NULL,
    fetch_rank INTEGER NOT NULL,
    created_at TEXT NOT NULL
);
