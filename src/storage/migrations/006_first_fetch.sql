-- Quando a fonte trouxe notícias pela primeira vez. O que veio nessa busca já era antigo
-- para a pessoa, então entra na lista sem virar cartão.

ALTER TABLE source ADD COLUMN first_fetch_at INTEGER;

UPDATE source SET first_fetch_at = unixepoch() WHERE content_hash IS NOT NULL;
