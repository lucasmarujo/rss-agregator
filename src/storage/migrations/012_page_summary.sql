-- O resumo que o feed não manda também vem da página da notícia, na mesma visita da foto.
DROP INDEX article_without_image;
ALTER TABLE article RENAME COLUMN image_tries TO page_tries;

-- Só um link não é resumo.
UPDATE article SET summary = NULL
WHERE (summary LIKE 'http://%' OR summary LIKE 'https://%') AND instr(summary, ' ') = 0;

-- Estas páginas já foram abertas, mas só atrás da foto.
UPDATE article SET page_tries = 0 WHERE summary IS NULL;

CREATE INDEX article_incomplete ON article (page_tries, published_at DESC)
    WHERE (image_url IS NULL OR summary IS NULL) AND page_tries < 3;
