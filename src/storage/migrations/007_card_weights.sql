-- Com os valores iniciais, uma notícia de uma fonte só nunca chegava à nota do cartão.
-- O que a pessoa já mudou fica como está. Num banco novo, as fontes já entram com 20.

UPDATE source SET trust = 20
WHERE origin = 'catalogo' AND trust = 10 AND url IN (
    'https://openai.com/news/rss.xml',
    'https://raw.githubusercontent.com/Olshansk/rss-feeds/main/feeds/feed_anthropic_news.xml',
    'https://deepmind.google/blog/rss.xml',
    'https://blog.google/technology/ai/rss/'
);

UPDATE topic SET weight = 35 WHERE name = 'Modelos' AND weight = 30;

-- Uma palavra só no resumo diz menos sobre a notícia do que no título.
-- Os temas são refeitos quando o programa abre, e aí esta coluna recebe o valor certo.
ALTER TABLE story_topic ADD COLUMN in_title INTEGER NOT NULL DEFAULT 1
    CHECK (in_title IN (0, 1));
