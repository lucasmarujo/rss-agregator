-- Fontes e temas de cada conta, e as fotos que o feed não manda.
-- No desktop, as tabelas de conta ficam vazias.

-- O mesmo link pode vir de várias fontes, e quem segue só uma delas também precisa vê-lo.
-- O SQLite não troca uma regra UNIQUE sem refazer a tabela.
CREATE TABLE new_article (
    id            INTEGER PRIMARY KEY,
    source_id     INTEGER NOT NULL REFERENCES source (id),
    story_id      INTEGER NOT NULL REFERENCES story (id) ON DELETE CASCADE,
    external_id   TEXT    NOT NULL,
    canonical_url TEXT    NOT NULL,
    title         TEXT    NOT NULL,
    summary       TEXT,
    author        TEXT,
    image_url     TEXT,
    published_at  INTEGER,
    image_tries   INTEGER NOT NULL DEFAULT 0 CHECK (image_tries BETWEEN 0 AND 3), -- 3: não procurar mais
    UNIQUE (source_id, external_id),
    UNIQUE (source_id, canonical_url)
) STRICT;

-- O GitHub mandava o rosto de quem publicou, com 30 pixels, no lugar da foto.
INSERT INTO new_article
SELECT id, source_id, story_id, external_id, canonical_url, title, summary, author,
       iif(image_url LIKE 'https://avatars.githubusercontent.com/%', NULL, image_url),
       published_at, 0
FROM article;
DROP TABLE article;
ALTER TABLE new_article RENAME TO article;

CREATE INDEX article_by_story ON article (story_id);
CREATE INDEX article_by_link ON article (canonical_url);
CREATE INDEX article_by_source ON article (source_id, published_at);
CREATE INDEX article_without_image ON article (image_tries, published_at DESC)
    WHERE image_url IS NULL AND image_tries < 3;

-- Aqui a foto da página é sempre a mesma marca.
UPDATE source SET settings = json_set(settings, '$.page_image', json('false'))
WHERE url = 'https://rss.arxiv.org/rss/cs.AI' AND origin = 'catalogo';

-- Um tema com conta é só dela. Os sem conta são os temas prontos, que todos dividem.
-- As tabelas que dependem de topic saem antes dela, para o CASCADE não apagar nada.
CREATE TABLE new_topic (
    id         INTEGER PRIMARY KEY,
    name       TEXT    NOT NULL,
    weight     INTEGER NOT NULL CHECK (weight BETWEEN 0 AND 40),
    enabled    INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    account_id INTEGER REFERENCES account (id) ON DELETE CASCADE
) STRICT;
INSERT INTO new_topic SELECT id, name, weight, enabled, NULL FROM topic;

CREATE TABLE new_topic_keyword (
    topic_id INTEGER NOT NULL REFERENCES new_topic (id) ON DELETE CASCADE,
    keyword  TEXT    NOT NULL,
    PRIMARY KEY (topic_id, keyword)
) STRICT, WITHOUT ROWID;
INSERT INTO new_topic_keyword SELECT topic_id, keyword FROM topic_keyword;

CREATE TABLE new_story_topic (
    story_id INTEGER NOT NULL REFERENCES story (id) ON DELETE CASCADE,
    topic_id INTEGER NOT NULL REFERENCES new_topic (id) ON DELETE CASCADE,
    in_title INTEGER NOT NULL DEFAULT 1 CHECK (in_title IN (0, 1)),
    PRIMARY KEY (story_id, topic_id)
) STRICT, WITHOUT ROWID;
INSERT INTO new_story_topic SELECT story_id, topic_id, in_title FROM story_topic;

DROP TABLE story_topic;
DROP TABLE topic_keyword;
DROP TABLE topic;
ALTER TABLE new_topic RENAME TO topic;
ALTER TABLE new_topic_keyword RENAME TO topic_keyword;
ALTER TABLE new_story_topic RENAME TO story_topic;

CREATE UNIQUE INDEX topic_name ON topic (name) WHERE account_id IS NULL;
CREATE INDEX topic_by_account ON topic (account_id);
CREATE INDEX story_topic_by_topic ON story_topic (topic_id, story_id);

-- O que é removido fica guardado, para dar para desfazer.
CREATE TABLE account_source (
    account_id   INTEGER NOT NULL REFERENCES account (id) ON DELETE CASCADE,
    source_id    INTEGER NOT NULL REFERENCES source (id) ON DELETE CASCADE,
    name         TEXT, -- vazio: o nome da própria fonte
    notify_level TEXT    NOT NULL DEFAULT 'importante'
                 CHECK (notify_level IN ('tudo', 'importante', 'nunca')),
    hide_shorts  INTEGER NOT NULL DEFAULT 0 CHECK (hide_shorts IN (0, 1)),
    paused       INTEGER NOT NULL DEFAULT 0 CHECK (paused IN (0, 1)),
    removed      INTEGER NOT NULL DEFAULT 0 CHECK (removed IN (0, 1)),
    PRIMARY KEY (account_id, source_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX account_source_by_source ON account_source (source_id, removed, paused);

CREATE TABLE account_topic (
    account_id INTEGER NOT NULL REFERENCES account (id) ON DELETE CASCADE,
    topic_id   INTEGER NOT NULL REFERENCES topic (id) ON DELETE CASCADE,
    weight     INTEGER NOT NULL CHECK (weight BETWEEN 0 AND 40),
    enabled    INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    removed    INTEGER NOT NULL DEFAULT 0 CHECK (removed IN (0, 1)),
    PRIMARY KEY (account_id, topic_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX account_topic_by_topic ON account_topic (topic_id);

-- Temas que a conta ligou a uma fonte: valem para tudo o que ela publica.
CREATE TABLE account_source_topic (
    account_id INTEGER NOT NULL,
    source_id  INTEGER NOT NULL,
    topic_id   INTEGER NOT NULL,
    PRIMARY KEY (account_id, source_id, topic_id),
    FOREIGN KEY (account_id, source_id) REFERENCES account_source (account_id, source_id) ON DELETE CASCADE,
    FOREIGN KEY (account_id, topic_id) REFERENCES account_topic (account_id, topic_id) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE INDEX account_source_topic_by_topic ON account_source_topic (account_id, topic_id);

-- Quem já tinha conta continua com o que via até agora.
INSERT INTO account_source (account_id, source_id, notify_level)
SELECT account.id, source.id, notify_level FROM account CROSS JOIN source
WHERE origin = 'catalogo' AND enabled = 1;

INSERT INTO account_topic (account_id, topic_id, weight, enabled)
SELECT account.id, topic.id, weight, enabled FROM account CROSS JOIN topic;
