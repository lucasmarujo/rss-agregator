-- Notícias que cada conta salvou no site. No desktop, a tabela fica vazia.
-- O artigo é o que a pessoa viu: ele continua aparecendo mesmo se ela deixar a fonte.
CREATE TABLE account_story (
    account_id INTEGER NOT NULL REFERENCES account (id) ON DELETE CASCADE,
    story_id   INTEGER NOT NULL REFERENCES story (id) ON DELETE CASCADE,
    article_id INTEGER NOT NULL REFERENCES article (id) ON DELETE CASCADE,
    saved_at   INTEGER NOT NULL,
    PRIMARY KEY (account_id, story_id)
) STRICT, WITHOUT ROWID;

-- Sem eles, apagar cada notícia velha percorreria o que todas as contas salvaram.
CREATE INDEX account_story_by_story ON account_story (story_id);
CREATE INDEX account_story_by_article ON account_story (article_id);
