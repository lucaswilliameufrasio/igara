CREATE TABLE builds (
    id TEXT PRIMARY KEY,
    host_id TEXT NOT NULL,
    host TEXT NOT NULL,
    started INTEGER NOT NULL DEFAULT (unixepoch()),
    finished INTEGER,
    phase TEXT NOT NULL DEFAULT 'validation',
    workspace TEXT NOT NULL DEFAULT 'none',
    config TEXT NOT NULL,
    output TEXT NOT NULL,
    artifacts TEXT NOT NULL,
    byte_limit TEXT NOT NULL
);
CREATE TABLE published_artifacts (
    build TEXT NOT NULL REFERENCES builds(id),
    artifact TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    PRIMARY KEY(build, artifact)
);
