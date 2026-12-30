-- O resumo organizado da notícia, montado com trechos da página dela.
ALTER TABLE article ADD COLUMN digest TEXT;

-- Nenhuma página foi aberta atrás dele ainda. Vídeo não tem texto para ler.
UPDATE article SET page_tries = 0
WHERE source_id NOT IN (SELECT id FROM source WHERE kind = 'youtube');

DROP INDEX article_incomplete;
CREATE INDEX article_unread_page ON article (page_tries, published_at DESC) WHERE page_tries < 3;
