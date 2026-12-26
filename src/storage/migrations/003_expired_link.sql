-- Links de notícias já apagadas que o feed ainda pode mandar como se fossem novas.
-- Só entram as que a data não barra, como as de feeds sem data.

CREATE TABLE expired_link (
    canonical_url TEXT PRIMARY KEY
) STRICT, WITHOUT ROWID;
