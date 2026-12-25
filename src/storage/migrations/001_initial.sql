-- Tabelas da seção 8 do planejamento.
-- Datas são segundos desde 1970 (UTC).

CREATE TABLE source (
    id            INTEGER PRIMARY KEY,
    name          TEXT    NOT NULL,
    url           TEXT    NOT NULL UNIQUE,
    kind          TEXT    NOT NULL, -- adaptador: rss, youtube, x, github ou hackernews
    origin        TEXT    NOT NULL CHECK (origin IN ('catalogo', 'usuario')),
    external_ref  TEXT,             -- id do canal ou @ do perfil
    settings      TEXT    NOT NULL DEFAULT '{"version":1}' CHECK (json_valid(settings)),
    notify_level  TEXT    NOT NULL DEFAULT 'importante'
                  CHECK (notify_level IN ('tudo', 'importante', 'nunca')),
    trust         INTEGER NOT NULL DEFAULT 10 CHECK (trust BETWEEN 0 AND 20),
    enabled       INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    etag          TEXT,
    last_modified TEXT,
    content_hash  TEXT,
    next_fetch_at INTEGER NOT NULL DEFAULT 0, -- 0: buscar logo
    failure_count INTEGER NOT NULL DEFAULT 0 CHECK (failure_count >= 0)
) STRICT;

CREATE INDEX source_due ON source (enabled, next_fetch_at);

-- Uma notícia, que pode juntar artigos de várias fontes.
CREATE TABLE story (
    id            INTEGER PRIMARY KEY,
    title         TEXT    NOT NULL,
    score         INTEGER NOT NULL DEFAULT 0,
    state         TEXT    NOT NULL DEFAULT 'nova' CHECK (state IN ('nova', 'aberta', 'salva')),
    first_seen_at INTEGER NOT NULL
) STRICT;

CREATE INDEX story_by_date ON story (first_seen_at, id);

CREATE TABLE article (
    id            INTEGER PRIMARY KEY,
    source_id     INTEGER NOT NULL REFERENCES source (id),
    story_id      INTEGER NOT NULL REFERENCES story (id) ON DELETE CASCADE,
    external_id   TEXT    NOT NULL,
    canonical_url TEXT    NOT NULL UNIQUE,
    title         TEXT    NOT NULL,
    summary       TEXT,
    author        TEXT,
    image_url     TEXT,
    published_at  INTEGER,
    UNIQUE (source_id, external_id)
) STRICT;

CREATE INDEX article_by_story ON article (story_id);

CREATE TABLE topic (
    id      INTEGER PRIMARY KEY,
    name    TEXT    NOT NULL UNIQUE,
    weight  INTEGER NOT NULL CHECK (weight BETWEEN 0 AND 40),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1))
) STRICT;

CREATE TABLE topic_keyword (
    topic_id INTEGER NOT NULL REFERENCES topic (id) ON DELETE CASCADE,
    keyword  TEXT    NOT NULL,
    PRIMARY KEY (topic_id, keyword)
) STRICT, WITHOUT ROWID;

CREATE TABLE story_topic (
    story_id INTEGER NOT NULL REFERENCES story (id) ON DELETE CASCADE,
    topic_id INTEGER NOT NULL REFERENCES topic (id) ON DELETE CASCADE,
    PRIMARY KEY (story_id, topic_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX story_topic_by_topic ON story_topic (topic_id, story_id);

CREATE TABLE notification (
    id       INTEGER PRIMARY KEY,
    story_id INTEGER NOT NULL REFERENCES story (id) ON DELETE CASCADE,
    shown_at INTEGER NOT NULL,
    action   TEXT -- o que a pessoa fez com o aviso, se fez algo
) STRICT;

CREATE INDEX notification_by_date ON notification (shown_at);
CREATE INDEX notification_by_story ON notification (story_id);
