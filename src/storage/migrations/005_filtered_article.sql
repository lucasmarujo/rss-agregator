-- O que o filtro de assunto barrou, guardado à parte só para conferir se ele errou.

CREATE TABLE filtered_article (
    source_id     INTEGER NOT NULL REFERENCES source (id) ON DELETE CASCADE,
    canonical_url TEXT    NOT NULL,
    title         TEXT    NOT NULL,
    filtered_at   INTEGER NOT NULL,
    PRIMARY KEY (source_id, canonical_url)
) STRICT, WITHOUT ROWID;

CREATE INDEX filtered_article_by_date ON filtered_article (filtered_at);

-- Esta fonte pronta também fala de outros assuntos. Num banco novo ela ainda não existe
-- aqui e já entra com a opção ligada.
UPDATE source SET settings = json_set(settings, '$.only_ai', json('true'))
WHERE url = 'https://simonwillison.net/atom/everything/' AND origin = 'catalogo';
