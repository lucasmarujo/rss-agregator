-- Contas de quem usa o site. No desktop, estas tabelas ficam vazias.

CREATE TABLE account (
    id         INTEGER PRIMARY KEY,
    google_id  TEXT    NOT NULL UNIQUE, -- o e-mail pode mudar, este número não
    email      TEXT    NOT NULL,
    name       TEXT    NOT NULL,
    created_at INTEGER NOT NULL
) STRICT;

-- Só o resumo do código fica aqui: quem ler o banco não consegue entrar na conta de ninguém.
CREATE TABLE session (
    token_hash BLOB    NOT NULL PRIMARY KEY,
    account_id INTEGER NOT NULL REFERENCES account (id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX session_by_account ON session (account_id);
CREATE INDEX session_by_date ON session (expires_at);
